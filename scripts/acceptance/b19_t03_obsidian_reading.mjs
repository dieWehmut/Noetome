#!/usr/bin/env node
/** Isolated, explicit-version Obsidian reading evidence runner.
 * Importing this module never launches a process. CLI execution is Windows-only.
 * The source Vault is read-only; every runtime write is below a new EvidenceRoot.
 */
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import net from 'node:net';
import crypto from 'node:crypto';
import {spawn, spawnSync} from 'node:child_process';
import {pathToFileURL} from 'node:url';

export class RunnerError extends Error {}
export const requireCondition = (value, message) => { if (!value) throw new RunnerError(message); };
export function errorRecord(error, operation = null) {
  return {operation, name:error?.name || 'Error', code:error?.code || null, message:error?.message || String(error), stack:error?.stack || null};
}
function appendFailure(result, error, operation) {
  const record = errorRecord(error, operation);
  result.failures ||= [];
  if (!result.failures.some(item => item.operation === operation && item.message === record.message)) result.failures.push(record);
  return record;
}
const sha256 = data => crypto.createHash('sha256').update(data).digest('hex');
const fileSha256 = file => sha256(fs.readFileSync(file));
const json = value => JSON.stringify(value, null, 2) + '\n';
const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
export async function withDeadline(operation, timeoutMs, label) {
  let timer;
  try { return await Promise.race([Promise.resolve().then(operation), new Promise((_, reject) => { timer = setTimeout(() => reject(new RunnerError(`${label} exceeded ${timeoutMs}ms`)), timeoutMs); })]); }
  finally { clearTimeout(timer); }
}
const now = () => new Date().toISOString();
const HEX_256 = /^[a-f0-9]{64}$/i;
const WINDOWS_SEPARATOR = String.fromCharCode(92);
const VERSION = /^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$/;
const OBSIDIAN_VERSION = String.raw`Obsidian/(\d+\.\d+\.\d+)`;

function windowsPathInspection(paths) {
  const script = `$paths = ConvertFrom-Json '${JSON.stringify(paths).replaceAll("'", "''")}'; $result = foreach ($candidate in $paths) { try { $cursor = $candidate; while ($cursor -and -not (Test-Path -LiteralPath $cursor)) { $cursor = Split-Path -Path $cursor -Parent }; if (-not $cursor) { throw 'no existing ancestor' }; $item = Get-Item -LiteralPath $cursor -Force -ErrorAction Stop; $target = Get-Item -LiteralPath $candidate -Force -ErrorAction SilentlyContinue; [pscustomobject]@{ input=$candidate; nearestRealPath=$cursor; attributes=[string]$item.Attributes; linkType=[string]$item.LinkType; isReparsePoint=(($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0); targetExists=($null -ne $target); targetRealPath=if($target){$target.FullName}else{$null}; targetIsReparsePoint=if($target){(($target.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0)}else{$false} } } catch { [pscustomobject]@{ input=$candidate; error=$_.Exception.Message } } }; ConvertTo-Json -InputObject @($result) -Compress`;
  const result = spawnSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', script], {encoding:'utf8', timeout:30000});
  requireCondition(result.status === 0, `Windows realpath/reparse inspection failed: ${result.stderr || result.error?.message || 'no result'}`);
  const parsed = JSON.parse(result.stdout || 'null');
  const records = Array.isArray(parsed) ? parsed : parsed ? [parsed] : [];
  requireCondition(records.length === paths.length && records.every(item => !item.error), 'Windows path inspection did not answer every path');
  return records;
}
function nearestRealPath(file) {
  let cursor = path.resolve(file);
  while (!fs.existsSync(cursor)) {
    const parent = path.dirname(cursor);
    requireCondition(parent !== cursor, `no existing ancestor for ${file}`);
    cursor = parent;
  }
  return fs.realpathSync.native(cursor);
}
export function assertCanonicalPath(candidate, {root = null, outside = [], windowsInspection = null} = {}) {
  requireCondition(path.isAbsolute(candidate), 'canonical path must be absolute');
  const inspection = process.platform === 'win32' ? windowsInspection || windowsPathInspection([candidate, root, ...outside].filter(Boolean)) : [];
  requireCondition(inspection.every(item => !item.error && (item.exists || item.targetExists || item.nearestRealPath) && !item.isReparsePoint && !item.targetIsReparsePoint), `path must be canonical and must not contain reparse points: ${candidate}`);
  const real = nearestRealPath(candidate);
  if (root) requireCondition(pathContains(nearestRealPath(root), real), `canonical path escapes root: ${candidate}`);
  for (const protectedPath of outside) requireCondition(!pathContains(nearestRealPath(protectedPath), real), `canonical path enters protected path: ${candidate}`);
  return {candidate:path.resolve(candidate), nearestExistingAncestor:real};
}

function comparable(file) {
  const resolved = path.resolve(file);
  return process.platform === 'win32' ? resolved.toLowerCase() : resolved;
}
export function pathContains(parent, child) {
  const relative = path.relative(comparable(parent), comparable(child));
  return relative === '' || (!relative.startsWith('..' + path.sep) && relative !== '..' && !path.isAbsolute(relative));
}
export function assertOutsideProtected(candidate, protectedPaths, label = 'path') {
  requireCondition(path.isAbsolute(candidate), `${label} must be absolute`);
  for (const protectedPath of protectedPaths) {
    requireCondition(!pathContains(protectedPath, candidate) && !pathContains(candidate, protectedPath),
      `${label} overlaps protected user/Obsidian path: ${protectedPath}`);
  }
}
export function defaultProtectedPaths(env = process.env, platform = process.platform) {
  const home = platform === 'win32' ? (env.USERPROFILE || os.homedir()) : os.homedir();
  const values = [home];
  if (env.APPDATA) values.push(path.join(env.APPDATA, 'obsidian'));
  if (env.LOCALAPPDATA) values.push(path.join(env.LOCALAPPDATA, 'obsidian'));
  if (env.XDG_CONFIG_HOME) values.push(path.join(env.XDG_CONFIG_HOME, 'obsidian'));
  return [...new Set(values.filter(Boolean).map(value => path.resolve(value)))];
}
export function assertFreshPath(target, label) {
  requireCondition(path.isAbsolute(target), `${label} must be absolute`);
  try {
    fs.lstatSync(target);
    throw new RunnerError(`${label} already exists; refusing to overwrite: ${target}`);
  } catch (error) {
    if (error instanceof RunnerError) throw error;
    requireCondition(error.code === 'ENOENT', `cannot inspect new ${label}: ${error.message}`);
  }
  const parent = fs.realpathSync(path.dirname(target));
  requireCondition(pathContains(parent, target), `${label} escapes its parent`);
}
function newDirectory(target, label) {
  assertFreshPath(target, label);
  fs.mkdirSync(target);
  assertCanonicalPath(target, {outside:defaultProtectedPaths()});
  return target;
}
function safeRelative(relative) {
  requireCondition(typeof relative === 'string' && relative.length > 0 && !relative.includes(WINDOWS_SEPARATOR), 'manifest path must be nonempty POSIX relative path');
  requireCondition(!relative.startsWith('/') && !/^[A-Za-z]:/.test(relative), 'absolute manifest path rejected');
  const parts = relative.split('/');
  requireCondition(parts.every(part => part && part !== '.' && part !== '..' && !part.includes('\0')), 'unsafe manifest path rejected');
  requireCondition(path.posix.normalize(relative) === relative, 'non-canonical manifest path rejected');
  return relative;
}
function walkFiles(root, {runtimeUnreadable = false, isolatedVersions = null, readFile = fs.readFileSync} = {}) {
  const files = [];
  const runtimeReason = relative => {
    const parts = relative.split('/');
    if (isolatedVersions?.includes(parts[0]) && (parts[1] === 'profile' || (parts[1] === 'vault' && parts[2] === '.obsidian'))) return 'isolated runtime entry is not business evidence and can remain locked by the direct child; cleanup failure still fails acceptance';
    if (runtimeUnreadable && (relative === '.obsidian' || relative.startsWith('.obsidian/'))) return 'isolated Vault .obsidian runtime entry';
    return null;
  };
  function walk(relativeDirectory) {
    const absoluteDirectory = path.join(root, ...relativeDirectory.split('/').filter(Boolean));
    let entries;
    try { entries = fs.readdirSync(absoluteDirectory, {withFileTypes:true}); }
    catch (error) {
      const skipReason = runtimeReason(relativeDirectory);
      requireCondition(skipReason, `cannot read Vault directory: ${relativeDirectory}: ${error.message}`);
      files.push({path:relativeDirectory, runtimeUnreadable:true, skipReason, error:errorRecord(error, 'runtime-directory')});
      return;
    }
    for (const entry of entries) {
      const relative = relativeDirectory ? `${relativeDirectory}/${entry.name}` : entry.name;
      safeRelative(relative);
      const absolute = path.join(root, ...relative.split('/'));
      requireCondition(!entry.isSymbolicLink(), `symlink rejected in Vault: ${relative}`);
      if (entry.isDirectory()) walk(relative);
      else {
        requireCondition(entry.isFile(), `non-regular Vault file rejected: ${relative}`);
        const skipReason = runtimeReason(relative);
        try {
          const bytes = readFile(absolute);
          files.push({path:relative, bytes:bytes.length, sha256:sha256(bytes)});
        } catch (error) {
          requireCondition(skipReason, `cannot hash Vault file: ${relative}: ${error.message}`);
          files.push({path:relative, runtimeUnreadable:true, skipReason, error:errorRecord(error, 'runtime-file')});
        }
      }
    }
  }
  walk('');
  return files.sort((a,b) => a.path.localeCompare(b.path));
}
export function collectEvidenceFiles(root, versions, {readFile = fs.readFileSync} = {}) {
  const ids = versions.map(item => typeof item === 'string' ? item : item.expectedVersion);
  requireCondition(ids.every(id => VERSION.test(id)), 'valid version identities required for runtime isolation');
  return walkFiles(root, {isolatedVersions:ids, readFile});
}
export function readVaultManifest(source, protectedPaths = [], frozenIdentity = null) {
  requireCondition(path.isAbsolute(source), 'source Vault must be absolute');
  assertOutsideProtected(source, protectedPaths, 'source Vault');
  requireCondition(fs.lstatSync(source).isDirectory() && !fs.lstatSync(source).isSymbolicLink(), 'source must be a real directory');
  requireCondition(fs.realpathSync(source) === path.resolve(source), 'source path must resolve to itself');
  requireCondition(!fs.existsSync(path.join(source, '.obsidian')), 'source contains .obsidian; refusing user/production Vault');
  if (frozenIdentity) requireCondition(fs.realpathSync.native(source) === path.resolve(frozenIdentity.path), 'source is not the frozen accepted B19-T03 Vault');
  const manifestPath = path.join(source, 'export-manifest.json');
  requireCondition(fs.statSync(manifestPath).isFile(), 'source has no export-manifest.json');
  if (frozenIdentity) requireCondition(fileSha256(manifestPath) === frozenIdentity.manifestSha256, 'source is not the frozen accepted B19-T03 Vault');
  const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'));
  requireCondition(Array.isArray(manifest.files) && manifest.files.length > 0, 'manifest files must be nonempty');
  if (manifest.summary?.file_count !== undefined) requireCondition(Number.isSafeInteger(manifest.summary.file_count) && manifest.summary.file_count === manifest.files.length, 'manifest file_count mismatch');
  const mdCount = manifest.files.filter(item => item.path.endsWith('.md')).length;
  if (manifest.summary?.md_count !== undefined) requireCondition(Number.isSafeInteger(manifest.summary.md_count) && manifest.summary.md_count === mdCount, 'manifest md_count mismatch');
  const seen = new Set();
  let bytes = 0;
  for (const item of manifest.files) {
    safeRelative(item.path);
    const folded = process.platform === 'win32' ? item.path.toLowerCase() : item.path;
    requireCondition(!seen.has(folded), `duplicate manifest path: ${item.path}`);
    seen.add(folded);
    requireCondition(Number.isSafeInteger(item.fingerprint?.bytes) && item.fingerprint.bytes >= 0, `bad byte count: ${item.path}`);
    requireCondition(HEX_256.test(item.fingerprint?.sha256 || ''), `bad SHA-256: ${item.path}`);
    bytes += item.fingerprint.bytes;
  }
  if (manifest.summary?.total_bytes !== undefined) requireCondition(Number.isSafeInteger(manifest.summary.total_bytes) && manifest.summary.total_bytes === bytes, 'manifest total_bytes mismatch');
  const actual = walkFiles(source);
  const actualMap = new Map(actual.map(item => [item.path, item]));
  requireCondition(actualMap.delete('export-manifest.json'), 'manifest disappeared during scan');
  requireCondition(actualMap.size === manifest.files.length, `source layout mismatch: ${actualMap.size} payload files versus ${manifest.files.length}`);
  for (const item of manifest.files) {
    const found = actualMap.get(item.path);
    requireCondition(found, `source file absent: ${item.path}`);
    requireCondition(found.bytes === item.fingerprint.bytes && found.sha256 === item.fingerprint.sha256.toLowerCase(), `source file fingerprint mismatch: ${item.path}`);
    actualMap.delete(item.path);
  }
  requireCondition(actualMap.size === 0, `unlisted source files: ${[...actualMap.keys()].join(', ')}`);
  if (frozenIdentity) requireCondition(manifest.run_id === frozenIdentity.runId && manifest.files.length === frozenIdentity.files && mdCount === frozenIdentity.markdown, 'frozen Vault run/file/Markdown identity mismatch');
  const sourceGraph = buildSourceLinkGraph(source, manifest.files.map(item => item.path));
  if (frozenIdentity) requireCondition(sourceGraph.length === frozenIdentity.internalLinks && sourceGraph.every(item => item.classification === 'internal'), 'frozen Vault internal-link count mismatch');
  return {manifest, inventory:actual, manifestSha256:fileSha256(manifestPath), sourceGraph, summary:{file_count:manifest.files.length, md_count:mdCount, total_bytes:bytes}};
}
export function verifyExecutablePin({exe, expectedVersion, expectedSha256}, protectedPaths = []) {
  requireCondition(process.platform === 'win32', 'real Obsidian execution requires Windows');
  requireCondition(path.isAbsolute(exe) && path.basename(exe).toLowerCase() === 'obsidian.exe', 'explicit absolute Obsidian.exe required');
  requireCondition(VERSION.test(expectedVersion), 'invalid expected version label');
  requireCondition(HEX_256.test(expectedSha256 || ''), 'official executable SHA-256 pin required');
  assertOutsideProtected(exe, protectedPaths, 'executable');
  requireCondition(fs.lstatSync(exe).isFile() && !fs.lstatSync(exe).isSymbolicLink(), 'executable must be a regular file');
  const actualSha256 = fileSha256(exe);
  requireCondition(actualSha256 === expectedSha256.toLowerCase(), `executable pin mismatch for ${expectedVersion}`);
  return {exe, expectedVersion, expectedSha256:actualSha256};
}
export function verifyModulePin(modulePath, expectedSha256) {
  requireCondition(path.isAbsolute(modulePath) && fs.statSync(modulePath).isFile(), 'absolute playwright-core module path required');
  requireCondition(HEX_256.test(expectedSha256 || ''), 'playwright-core SHA-256 pin required');
  const actualSha256 = fileSha256(modulePath);
  requireCondition(actualSha256 === expectedSha256.toLowerCase(), 'playwright-core pin mismatch');
  return {modulePath, sha256:actualSha256};
}
function packageFiles(root) {
  requireCondition(fs.lstatSync(root).isDirectory() && !fs.lstatSync(root).isSymbolicLink(), 'Playwright package must be a real directory');
  const actualRoot = fs.realpathSync.native(root);
  return {root:process.platform === 'win32' ? actualRoot : actualRoot.replace(/^\/mnt\/([a-z])\//i, (_, drive) => drive.toUpperCase() + ':/'), files:walkFiles(root).map(item => ({path:item.path.split(path.sep).join('/'), bytes:item.bytes, sha256:item.sha256}))};
}
export function verifyPlaywrightPin(modulePath, expected) {
  requireCondition(path.isAbsolute(modulePath) && path.basename(modulePath) === 'index.mjs', 'explicit absolute playwright/index.mjs required');
  const playwrightRoot = path.dirname(modulePath), nodeModules = path.dirname(playwrightRoot);
  requireCondition(path.basename(playwrightRoot) === 'playwright' && path.basename(nodeModules) === 'node_modules', 'playwright must be a direct node_modules dependency');
  const manifest = JSON.parse(fs.readFileSync(path.join(playwrightRoot, 'package.json'), 'utf8'));
  requireCondition(manifest.name === 'playwright' && manifest.dependencies?.['playwright-core'], 'exact playwright-core dependency declaration required');
  const coreRoot = path.join(nodeModules, 'playwright-core');
  const coreManifest = JSON.parse(fs.readFileSync(path.join(coreRoot, 'package.json'), 'utf8'));
  requireCondition(coreManifest.name === 'playwright-core' && coreManifest.version === manifest.dependencies['playwright-core'], 'playwright-core dependency version mismatch');
  const packages = [packageFiles(playwrightRoot), packageFiles(coreRoot)];
  const actual = {entry:'index.mjs', packages, files:Object.fromEntries(packages.flatMap(item => item.files.map(file => [`${path.basename(item.root)}/${file.path}`, file.sha256])))};
  requireCondition(HEX_256.test(expected?.sha256 || '') && expected?.entry === actual.entry, 'frozen dependency-tree manifest and entry SHA required');
  requireCondition(fileSha256(modulePath) === expected.sha256.toLowerCase(), 'playwright entry SHA mismatch');
  requireCondition(JSON.stringify(expected.packages) === JSON.stringify(actual.packages), 'Playwright/playwright-core package file set or SHA mismatch');
  return {modulePath, sha256:expected.sha256.toLowerCase(), ...actual};
}
export function verifyRuntimeVersion(expectedVersion, userAgent) {
  const matches = [...String(userAgent).matchAll(new RegExp(OBSIDIAN_VERSION, 'gi'))].map(match => match[1]);
  return matches.length > 0 && matches.every(version => version === expectedVersion);
}
function normalizeRecordPath(value) { return String(value || '').replace(/^\//, '').replaceAll(WINDOWS_SEPARATOR, '/'); }
function hasAnchor(record, link) {
  const match = String(link.link || '').match(/#(.*)$/);
  if (!match) return true;
  const anchor = match[1];
  if (anchor.startsWith('^')) return (record.blocks || []).some(block => block.id === anchor.slice(1));
  let wanted;
  try { wanted = decodeURIComponent(anchor).replace(/#.*$/, '').trim().toLowerCase(); }
  catch { return false; }
  return (record.headings || []).some(heading => String(heading.heading).trim().toLowerCase() === wanted);
}
export function resolveMarkdownTarget(source, raw, files) {
  requireCondition(typeof raw === 'string' && raw.trim(), 'link destination must be nonempty');
  const destination = raw.trim();
  if (destination.startsWith('#')) return {source, target:source, anchor:destination.slice(1), kind:'internal'};
  if (/^(?:[a-z][a-z0-9+.-]*:|\\\\|\/)/i.test(destination)) return {source, raw:destination, kind:'external', target:null, anchor:null};
  const match = destination.match(/^([^#]*)(?:#(.*))?$/s);
  let decoded;
  try { decoded = decodeURIComponent(match[1]); } catch { return {source, raw:destination, kind:'error', target:null, anchor:null, parseError:'invalid URL encoding'}; }
  const linkPath = decoded.replace(/\\([ !#()\\[\]])/g, '$1').replaceAll(String.fromCharCode(92), '/');
  const candidate = path.posix.normalize(path.posix.join(path.posix.dirname(source), linkPath));
  const target = [candidate, candidate + '.md'].find(file => files.includes(file));
  return {source, raw:destination, kind:target ? 'internal' : 'unresolved', target:target || null, anchor:match[2] || null};
}
export function buildSourceLinkGraph(root, files) {
  const records = [];
  for (const source of files.filter(file => file.endsWith('.md'))) {
    const text = fs.readFileSync(path.join(root, ...source.split('/')), 'utf8');
    const pattern = /!?\[([^\]\n]*)\]\(\s*(<[^>\n]*>|(?:\\.|[^()\s]|\([^)\n]*\))*)(?:\s+[^)]*)?\)/g;
    for (const match of text.matchAll(pattern)) {
      let raw = match[0].slice(match[0].indexOf('(') + 1, -1).trim();
      if (raw.startsWith('<')) raw = raw.slice(1, raw.indexOf('>'));
      else raw = raw.split(/\s+/)[0];
      const resolved = resolveMarkdownTarget(source, raw, files);
      records.push({source, link:raw, original:match[0], raw:match[0], offset:match.index, embed:match[0].startsWith('!'), expectedTarget:resolved.target, expectedAnchor:resolved.anchor || null, classification:resolved.kind, parseError:resolved.parseError || null});
    }
  }
  return records.sort((a,b) => a.source.localeCompare(b.source) || a.offset - b.offset);
}
/** Runs unchanged in page.evaluate: wait for the real workspace and file caches. */
export async function collectMetadataCache(app, markdownPaths, {timeoutMs = 15000, pollIntervalMs = 250} = {}) {
  const records = {};
  const recordErrors = [];
  const paths = Array.isArray(markdownPaths) ? [...new Set(markdownPaths)] : [];
  const fail = message => { throw new Error(message); };
  try {
    if (!paths.length || paths.some(item => typeof item !== 'string' || !item.endsWith('.md'))) fail('manifest Markdown paths missing or invalid');
    if (!app?.vault || !app?.metadataCache || !app?.workspace) fail('Obsidian vault, metadataCache, or workspace unavailable');
    let callbackReady = false;
    if (app.workspace.layoutReady !== true && typeof app.workspace.onLayoutReady === 'function') app.workspace.onLayoutReady(() => { callbackReady = true; });
    const deadline = Date.now() + timeoutMs;
    while (app.workspace.layoutReady !== true && !callbackReady && Date.now() < deadline) await new Promise(resolve => setTimeout(resolve, pollIntervalMs));
    if (app.workspace.layoutReady !== true && !callbackReady) fail('workspace layoutReady timed out');

    const pending = new Set(paths);
    while (pending.size && Date.now() <= deadline) {
      for (const sourcePath of [...pending]) {
        const file = app.vault.getAbstractFileByPath(sourcePath);
        if (!file) continue;
        if (file.extension !== 'md' || file.path !== sourcePath) fail('manifest file identity mismatch: ' + sourcePath);
        const cache = app.metadataCache.getFileCache(file);
        if (!cache) continue;
        const resolvedLinks = app.metadataCache.resolvedLinks;
        if (!resolvedLinks || typeof resolvedLinks !== 'object' || Array.isArray(resolvedLinks)) continue;
        const resolveLink = link => {
          const linkpath = String(link?.link || '').split('#')[0];
          const target = linkpath && typeof app.metadataCache.getFirstLinkpathDest === 'function'
            ? app.metadataCache.getFirstLinkpathDest(linkpath, sourcePath)
            : (linkpath ? null : file);
          return {...link, resolvedPath:target?.path || null};
        };
        records[sourcePath] = {
          ...cache,
          file:{path:file.path},
          links:Array.isArray(cache.links) ? cache.links.map(resolveLink) : [],
          embeds:Array.isArray(cache.embeds) ? cache.embeds.map(resolveLink) : [],
          headings:Array.isArray(cache.headings) ? cache.headings : [],
          blocks:cache.blocks && typeof cache.blocks === 'object' && !Array.isArray(cache.blocks) ? cache.blocks : {},
        };
        pending.delete(sourcePath);
      }
      if (pending.size) await new Promise(resolve => setTimeout(resolve, pollIntervalMs));
    }
    for (const sourcePath of pending) recordErrors.push('missing real file or metadata cache: ' + sourcePath);
  } catch (error) {
    recordErrors.push(error?.message || String(error));
  }
  return {records, recordErrors};
}
export function buildLinkCoverage(records, sourceGraph, expectedMarkdownPaths = null) {
  requireCondition(records && typeof records === 'object' && !Array.isArray(records), 'metadataCache records missing');
  requireCondition(Array.isArray(sourceGraph), 'independent source Markdown link graph required');
  const expected = new Set(expectedMarkdownPaths || Object.keys(records).map(normalizeRecordPath));
  const byFile = new Map();
  for (const [key, value] of Object.entries(records)) byFile.set(normalizeRecordPath(records[key]?.file?.path || key), value);
  const missingRecords = [...expected].filter(file => !byFile.has(file)).sort();
  const recordErrors = Object.keys(records).filter(key => !expected.has(normalizeRecordPath(records[key]?.file?.path || key))).map(file => `unexpected cache record: ${file}`);
  const items = [], anchorMissing = [], invalidTargets = [], unresolved = [];
  for (const [source, record] of byFile) {
    for (const [targetPath, count] of Object.entries(record.resolvedLinks || {})) {
      if (!byFile.has(targetPath) || !Number.isSafeInteger(count) || count < 1) unresolved.push({source, targetPath, count, reason:'missing target or invalid resolved count'});
    }
    for (const [targetPath, count] of Object.entries(record.unresolvedLinks || {})) unresolved.push({source, targetPath, count, reason:'Obsidian unresolvedLinks'});
  }
  const sourceIndex = new Map();
  for (const item of sourceGraph) {
    if (!sourceIndex.has(item.source)) sourceIndex.set(item.source, []);
    sourceIndex.get(item.source).push(item);
  }
  for (const [source, record] of byFile) {
    const expectedLinks = sourceIndex.get(source) || [];
    const actual = [...(record.links || []).map(link => ({...link, embed:false})), ...(record.embeds || []).map(link => ({...link, embed:true}))]
      .filter(link => !link.original || expectedLinks.some(item => item.raw === link.original));
    const used = new Set();
    for (let i = 0; i < expectedLinks.length; i++) {
      const expectedLink = expectedLinks[i];
      const index = actual.findIndex((link, at) => !used.has(at) && link.original === expectedLink.raw && link.link === expectedLink.link && link.embed === expectedLink.embed);
      if (index < 0) { recordErrors.push(`source Markdown link absent in metadata: ${source}:${expectedLink.offset}`); continue; }
      used.add(index);
      const observed = actual[index];
      const item = {...expectedLink, targets:[], resolverPath:observed.resolvedPath || null, resolvedPaths:observed.resolvedPath ? [observed.resolvedPath] : [], resolverMissing:[], anchorResolved:true};
      if (item.classification !== 'internal') invalidTargets.push({source, offset:item.offset, classification:item.classification, raw:item.raw, parseError:item.parseError});
      if (observed.resolvedPath !== item.expectedTarget || !byFile.has(item.expectedTarget)) item.targetMismatch = true;
      const target = byFile.get(item.expectedTarget);
      if (item.expectedAnchor && target) {
        const anchor = item.expectedAnchor.replace(/^#/, '');
        item.anchorResolved = anchor.startsWith('^') ? Object.keys(target.blocks || {}).includes(anchor.slice(1)) : (target.headings || []).some(h => h.heading === anchor);
        if (!item.anchorResolved) anchorMissing.push({source, link:item.link, targetPath:item.expectedTarget, reason:'heading_or_block_absent'});
      }
      if (!unresolved.some(entry => entry.source === source)) {
        const remaining = {...(record.resolvedLinks || {})};
        for (const expectedTarget of expectedLinks.filter(link => link.classification === 'internal' && link.expectedTarget).map(link => link.expectedTarget)) {
          if (!Number.isSafeInteger(remaining[expectedTarget]) || remaining[expectedTarget] < 1) item.targetMismatch = true;
          else remaining[expectedTarget] -= 1;
        }
        if (Object.values(remaining).some(count => count !== 0)) item.targetMismatch = true;
        item.targets = Object.entries(record.resolvedLinks || {}).filter(([targetPath, count]) => byFile.has(targetPath) && count > 0).map(([targetPath, count]) => ({path:targetPath, count}));
      } else item.unresolved = true;
      items.push(item);
    }
  }
  if (missingRecords.length || recordErrors.length || anchorMissing.length || invalidTargets.length || unresolved.length || items.some(item => item.targetMismatch || item.unresolved)) recordErrors.push('source graph is not fully traversable');
  if (sourceGraph.length === 0 && expected.size > 0 && !recordErrors.length) recordErrors.push('source graph unexpectedly empty for nonempty Markdown Vault');
  const status = recordErrors.length ? 'failed' : 'ready';
  const uniqueTargets = [...new Set(items.flatMap(item => item.targets.map(target => target.path)))].sort();
  return {status, linkCoverageExecuted:false, recordCount:byFile.size, parsedMarkdownPaths:[...byFile.keys()].sort(), missingRecords, recordErrors, recordLinkCount:items.length, uniqueTargetCount:uniqueTargets.length, uniqueTargets, records:items, anchorMissing, invalidTargets, unresolved};
}
export function evaluateLinkCoverage(coverage, attempts, screenshotCount) {
  if (coverage.status === 'not_present') return {pass:false, linkCoverageExecuted:false, reason:'link coverage not established; not_present is not acceptance', openFailureCount:0};
  const screenshots = Array.isArray(screenshotCount) ? screenshotCount : Array.from({length:Number(screenshotCount) || 0}, (_, index) => index);
  const identityValid = records => records.length === coverage.recordLinkCount && records.every((value, index) => value === index) && new Set(records).size === records.length;
  const failures = attempts.filter(item => !item.opened || !item.rendered || item.targetMismatch || item.unresolved);
  const attemptBijection = identityValid(attempts.map(item => item.index));
  const screenshotBijection = identityValid(screenshots);
  const pass = coverage.status === 'ready' && attemptBijection && screenshotBijection && failures.length === 0;
  return {pass, linkCoverageExecuted:pass, attemptCount:attempts.length, openFailureCount:failures.length, openFailures:failures, screenshotBijection, attemptBijection, reason:coverage.status === 'ready' ? null : coverage.recordErrors.join('; ') || 'coverage status not ready'};
}
export function compareVaultInventories(before, after, {runtimeUnreadable = false} = {}) {
  const isRuntimePath = relative => relative === '.obsidian' || relative.startsWith('.obsidian/');
  const oldMap = new Map(before.filter(item => !item.runtimeUnreadable).map(item => [item.path, item]));
  const newMap = new Map(after.filter(item => !(item.runtimeUnreadable && isRuntimePath(item.path) && oldMap.has(item.path))).map(item => [item.path, item]));
  const changed = [], missing = [], unexpected = [], runtime = [], unreadable = [];
  for (const [relative, item] of oldMap) {
    const current = newMap.get(relative);
    if (!current) {
      if (after.find(candidate => candidate.path === relative)?.runtimeUnreadable) unreadable.push(relative);
      else missing.push(relative);
    } else if (current.sha256 !== item.sha256 || current.bytes !== item.bytes) changed.push(relative);
    newMap.delete(relative);
  }
  for (const relative of newMap.keys()) (relative === '.obsidian' || relative.startsWith('.obsidian/') ? runtime : unexpected).push(relative);
  for (const item of [...before, ...after].filter(item => item.runtimeUnreadable && isRuntimePath(item.path))) unreadable.push({path:item.path, ...item.error});
  const invalidRuntime = [...before, ...after].filter(item => item.runtimeUnreadable && !isRuntimePath(item.path));
  requireCondition(invalidRuntime.length === 0, `Vault payload hash/read failed: ${invalidRuntime.map(item => item.path).join(', ')}`);
  return {pass:changed.length === 0 && missing.length === 0 && unexpected.length === 0, changed, missing, unexpectedAdditionalFiles:unexpected, runtimeOnlyFiles:runtime.sort(), runtimeUnreadable:unreadable};
}
export function assertNetworkUrlAllowed(rawUrl) {
  try {
    const url = new URL(rawUrl);
    if (['app:', 'file:', 'data:', 'blob:', 'about:', 'devtools:'].includes(url.protocol)) return true;
    return ['http:', 'https:', 'ws:', 'wss:'].includes(url.protocol) && ['127.0.0.1', 'localhost', '::1'].includes(url.hostname);
  } catch { return false; }
}
export function sourceFormatRequirements(markdown) {
  return {headings:/^#{1,6}\s/m.test(markdown), lists:/^\s*(?:[-*+]|\d+\.)\s/m.test(markdown), tables:/^\s*\|.*\|\s*$/m.test(markdown) && /^\s*\|?\s*:?-{3,}/m.test(markdown), callouts:/>\s*\[!\w+\]/i.test(markdown), math:/\$\$[\s\S]+?\$\$|(?<!\$)\$(?!\$)[^\n$]+(?<!\$)\$(?!\$)/.test(markdown), mermaid:/^```mermaid\s*$/im.test(markdown), images:/!\[[^\]]*\]\(|!\[\[/.test(markdown), metadata:/^---\s*\n[\s\S]*?\n---\s*(?:\n|$)/.test(markdown)};
}
export function formatFailures(required, dom) {
  const key = {headings:'headingCount', lists:'listItems', tables:'tables', callouts:'callouts', math:'math', mermaid:'mermaid', images:'images', metadata:'metadata'};
  return Object.entries(required).filter(([name, present]) => present && !(dom[key[name]] > 0)).map(([name]) => name);
}
async function reserveLoopbackPort() {
  const server = net.createServer();
  await new Promise((resolve, reject) => {server.once('error', reject); server.listen({host:'127.0.0.1', port:0, exclusive:true}, resolve);});
  const address = server.address();
  const port = typeof address === 'object' && address ? address.port : 0;
  await new Promise((resolve, reject) => server.close(error => error ? reject(error) : resolve()));
  requireCondition(Number.isInteger(port) && port > 0, 'failed to reserve dynamic loopback port');
  return port;
}
let activeContext = null;
function assertWithin(root, target) {
  requireCondition(pathContains(root, target), `artifact escapes EvidenceRoot: ${target}`);
  if (activeContext) assertCanonicalPath(target, {root:activeContext.evidenceRoot, outside:activeContext.protectedPaths});
  return target;
}
function writeEvidence(root, relative, value, {replace = false} = {}) {
  const target = assertWithin(root, path.join(root, ...relative.split('/')));
  fs.mkdirSync(path.dirname(target), {recursive:true});
  fs.writeFileSync(target, typeof value === 'string' ? value : json(value), replace ? undefined : {flag:'wx'});
  return target;
}
export function persistFailure(root, error, operation = 'acceptance', previous = null) {
  const failure = {schema:'noetome.obsidian-reading-failure.v1', generatedAt:now(), pass:false, error:errorRecord(error, operation), evidenceWriteErrors:[]};
  const directory = path.join(root, 'run');
  const result = previous ? {...previous, pass:false, fatal:previous.fatal || failure.error, failures:[...(Array.isArray(previous.failures) ? previous.failures : []), failure.error]} : {schema:'noetome.obsidian-reading.v1', pass:false, fatal:failure.error, failures:[failure.error], runtimeFailure:failure.error.message};
  for (const [name, value] of [['result.json', result], ['failure.json', failure]]) {
    try { writeEvidence(directory, name, value, {replace:true}); }
    catch (writeError) { failure.evidenceWriteErrors.push(errorRecord(writeError, `write-${name}`)); }
  }
  if (failure.evidenceWriteErrors.length) {
    try { writeEvidence(directory, 'failure.json', failure, {replace:true}); }
    catch (writeError) { failure.evidenceWriteErrors.push(errorRecord(writeError, 'rewrite-failure.json')); }
  }
  return {directory, result, failure};
}
async function screenshotEvidence(page, screens, filename, metadata) {
  const target = path.join(screens, filename);
  await page.screenshot({path:target});
  let bytes, hash, attempts = 0, lastError = null;
  while (attempts < 5) {
    attempts++;
    try { const data = fs.readFileSync(target); bytes = data.length; hash = sha256(data); lastError = null; break; }
    catch (error) { lastError = errorRecord(error, 'screenshot-read'); if (!['EBUSY', 'EPERM', 'EACCES'].includes(error.code)) throw error; await sleep(100 * attempts); }
  }
  requireCondition(!lastError, `screenshot remained unreadable after ${attempts} attempts: ${filename}: ${lastError?.code}: ${lastError?.message}`);
  return {...metadata, path:`screens/${filename}`, bytes, sha256:hash, readAttempts:attempts};
}
function copyVault(source, vault) {
  newDirectory(vault, 'test Vault copy');
  for (const item of walkFiles(source)) {
    const target = assertWithin(vault, path.join(vault, ...item.path.split('/')));
    fs.mkdirSync(path.dirname(target), {recursive:true});
    fs.copyFileSync(path.join(source, ...item.path.split('/')), target, fs.constants.COPYFILE_EXCL);
  }
  return compareVaultInventories(walkFiles(source), walkFiles(vault));
}
async function poll(fn, timeoutMs, intervalMs = 250) {
  const deadline = Date.now() + timeoutMs;
  let lastError;
  while (Date.now() < deadline) {
    try { const result = await fn(); if (result) return result; } catch (error) { lastError = String(error); }
    await sleep(intervalMs);
  }
  throw new RunnerError(`timed out${lastError ? ': ' + lastError : ''}`);
}

const pathsEquivalent = (left, right) => typeof left === 'string' && typeof right === 'string'
  && path.win32.normalize(left).replace(/\\+$/,'').toLowerCase() === path.win32.normalize(right).replace(/\\+$/,'').toLowerCase();
const matchesProfileCommandLine = (commandLine, profilePath) => {
  if (!profilePath) return true;
  if (typeof commandLine !== 'string') return false;
  const profile = path.win32.normalize(profilePath).replace(/\\+$/,'').replace(/"/g,'').toLowerCase();
  return commandLine.toLowerCase().split(/(--user-data-dir=)/).slice(2).some(part => {
    const match=part.match(/^"([^"]+)"|^([^\s]+)/);
    return Boolean(match && path.win32.normalize(match[1] ?? match[2]).replace(/\\+$/,'').toLowerCase() === profile);
  });
};
const processPid = value => Number.isSafeInteger(value) && value > 0 ? value : null;
const sameProcessIdentity = (current, verified) => Boolean(current && verified
  && current.ProcessId === verified.ProcessId
  && current.CreationDate === verified.CreationDate
  && typeof current.ExecutablePath === 'string' && current.ExecutablePath.length > 0
  && typeof verified.ExecutablePath === 'string'
  && pathsEquivalent(current.ExecutablePath, verified.ExecutablePath)
  && matchesProfileCommandLine(current.CommandLine, verified.profilePath));
export async function observeSpawnedTree(root, createdAt, previous = [], identity = {}, run = runProcess) {
  const rootPid = processPid(root);
  requireCondition(rootPid !== null, 'spawned root requires a valid positive PID');
  requireCondition(process.platform === 'win32', 'CIM observation requires Windows');
  requireCondition(path.win32.isAbsolute(identity.executablePath || '') && path.win32.isAbsolute(identity.profilePath || ''), 'CIM ownership requires absolute executable and profile paths');
  requireCondition(Array.isArray(previous) && previous.every(item => Number.isInteger(item.ProcessId) && Number.isInteger(item.ParentProcessId) && normalizeCimCreationDate(item.CreationDate) !== null && pathsEquivalent(item.ExecutablePath, identity.executablePath) && matchesProfileCommandLine(item.CommandLine, identity.profilePath)), 'invalid verified descendant history');
  const command = `$ErrorActionPreference='Stop'; try { $root=${root}; $start=[DateTimeOffset]::Parse('${createdAt}',[Globalization.CultureInfo]::InvariantCulture,[Globalization.DateTimeStyles]::AdjustToUniversal); $exe='${String(identity.executablePath || '').replaceAll("'","''")}'; $profile='${String(identity.profilePath || '').replaceAll("'","''")}'; $rows=@(Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,CreationDate,ExecutablePath,CommandLine | Where-Object { $_.ProcessId -eq $root -or ([DateTimeOffset]$_.CreationDate -ge $start.AddSeconds(-2) -and $_.ExecutablePath -and $_.CommandLine -match ('(?i)(?:^|\\s)--user-data-dir="?' + [regex]::Escape($profile) + '"?(?=\\s|$)')) }); ConvertTo-Json -InputObject $rows -Compress -Depth 65 } catch { [Console]::Error.WriteLine($_.Exception.ToString()); exit 1 }`;
  const result = await run('powershell.exe',['-NoProfile','-NonInteractive','-Command',command],{timeoutMs:30000});
  requireCondition(result.code === 0, `CIM process-table query failed: ${result.stderr || result.stdout}`);
  requireCondition(!String(result.stderr || '').trim(), `CIM process-table query returned an error stream: ${result.stderr}`);
  const output = String(result.stdout || '').trim();
  let raw;
  try { raw = output === '' || output === 'null' ? [] : JSON.parse(output); } catch (error) { throw new RunnerError(`CIM process-table JSON invalid or incomplete: ${error.message}`); }
  requireCondition(Array.isArray(raw), 'CIM process-table query must return an array or an explicit empty result');
  const table = new Map();
  for (const item of raw) {
    const pid = processPid(item?.ProcessId), ppid = processPid(item?.ParentProcessId);
    const created = normalizeCimCreationDate(item?.CreationDate);
    requireCondition(pid !== null && ppid !== null && !table.has(pid) && created !== null, 'CIM table requires unique PID/PPID and valid creation dates');
    table.set(pid, {...item, ProcessId:pid, ParentProcessId:ppid, CreationDate:created, profilePath:identity.profilePath});
  }
  const launchTime = Date.parse(createdAt), rootRecord = table.get(rootPid);
  const expectedRootCreation = normalizeCimCreationDate(identity.creationDate);
  requireCondition(expectedRootCreation !== null && Number.isFinite(launchTime), 'verified root creation timestamp and valid launch timestamp are required');
  const rootAlive = Boolean(rootRecord && Number.isFinite(launchTime)
    && Math.abs(rootRecord.CreationDate - launchTime) <= 60000
    && rootRecord.CreationDate === expectedRootCreation
    && (!identity.executablePath || pathsEquivalent(rootRecord.ExecutablePath, identity.executablePath)));
  let history = {rootCreation:expectedRootCreation, records:new Map(previous.map(item => [item.ProcessId, item]))};
  if (!rootAlive) {
    if (rootRecord) throw new RunnerError('spawned root identity mismatch');
    for (const verified of history.records.values()) {
      const current = table.get(verified.ProcessId);
      if (current && !sameProcessIdentity(current, verified)) throw new RunnerError('verified descendant identity changed after root exit');
    }
    return [...history.records.values()].filter(verified => sameProcessIdentity(table.get(verified.ProcessId), verified));
  }
  requireCondition(history.rootCreation === rootRecord.CreationDate, 'spawned root creation identity changed');
  const childrenByParent = new Map();
  for (const row of table.values()) {
    if (!childrenByParent.has(row.ParentProcessId)) childrenByParent.set(row.ParentProcessId, []);
    childrenByParent.get(row.ParentProcessId).push(row);
  }
  const visited = new Set([rootPid]), frontier = [{pid:rootPid, depth:0}];
  while (frontier.length > 0) {
    const {pid:parent, depth} = frontier.shift();
    for (const child of childrenByParent.get(parent) || []) {
      if (visited.has(child.ProcessId)) throw new RunnerError(`CIM ancestry cycle at PID ${child.ProcessId}`);
      visited.add(child.ProcessId);
      const executableMatches = typeof child.ExecutablePath === 'string' && child.ExecutablePath.length > 0
        && (!identity.executablePath || pathsEquivalent(child.ExecutablePath, identity.executablePath));
      const profileMatches = typeof child.CommandLine === 'string' && child.CommandLine.length > 0
        && matchesProfileCommandLine(child.CommandLine, identity.profilePath);
      if (executableMatches && profileMatches) history.records.set(child.ProcessId, child);
      if (depth >= 64) throw new RunnerError('CIM ancestry exceeds depth limit 65');
      frontier.push({pid:child.ProcessId, depth:depth+1});
    }
  }
  const active = [...history.records.values()].filter(verified => sameProcessIdentity(table.get(verified.ProcessId), verified));
  history.records = new Map(active.map(row => [row.ProcessId, row]));
  return active;
}
export async function runProcess(exe, args, {timeoutMs = 30000, cwd, env = process.env, killGraceMs = 1000} = {}) {
  requireCondition(typeof exe === 'string' && exe.length > 0 && Array.isArray(args), 'runProcess requires an executable and argument array');
  requireCondition(Number.isFinite(timeoutMs) && timeoutMs > 0 && Number.isFinite(killGraceMs) && killGraceMs > 0, 'runProcess timeouts must be positive');
  // Temporary files avoid Windows sandbox pipe-capture EPERM without invoking a shell.
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'noetome-run-process-'));
  const stdoutPath = path.join(directory, 'stdout.txt'), stderrPath = path.join(directory, 'stderr.txt');
  let stdoutFd, stderrFd, child;
  const startedAt = Date.now();
  try {
    stdoutFd = fs.openSync(stdoutPath, 'wx', 0o600);
    stderrFd = fs.openSync(stderrPath, 'wx', 0o600);
    child = spawn(exe, args, {cwd, env, stdio:['ignore', stdoutFd, stderrFd], windowsHide:true});
    fs.closeSync(stdoutFd); stdoutFd = undefined;
    fs.closeSync(stderrFd); stderrFd = undefined;
  } catch (error) {
    for (const fd of [stdoutFd, stderrFd]) { if (fd !== undefined) { try { fs.closeSync(fd); } catch {} } }
    fs.rmSync(directory, {recursive:true, force:true});
    throw error;
  }
  const outcome = await new Promise(resolve => {
    let spawnError = null, timeoutError = null, settled = false, killTimer, abandonedTimer;
    const finish = (code, signal) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer); clearTimeout(killTimer); clearTimeout(abandonedTimer);
      resolve({pid:child.pid || null, code, signal, timedOut:timeoutError !== null, error:spawnError || timeoutError ? errorRecord(spawnError || timeoutError, spawnError ? 'spawn' : 'timeout') : null, durationMs:Date.now() - startedAt});
    };
    child.once('error', error => { spawnError = error; });
    child.once('close', (code, signal) => finish(code, signal));
    const forceKill = () => {
      if (settled) return;
      try { child.kill('SIGKILL'); }
      catch (error) { timeoutError ||= error; finish(child.exitCode, child.signalCode); return; }
      abandonedTimer = setTimeout(() => { timeoutError ||= new RunnerError('direct child did not exit after SIGKILL'); finish(child.exitCode, child.signalCode); }, killGraceMs);
    };
    const timer = setTimeout(() => {
      if (settled || child.exitCode !== null || child.signalCode !== null) return;
      timeoutError = new RunnerError(`direct child exceeded ${timeoutMs}ms`); timeoutError.code = 'ETIMEDOUT';
      try { child.kill('SIGTERM'); } catch (error) { spawnError ||= error; }
      killTimer = setTimeout(forceKill, killGraceMs);
    }, timeoutMs);
  });
  try { return {...outcome, stdout:fs.readFileSync(stdoutPath, 'utf8'), stderr:fs.readFileSync(stderrPath, 'utf8')}; }
  finally { fs.rmSync(directory, {recursive:true, force:true}); }
}
async function ownedProcessIdentity(child, executablePath, timeoutMs = 10000) {
  requireCondition(Number.isSafeInteger(child.pid) && child.pid > 0, 'spawn did not yield a PID');
  const exited = new Promise(resolve => { if (child.exitCode !== null || child.signalCode !== null) resolve(); else { child.once('exit', () => resolve()); child.once('error', () => resolve()); } });
  await Promise.race([exited, sleep(100)]);
  const quote = value => `'${String(value).replaceAll("'", "''")}'`;
  const command = `$p = Get-CimInstance Win32_Process -Filter 'ProcessId=${child.pid}' -ErrorAction Stop; if (-not $p) { exit 3 }; if ($p.ExecutablePath -ine ${quote(executablePath)}) { exit 4 }; $p | Select-Object ProcessId,CreationDate,ExecutablePath,CommandLine | ConvertTo-Json -Compress`;
  const result = await runProcess('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', command], {timeoutMs});
  if (result.code === 3 && (child.exitCode !== null || child.signalCode !== null)) return null;
  requireCondition(result.code === 0, `cannot establish spawned-process ownership: ${result.stderr || result.code}`);
  const process = JSON.parse(result.stdout);
  requireCondition(process.ProcessId === child.pid && typeof process.CreationDate === 'string', 'incomplete spawned-process identity');
  return {pid:process.ProcessId, creationDate:process.CreationDate instanceof Date ? process.CreationDate.toISOString() : normalizeCimCreationDate(process.CreationDate), executablePath:process.ExecutablePath, profilePath:process.CommandLine?.match(/--user-data-dir="([^"]+)"/)?.[1] || process.CommandLine?.match(/--user-data-dir=([^\s]+)/)?.[1] || null};
}
export function normalizeCimCreationDate(value) {
  if (value instanceof Date) return value.getTime();
  if (typeof value === 'number' && Number.isFinite(value)) return value;
  if (typeof value !== 'string' || !value.trim()) return null;
  const wrapped = value.match(/^\\?\/Date\((-?\d+)([+-]\d{4})?\)\\?\/$/);
  if (wrapped) {
    const epoch = Number(wrapped[1]);
    return Number.isSafeInteger(epoch) ? epoch : null;
  }
  const cim = value.match(/^(\d{4})(\d{2})(\d{2})(\d{2})(\d{2})(\d{2})\.(\d{3})\d{3}([+-])(\d{3})$/);
  if (cim) {
    const [,year,month,day,hour,minute,second,millisecond,sign,offset] = cim;
    return Date.UTC(+year,+month-1,+day,+hour,+minute,+second,+millisecond) - (sign === '+' ? 1 : -1) * Number(offset) * 60000;
  }
  const epoch = Date.parse(value);
  return Number.isFinite(epoch) ? epoch : null;
}
function processIdentity(value) {
  const creationDate = normalizeCimCreationDate(value?.CreationDate ?? value?.creationDate);
  requireCondition(Number.isSafeInteger(value?.ProcessId ?? value?.pid) && (value?.ProcessId ?? value?.pid) > 0 && creationDate !== null && typeof (value?.ExecutablePath ?? value?.executablePath) === 'string' && (value?.ExecutablePath ?? value?.executablePath), 'invalid process identity');
  return {ProcessId:value.ProcessId ?? value.pid, ParentProcessId:value.ParentProcessId ?? null, CreationDate:creationDate, ExecutablePath:value.ExecutablePath ?? value.executablePath};
}
function isSameProcess(process, identity) {
  if (!identity) return false;
  return process.ProcessId === identity.pid && process.CreationDate === normalizeCimCreationDate(identity.creationDate) && process.ExecutablePath.toLowerCase() === String(identity.executablePath).toLowerCase();
}
export async function stopSpawnedProcess(child, browser, rootStartedAt, port, identity, {timeoutMs = 60000, run = runProcess, wait = sleep, tree = observeSpawnedTree, exitWait = 8000} = {}) {
  const deadline = Date.now() + timeoutMs;
  const pollDelay = async ms => {
    if (ms <= 0) return false;
    try {
      // Poll waits are non-rejecting; remaining() bounds all verification queries.
      await Promise.race([Promise.resolve(wait(ms)).catch(() => {}), sleep(ms)]);
    } catch {}
    return true;
  };
  const remaining = () => Math.max(1, deadline - Date.now());
  const record = {pid:child?.pid || null, rootStartedAt, scope:'only_this_spawned_pid_and_proven_descendants', browserClosed:false, exitObserved:false, descendants:[], terminated:[], remainingProcesses:[], portClosed:false, pass:false, errors:[]};
  const capture = async (operation, fn) => { try { return await fn(); } catch (error) { record.errors.push(errorRecord(error, operation)); return null; } };
  const exitedPromise = child?.exitCode !== null || child?.signalCode !== null ? Promise.resolve(true) : new Promise(resolve => { child.once('exit', () => resolve(true)); child.once('error', () => resolve(true)); });
  await capture('browser-close', async () => { if (browser) await withDeadline(() => browser.close(), remaining(), 'browser close'); record.browserClosed = true; });
  record.exitObserved = await Promise.race([exitedPromise, pollDelay(Math.min(remaining(), exitWait)).then(() => false)]);
  let descendants = await capture('cim-before', () => withDeadline(() => tree(child.pid, rootStartedAt, [], identity, run), remaining(), 'CIM before cleanup'));
  if (descendants) record.descendants = descendants;
  const quote = value => `'${String(value).replaceAll("'", "''")}'`;
  if (!identity && (child.exitCode !== null || child.signalCode !== null)) record.exitedBeforeIdentity = true;
  else if (!identity || identity.pid !== child?.pid || normalizeCimCreationDate(identity.creationDate) === null || !identity.executablePath) record.errors.push(errorRecord(new RunnerError('missing this-spawn PID/creation/executable identity'), 'ownership'));
  const owned = identity && identity.pid === child?.pid && normalizeCimCreationDate(identity.creationDate) !== null && identity.executablePath;
  const rootMatches = item => item && isSameProcess(item, identity) && pathsEquivalent(item.ExecutablePath, identity.executablePath) && matchesProfileCommandLine(item.CommandLine, identity.profilePath);
  const queryRoot = async () => {
    const command = `$p = Get-CimInstance Win32_Process -Filter 'ProcessId=${child.pid}' -ErrorAction SilentlyContinue; if (-not $p) { exit 0 }; $p | Select-Object ProcessId,ParentProcessId,CreationDate,ExecutablePath,CommandLine | ConvertTo-Json -Compress`;
    const result = await run('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', command], {timeoutMs:remaining()});
    requireCondition(result?.code === 0, 'cannot recheck spawned root process');
    if (!result.stdout.trim()) return null;
    const item = JSON.parse(result.stdout);
    if (item === null) return null;
    requireCondition(matchesProfileCommandLine(item.CommandLine, identity.profilePath), 'spawned root profile identity changed');
    return {...processIdentity(item), CommandLine:item.CommandLine};
  };
  const attemptedTargets = new Set();
  const stopVerifiedTargets = async candidates => {
    const targets = candidates.map(item => {
      const normalized = processIdentity(item);
      requireCondition(pathsEquivalent(normalized.ExecutablePath, identity.executablePath) && matchesProfileCommandLine(item.CommandLine, identity.profilePath), 'descendant executable/profile identity verification failed');
      return normalized;
    }).filter(item => {
      const key = `${item.ProcessId}:${item.CreationDate}:${item.ExecutablePath.toLowerCase()}`;
      if (attemptedTargets.has(key)) return false;
      attemptedTargets.add(key);
      return true;
    });
    if (!targets.length) return;
    // Reverse depth, not CIM row order: every child precedes its verified parent.
    const lineage = new Map(targets.map(item => [item.ProcessId, item.ParentProcessId]));
    const depth = item => {
      let value = 0;
      const seen = new Set();
      for (let parent = lineage.get(item.ProcessId); lineage.has(parent) && !seen.has(parent); parent = lineage.get(parent)) {
        seen.add(parent);
        value++;
      }
      return value;
    };
    targets.sort((left, right) => depth(right) - depth(left) || right.ProcessId - left.ProcessId);
    const profilePattern = identity.profilePath ? `(?i)(?:^|\\s)--user-data-dir=(?:"${path.win32.normalize(identity.profilePath).replace(/\\+$/, '').replace(/"/g, '').replace(/[.*+?^${}()|[\]\\]/g, String.raw`\$&`)}"|${path.win32.normalize(identity.profilePath).replace(/\\+$/, '').replace(/"/g, '').replace(/[.*+?^${}()|[\]\\]/g, String.raw`\$&`)})(?=\\s|$)` : null;
    const expected = targets.map(item => ({pid:item.ProcessId, creationDate:item.CreationDate, executablePath:item.ExecutablePath, profilePattern}));
    const command = `$expected = ConvertFrom-Json ${quote(JSON.stringify(expected))}; $results = foreach ($item in $expected) { $targetPid = [int]$item.pid; try { $p = Get-CimInstance Win32_Process -Filter "ProcessId=$targetPid" -ErrorAction Stop; if ($null -eq $p) { [pscustomobject]@{ pid=$targetPid; status='absent' }; continue }; $profileMatches = -not $item.profilePattern -or [regex]::IsMatch([string]$p.CommandLine, [string]$item.profilePattern); if (([DateTimeOffset]$p.CreationDate).ToUnixTimeMilliseconds() -eq [long]$item.creationDate -and $p.ExecutablePath -ieq [string]$item.executablePath -and $profileMatches) { Stop-Process -Id $targetPid -Force -ErrorAction Stop; [pscustomobject]@{ pid=$targetPid; status='stopped' } } else { [pscustomobject]@{ pid=$targetPid; status='identity-mismatch' } } } catch { [pscustomobject]@{ pid=$targetPid; status='error'; message=$_.Exception.Message } } }; ConvertTo-Json -InputObject @($results) -Compress`;
    const result = await capture('stop-verified', () => withDeadline(() => run('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', command], {timeoutMs:remaining()}), remaining(), 'stop verified lineage'));
    if (!result) return;
    if (result.code !== 0) {
      record.errors.push(errorRecord(new RunnerError(`verified lineage stop failed: ${result.stderr || result.error?.message || result.code}`), 'stop-verified'));
      return;
    }
    // Exit code zero is only a submitted stop request; disappearance is proven below by CIM.
    if (!String(result.stdout || '').trim()) {
      record.errors.push(errorRecord(new RunnerError('verified lineage stop returned no per-process receipts'), 'stop-verified'));
      return;
    }
    try {
      const parsed = JSON.parse(result.stdout);
      const statuses = Array.isArray(parsed) ? parsed : [parsed];
      requireCondition(statuses.length === targets.length && targets.every(item => statuses.filter(status => status.pid === item.ProcessId).length === 1), 'verified lineage stop returned incomplete results');
      for (const status of statuses) requireCondition(['stopped', 'absent', 'identity-mismatch', 'error'].includes(status.status), `unknown verified process stop status: ${String(status.status)}`);
      for (const status of statuses) {
        if (status.status === 'stopped') record.terminated.push({pid:status.pid, result});
        else if (!['absent'].includes(status.status)) record.errors.push(errorRecord(new RunnerError(`verified process was not stopped: ${status.status}: ${status.message || ''}`), `stop-${status.pid}`));
      }
    } catch (error) { record.errors.push(errorRecord(error, 'stop-verified')); }
  };
  const rootErrorsBefore = record.errors.length;
  const rootBefore = owned ? await capture('root-before', () => withDeadline(queryRoot, remaining(), 'root process check')) : null;
  const rootBeforeKnown = record.errors.length === rootErrorsBefore;
  if (rootBefore && !rootMatches(rootBefore)) record.errors.push(errorRecord(new RunnerError('spawned root identity changed before cleanup'), 'root-before'));
  if (descendants && owned && rootBeforeKnown && (rootBefore === null || rootMatches(rootBefore))) {
    await capture('stop-verified', () => stopVerifiedTargets([...descendants, ...(rootBefore ? [rootBefore] : [])]));
  }
  let rootRemaining = rootBefore;
  let finalProcesses = null;
  while (Date.now() < deadline) {
    finalProcesses = await capture('cim-after', () => withDeadline(async () => {
      // Keep the same verified history even when the root has already exited.
      descendants = await tree(child.pid, rootStartedAt, descendants || [], identity, run);
      record.descendants = descendants;
      return descendants;
    }, remaining(), 'CIM after cleanup'));
    if (Array.isArray(finalProcesses)) record.descendants = finalProcesses;
    rootRemaining = await capture('root-after', () => withDeadline(queryRoot, remaining(), 'root process recheck'));
    if (rootRemaining && !rootMatches(rootRemaining)) {
      record.errors.push(errorRecord(new RunnerError('spawned PID was reused or identity changed'), 'root-after'));
      rootRemaining = {pid:child.pid, unverified:true};
    }
    if (owned && Array.isArray(finalProcesses) && (rootRemaining === null || rootMatches(rootRemaining))) {
      await capture('stop-verified', () => stopVerifiedTargets([...finalProcesses, ...(rootRemaining ? [rootRemaining] : [])]));
    }
    if (Array.isArray(finalProcesses) && finalProcesses.length === 0 && rootRemaining === null) break;
    if (Date.now() < deadline) await pollDelay(Math.min(100, remaining()));
  }
  record.remainingProcesses = [...(Array.isArray(finalProcesses) ? finalProcesses : [{unverifiedDescendants:true}]), ...(rootRemaining ? [rootRemaining] : [])];
  record.exitObserved = record.exitObserved === true || rootRemaining === null;
  const listener = await capture('port-check', () => withDeadline(() => run('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', `try { if (Get-NetTCPConnection -LocalAddress 127.0.0.1 -LocalPort ${port} -State Listen -ErrorAction Stop) { exit 2 } else { exit 0 } } catch { if ($_.FullyQualifiedErrorId -eq 'CmdletizationQuery_NotFound,Get-NetTCPConnection') { exit 0 }; [Console]::Error.WriteLine($_.Exception.ToString()); exit 1 }`], {timeoutMs:remaining()}), remaining(), 'port check'));
  record.portClosed = listener?.code === 0;
  record.dynamicCdpPortClosed = record.portClosed;
  record.pass = record.errors.length === 0 && record.remainingProcesses.length === 0 && record.exitObserved && record.portClosed;
  return record;
}
export async function domStats(page) {
  return page.evaluate(() => {
    const root = document.querySelector('.workspace-leaf.mod-active');
    const preview = root?.querySelector('.markdown-preview-view');
    const count = selector => root?.querySelectorAll(selector).length || 0;
    const left = document.querySelector('.workspace-split.mod-left-split');
    const right = document.querySelector('.workspace-split.mod-right-split');
    const rootSplit = root?.closest('.workspace-split');
    const activeLeaf = root;
    const geometry = element => {
      if (!element) return {present:false, width:0, height:0};
      const rect = element.getBoundingClientRect();
      const style = getComputedStyle(element);
      const width = rect.width || 0, height = rect.height || 0;
      return {present:true, width, height, visible:width > 0 && height > 0 && style.display !== 'none' && style.visibility !== 'hidden' && Number(style.opacity || 1) > 0};
    };
    const previewGeometry = geometry(preview);
    return {previewPresent:!!preview, previewGeometry, rootSplit:geometry(rootSplit), activeLeaf:geometry(activeLeaf), leftSplit:geometry(left), rightSplit:geometry(right), textChars:preview?.innerText.length || 0, textStart:preview?.innerText.slice(0,300) || '',
      headingCount:count('.markdown-preview-view h1, .markdown-preview-view h2, .markdown-preview-view h3, .markdown-preview-view h4, .markdown-preview-view h5, .markdown-preview-view h6'),
      internalLinks:count('.markdown-preview-view a.internal-link'), unresolvedLinks:count('.markdown-preview-view a.internal-link.is-unresolved'),
      listItems:count('.markdown-preview-view li'), tables:count('.markdown-preview-view table'), callouts:count('.markdown-preview-view .callout'),
      math:count('.markdown-preview-view .math, .markdown-preview-view mjx-container'), mermaid:count('.markdown-preview-view .mermaid'), images:count('.markdown-preview-view img'),
      metadata:count('.markdown-preview-view .metadata-container'), layoutReady:globalThis.app?.workspace?.layoutReady === true && previewGeometry.visible};
  });
}
async function openRecord(page, target, timeoutMs, sourceRoot) {
  const text = fs.readFileSync(path.join(sourceRoot, ...target.split('/')), 'utf8');
  const heading = text.match(/^#{1,6}\s+(.+)$/m)?.[1]?.trim();
  const block = text.match(/^\^([A-Za-z0-9-]+)$/m)?.[0];
  const markers = [...new Set([heading, block].filter(Boolean))];
  requireCondition(markers.length > 0, `target has no independently identifiable heading/block: ${target}`);
  await page.evaluate(async file => {
    const abstractFile = app.vault.getAbstractFileByPath(file);
    if (!abstractFile) throw new Error(`Vault target absent: ${file}`);
    const leaf = app.workspace.getLeaf(false);
    await leaf.openFile(abstractFile, {active:true});
    await leaf.setViewState({type:'markdown', state:{file, mode:'preview'}});
  }, target);
  return poll(async () => {
    const state = await page.evaluate(() => ({path:app.workspace.activeLeaf?.view?.file?.path || null, mode:app.workspace.activeLeaf?.view?.getMode?.() || null, loading:!!document.querySelector('.workspace-leaf.mod-active .markdown-preview-view.is-loading')}));
    if (state.path !== target || state.mode !== 'preview' || state.loading) return null;
    const rendered = await page.evaluate(() => document.querySelector('.workspace-leaf.mod-active .markdown-preview-view')?.innerText || '');
    requireCondition(markers.some(marker => rendered.includes(marker)), `rendered target lacks its own heading/block: ${target}`);
    return {...state, target, markers, renderedTargetText:true};
  }, timeoutMs);
}
export async function runVersion(spec, context) {
  const failureRoot = path.join(context.evidenceRoot, spec.expectedVersion);
  try { return await runVersionAttempt(spec, context); }
  catch (error) {
    let result;
    try { result = JSON.parse(fs.readFileSync(path.join(failureRoot, 'run', 'result.json'), 'utf8')); }
    catch { result = {schema:'noetome.obsidian-reading.v1', version:spec.expectedVersion, failures:[]}; }
    result.pass = false;
    result.fatal = errorRecord(error, 'run-version');
    result.failures = Array.isArray(result.failures) ? result.failures : [];
    if (!result.failures.some(item => item?.message === result.fatal.message)) result.failures.push(result.fatal);
    const persisted = persistFailure(failureRoot, error, 'run-version');
    try { writeEvidence(persisted.directory, 'result.json', result, {replace:true}); }
    catch (writeError) { persisted.failure.evidenceWriteErrors.push(errorRecord(writeError, 'preserve-run-result')); }
    return {...result, pass:false, evidenceWriteErrors:persisted.failure.evidenceWriteErrors};
  }
}
async function runVersionAttempt(spec, context) {
  const {source, sourceInventory, evidenceRoot, playwrightPath, timeoutMs} = context;
  const versionRoot = newDirectory(path.join(evidenceRoot, spec.expectedVersion), 'version evidence directory');
  const profile = newDirectory(path.join(versionRoot, 'profile'), 'isolated profile');
  const vault = path.join(versionRoot, 'vault');
  const run = newDirectory(path.join(versionRoot, 'run'), 'version output directory');
  const screens = newDirectory(path.join(run, 'screens'), 'screenshot directory');
  const logs = newDirectory(path.join(run, 'logs'), 'logs directory');
  const copyCheck = copyVault(source, vault);
  requireCondition(copyCheck.pass, 'initial Vault copy differs from source');
  const copiedInventory = walkFiles(vault);
  const vaultId = crypto.randomBytes(8).toString('hex');
  fs.writeFileSync(path.join(profile, 'obsidian.json'), json({vaults:{[vaultId]:{path:vault, ts:Date.now(), open:true}}, updateDisabled:true}), {flag:'wx'});
  const port = await reserveLoopbackPort();
  const stdoutFd = fs.openSync(path.join(logs, 'obsidian.stdout.log'), 'wx');
  const stderrFd = fs.openSync(path.join(logs, 'obsidian.stderr.log'), 'wx');
  const args = [`--user-data-dir=${profile}`, `--remote-debugging-port=${port}`, '--remote-debugging-address=127.0.0.1', '--no-proxy-server', '--proxy-bypass-list=<-loopback>', '--disable-background-networking', '--disable-component-update', '--disable-domain-reliability', '--disable-sync', '--no-first-run', '--no-default-browser-check', vault];
  let child, browser, page, runtimeFailure = null, processIdentity = null;
  let childSpawnError = null;
  const consoleEvents = [], pageErrors = [], requestFailures = [], externalRequests = [], blockedRequests = [], attempts = [], screenshots = [], formats = [];
  let routedTargetCount = 0, routedPageCount = 0;
  const rootStartedAt = now();
  const result = {schema:'noetome.obsidian-reading.v1', version:spec.expectedVersion, pass:false, executable:spec, startedAt:now(), sourceManifestSha256:context.manifestSha256, expectedMarkdownCount:context.mdCount, cdp:{host:'127.0.0.1', port}, screenshots, attempts, consoleEvents, pageErrors, requestFailures, externalRequests};
  try {
    child = spawn(spec.exe, args, {cwd:versionRoot, stdio:['ignore', stdoutFd, stderrFd], windowsHide:true});
    requireCondition(Number.isInteger(child.pid) && child.pid > 0, 'spawn returned no PID');
    child.once('error', error => { childSpawnError ||= error; });
    processIdentity = await ownedProcessIdentity(child, spec.exe);
    writeEvidence(run, 'logs/launch.json', {exe:spec.exe, args, pid:child.pid, port, profile, vault, startedAt:now()});
    const pw = await import(pathToFileURL(playwrightPath).href);
    const chromium = (pw.default || pw).chromium;
    browser = await poll(async () => { try { return await chromium.connectOverCDP(`http://127.0.0.1:${port}`); } catch { return null; } }, timeoutMs);
    const guardContext = async targetContext => {
      await targetContext.route('**/*', async route => {
        const request = route.request(), url = request.url();
        if (assertNetworkUrlAllowed(url)) await route.continue();
        else { blockedRequests.push({url, method:request.method(), resourceType:request.resourceType(), reason:'renderer_non_loopback_url_aborted'}); await route.abort('blockedbyclient'); }
      });
      routedTargetCount++;
    };
    const guardPage = async targetPage => {
      await targetPage.route('**/*', route => assertNetworkUrlAllowed(route.request().url()) ? route.continue() : route.abort('blockedbyclient'));
      routedPageCount++;
    };
    for (const targetContext of browser.contexts()) {
      await guardContext(targetContext);
      for (const targetPage of targetContext.pages()) await guardPage(targetPage);
      targetContext.on('page', guardPage);
    }
    browser.on('context', guardContext);
    const pages = browser.contexts().flatMap(item => item.pages());
    page = await poll(() => browser.contexts().flatMap(item => item.pages()).find(item => item.url().startsWith('app://obsidian.md')), timeoutMs);
    page.on('console', message => consoleEvents.push({time:now(), type:message.type(), text:message.text(), location:message.location()}));
    page.on('pageerror', error => pageErrors.push({time:now(), message:String(error), stack:error.stack || null}));
    page.on('request', request => { if (!assertNetworkUrlAllowed(request.url())) externalRequests.push({time:now(), url:request.url(), method:request.method()}); });
    page.on('requestfailed', request => requestFailures.push({time:now(), url:request.url(), failure:request.failure()}));
    await page.setViewportSize({width:1600, height:1000});
    await poll(() => page.evaluate(() => !!(globalThis.app?.vault && app?.metadataCache && app?.workspace?.activeLeaf)), timeoutMs);
    const userAgent = await page.evaluate(() => navigator.userAgent);
    result.userAgent = userAgent;
    result.runtimeVersionMatch = verifyRuntimeVersion(spec.expectedVersion, userAgent);
    result.availablePages = [...new Set([...pages, ...browser.contexts().flatMap(item => item.pages())].map(item => item.url()))];
    const cache = await page.evaluate(async ({paths, timeoutMs, source}) => {
      const collect = (0, eval)(`(${source})`);
      const collected = await collect(globalThis.app, paths, {timeoutMs});
      for (const record of Object.values(collected.records)) {
        const sourcePath = record.file.path;
        record.resolvedLinks = app.metadataCache.resolvedLinks?.[sourcePath] || {};
        record.unresolvedLinks = app.metadataCache.unresolvedLinks?.[sourcePath] || {};
      }
      return collected;
    }, {paths:context.markdownPaths, timeoutMs, source:collectMetadataCache.toString()});
    requireCondition(cache.recordErrors.length === 0, `real metadata cache collection failed: ${cache.recordErrors.join('; ')}`);
    writeEvidence(run, 'metadata-cache.json', cache.records);
    const coverage = buildLinkCoverage(cache.records, context.sourceGraph, context.markdownPaths);
    result.links = coverage;
    result.layoutReady = await page.evaluate(() => !!globalThis.app?.workspace?.layoutReady);
    if (context.indexPath) {
      await openRecord(page, context.indexPath, timeoutMs, source);
      const dom = await domStats(page);
      result.layoutReady = result.layoutReady && dom.layoutReady;
      const required = sourceFormatRequirements(fs.readFileSync(path.join(source, ...context.indexPath.split('/')), 'utf8'));
      const missing = formatFailures(required, dom);
      formats.push({path:context.indexPath, required, dom, missing});
      for (const [name, scroll] of [['index-top', 0], ['index-scrolled', 1200]]) {
        await page.evaluate(value => { const view = document.querySelector('.workspace-leaf.mod-active .markdown-preview-view'); if (view) view.scrollTop = value; }, scroll);
        await sleep(400);
        const filename = `${name}.png`;
        await page.screenshot({path:path.join(screens, filename)});
        screenshots.push(await screenshotEvidence(page, screens, filename, {record:context.indexPath}));
      }
    }
    {
      for (let index = 0; index < coverage.records.length; index++) {
        const record = coverage.records[index];
        const target = record.expectedTarget;
        const attempt = {index, source:record.source, link:record.link, target, expectedTarget:record.expectedTarget, resolverPath:record.resolverPath, opened:false, rendered:false, targetMismatch:true, unresolved:false};
        try {
          requireCondition(target, 'no target');
          await openRecord(page, target, timeoutMs, source);
          const dom = await domStats(page);
          const actual = await page.evaluate(() => app.workspace.activeLeaf?.view?.file?.path || null);
          attempt.opened = true; attempt.targetMismatch = actual !== record.expectedTarget || record.resolverPath !== record.expectedTarget; attempt.rendered = dom.previewPresent && dom.textChars > 0; attempt.unresolved = dom.unresolvedLinks > 0; attempt.dom = dom;
          const filename = `link-${String(index + 1).padStart(4, '0')}-${sha256(`${record.source}\0${record.link}`).slice(0,16)}.png`;
          await page.screenshot({path:path.join(screens, filename)});
          screenshots.push(await screenshotEvidence(page, screens, filename, {record:target, attemptIndex:index}));
          const required = sourceFormatRequirements(fs.readFileSync(path.join(source, ...target.split('/')), 'utf8'));
          const missing = formatFailures(required, dom);
          if (missing.length) formats.push({path:target, linkIndex:index, required, missing});
        } catch (error) { attempt.error = String(error); }
        attempts.push(attempt);
        fs.writeFileSync(path.join(run, 'result.partial.json'), json({...result, linkEvaluation:evaluateLinkCoverage(coverage, attempts, screenshots.filter(item => Number.isInteger(item.attemptIndex)).map(item => item.attemptIndex))}));
      }
    }
    result.linkEvaluation = evaluateLinkCoverage(coverage, attempts, screenshots.filter(item => Number.isInteger(item.attemptIndex)).map(item => item.attemptIndex));
    result.network = {rendererAbortEnforced:true, processLevelOffline:false, limitation:'Chromium arguments and route.abort cover renderer requests only; no Windows process-level network sandbox is claimed.', blockedRequests, routedTargetCount, routedPageCount, newTargetCoverage:'context and page routing installed before readiness'};
    result.formats = formats;
    result.fatalConsole = consoleEvents.filter(item => item.type === 'error');
    result.failures = [];
    if (!result.runtimeVersionMatch) result.failures.push('runtime_version_mismatch');
    if (!result.layoutReady) result.failures.push('layout_not_ready');
    if (!result.linkEvaluation.pass) result.failures.push('link_or_metadata_coverage_failed');
    if (!result.linkEvaluation.linkCoverageExecuted || result.linkEvaluation.attemptCount !== context.sourceGraph.length) result.failures.push('required_frozen_link_coverage_not_executed');
    if (coverage.missingRecords.length || coverage.recordErrors.length) result.failures.push('metadata_cache_markdown_count_mismatch');
    if (coverage.anchorMissing.length) result.failures.push('anchor_or_unresolved_link');
    if (formats.some(item => item.missing.length)) result.failures.push('rendered_format_missing');
    if (result.fatalConsole.length || pageErrors.length || requestFailures.length || externalRequests.length) result.failures.push('console_page_request_or_external_network_failure');
  } catch (error) { runtimeFailure = {time:now(), message:String(error), stack:error.stack || null}; result.failures = [...(result.failures || []), errorRecord(error, 'runtime')]; }
  finally {
    if (childSpawnError) appendFailure(result, childSpawnError, 'spawn');
    try { if (child) result.cleanup = await stopSpawnedProcess(child, browser, rootStartedAt, port, processIdentity); }
    catch (error) { result.cleanup = {pid:child?.pid || null, remainingProcesses:[{pid:child?.pid || null, unverified:true}], portClosed:false, pass:false, errors:[errorRecord(error, 'cleanup')]}; }
    if (!result.cleanup?.pass || !result.cleanup?.exitObserved || result.cleanup?.remainingProcesses?.length || !result.cleanup?.portClosed) appendFailure(result, new RunnerError('spawned process tree or port not stopped'), 'cleanup');
    for (const [fd, operation] of [[stdoutFd, 'close-stdout'], [stderrFd, 'close-stderr']]) { try { fs.closeSync(fd); } catch (error) { appendFailure(result, error, operation); } }
    try {
      result.workingVaultAfter = walkFiles(vault, {runtimeUnreadable:true});
      result.vaultComparison = compareVaultInventories(copiedInventory, result.workingVaultAfter, {runtimeUnreadable:true});
      if (!result.vaultComparison.pass) result.failures = [...(result.failures || []), 'vault_changed'];
    } catch (error) { appendFailure(result, error, 'vault-verification'); }
    if (!result.cleanup?.pass) result.runtimeCleanupFailure = result.cleanup;
    result.runtimeFailure = runtimeFailure;
    result.endedAt = now();
    result.pass = false;
    const artifacts = {'logs/console-events.json':consoleEvents, 'logs/page-errors.json':pageErrors, 'logs/request-failures.json':requestFailures, 'logs/external-requests.json':externalRequests};
    for (const [relative, value] of Object.entries(artifacts)) { try { writeEvidence(run, relative, value); } catch (error) { appendFailure(result, error, `write-${relative}`); } }
    result.screenshotEvidence = screenshots;
    if (result.screenshotEvidence.some(item => item.bytes === 0)) result.failures.push('empty_screenshot');
    result.pass = result.failures.length === 0;
    try { writeEvidence(run, 'result.json', result); }
    catch (error) {
      appendFailure(result, error, 'write-result.json');
      result.pass = false;
      try { writeEvidence(run, 'result.json', result, {replace:true}); }
      catch (replacementError) { appendFailure(result, replacementError, 'rewrite-result.json'); }
    }
    if (runtimeFailure || !result.pass) {
      const persisted = persistFailure(versionRoot, runtimeFailure || new RunnerError('version acceptance failed'), 'version-finalization', result);
      if (persisted.failure.evidenceWriteErrors.length) {
        result.evidenceWriteErrors = persisted.failure.evidenceWriteErrors;
        persisted.result.evidenceWriteErrors = result.evidenceWriteErrors;
        try { writeEvidence(run, 'result.json', persisted.result, {replace:true}); } catch { /* Original write error is already retained. */ }
      } else Object.assign(result, persisted.result);
    }
  }
  return result;
}
export function finalizeAcceptance(config, {sourceInventory, manifestSha256, markdownPaths, modulePin, versions}, {readFile = fs.readFileSync} = {}) {
  const sourceAfter = walkFiles(config.sourceVault, {readFile});
  const sourceComparison = compareVaultInventories(sourceInventory, sourceAfter);
  const evidenceFiles = collectEvidenceFiles(config.evidenceRoot, config.versions, {readFile});
  const summary = {schema:'noetome.obsidian-reading-fingerprint.v1', generatedAt:now(), source:{path:config.sourceVault, manifestSha256, mdCount:markdownPaths.length, fileCount:sourceInventory.length, files:sourceInventory, unchanged:sourceComparison.pass}, playwright:modulePin, versions:versions.map(item => ({version:item.version || null, pass:item.pass, failures:item.failures || [], runtimeFailure:item.runtimeFailure || item.fatal || null, links:item.links ? {status:item.links.status, recordCount:item.links.recordCount, recordLinkCount:item.links.recordLinkCount, uniqueTargetCount:item.links.uniqueTargetCount, unresolved:item.links.unresolved.length, anchorMissing:item.links.anchorMissing.length, linkCoverageExecuted:item.linkEvaluation?.linkCoverageExecuted || false, openFailureCount:item.linkEvaluation?.openFailureCount || 0} : null, screenshots:item.screenshots?.length || 0, runtimeVersionMatch:item.runtimeVersionMatch ?? false, layoutReady:item.layoutReady ?? false, vaultUnchanged:item.vaultComparison?.pass ?? false, cleanup:item.cleanup || null, cleanupFailed:item.cleanup?.pass !== true, consoleErrors:item.fatalConsole?.length || 0, pageErrors:item.pageErrors?.length || 0, requestFailures:item.requestFailures?.length || 0})), evidenceFiles};
  summary.pass = versions.length === config.versions.length && sourceComparison.pass && versions.every(item => item.pass === true && item.cleanup?.pass === true && item.runtimeVersionMatch === true && item.layoutReady === true && item.vaultComparison?.pass === true && item.linkEvaluation?.pass === true && !(item.fatalConsole?.length || item.pageErrors?.length || item.requestFailures?.length));
  const fingerprint = {algorithm:'sha256', sha256:sha256(JSON.stringify(summary)), summary};
  writeEvidence(config.evidenceRoot, 'final-fingerprint.json', fingerprint);
  return fingerprint;
}
export async function runAcceptance(config) {
  config.failureEvidenceCreated = false;
  requireCondition(process.platform === 'win32', 'real Obsidian execution requires Windows');
  requireCondition(config.versions.length === 2 && new Set(config.versions.map(item => item.expectedVersion)).size === 2, 'exactly two distinct explicit Obsidian versions required');
  const protectedPaths = [...defaultProtectedPaths(), ...(config.protectedVaults || []).map(value => path.resolve(value))];
  assertCanonicalPath(config.evidenceRoot, {outside:protectedPaths});
  assertFreshPath(config.evidenceRoot, 'EvidenceRoot');
  const {manifest, inventory:sourceInventory, manifestSha256, sourceGraph} = readVaultManifest(config.sourceVault, protectedPaths, {path:'D:\\Noetome\\.artifacts\\b19-t03\\ui\\exports\\b19-t03-53352a9-vault-20261210-2217', manifestSha256:'c4ee2763fcc001bfd3bea868febb4c3550f2a8cfd61458fe159890bc4fe97975', runId:'aeedb009-610b-41fc-b73c-7fbf6e133965', files:54, markdown:43, internalLinks:41});
  for (const version of config.versions) verifyExecutablePin(version, protectedPaths);
  const modulePin = verifyPlaywrightPin(config.playwrightPath, JSON.parse(fs.readFileSync(config.playwrightLock, 'utf8')));
  assertOutsideProtected(config.sourceVault, [config.evidenceRoot], 'source Vault');
  newDirectory(config.evidenceRoot, 'EvidenceRoot');
  config.failureEvidenceCreated = true;
  const versions = [];
  requireCondition(manifest.files.some(item => item.path === '学习笔记.md'), 'expected reading index 学习笔记.md absent from manifest');
  activeContext = {evidenceRoot:config.evidenceRoot, protectedPaths};
  writeEvidence(config.evidenceRoot, 'source-link-graph.json', sourceGraph);
  const markdownPaths = manifest.files.filter(item => item.path.endsWith('.md')).map(item => item.path);
  const context = {source:config.sourceVault, sourceInventory, manifestSha256, playwrightPath:config.playwrightPath, sourceGraph, mdCount:markdownPaths.length, markdownPaths, indexPath:'学习笔记.md', evidenceRoot:config.evidenceRoot, timeoutMs:config.timeoutMs || 60000};
  try {
    for (const spec of config.versions) {
      requireCondition(fileSha256(spec.exe) === spec.expectedSha256.toLowerCase(), `executable changed after preflight: ${spec.expectedVersion}`);
      versions.push(await runVersion(spec, context));
      const current = walkFiles(config.sourceVault);
      requireCondition(compareVaultInventories(sourceInventory, current).pass, `source Vault changed during ${spec.expectedVersion}`);
    }
  } catch (error) {
    const persisted = persistFailure(config.evidenceRoot, error, 'acceptance');
    versions.push({...persisted.result, fatal:persisted.failure.error, evidenceWriteErrors:persisted.failure.evidenceWriteErrors});
  }
  return finalizeAcceptance(config, {sourceInventory, manifestSha256, markdownPaths, modulePin, versions});
}
function usage() {
  return String.raw`Usage (Windows only):
node scripts/acceptance/b19_t03_obsidian_reading.mjs --source-vault D:\path\export --evidence-root D:\new\evidence --playwright-path D:\path\playwright\index.mjs --playwright-lock D:\path\playwright-lock.json --version 1.6.7 --exe D:\official-1.6.7\Obsidian.exe --exe-sha256 HEX --version 1.15.1 --exe D:\official-1.15.1\Obsidian.exe --exe-sha256 HEX [--protected-vault D:\production\vault] [--timeout-ms 60000]
All output paths must be new. No existing Vault, user-data-dir, or CDP endpoint is accepted.`;
}
export function parseArgs(argv) {
  const config = {versions:[], protectedVaults:[], timeoutMs:60000};
  for (let index = 0; index < argv.length; index++) {
    const flag = argv[index], value = argv[index + 1];
    if (flag === '--help') return {help:true};
    requireCondition(value !== undefined, `missing value for ${flag}`);
    if (flag === '--version') { requireCondition(VERSION.test(value), 'invalid version'); config.versions.push({expectedVersion:value}); }
    else if (flag === '--exe') { requireCondition(config.versions.length, '--version must precede --exe'); config.versions.at(-1).exe = value; }
    else if (flag === '--exe-sha256') { requireCondition(config.versions.length, '--version must precede --exe-sha256'); config.versions.at(-1).expectedSha256 = value; }
    else if (flag === '--source-vault') config.sourceVault = value;
    else if (flag === '--evidence-root') config.evidenceRoot = value;
    else if (flag === '--playwright-path') config.playwrightPath = value;
    else if (flag === '--playwright-lock') config.playwrightLock = value;
    else if (flag === '--protected-vault') config.protectedVaults.push(value);
    else if (flag === '--timeout-ms') { config.timeoutMs = Number(value); requireCondition(Number.isSafeInteger(config.timeoutMs) && config.timeoutMs >= 1000 && config.timeoutMs <= 300000, 'timeout out of range'); }
    else throw new RunnerError(`unknown argument: ${flag}`);
    index++;
  }
  for (const key of ['sourceVault', 'evidenceRoot', 'playwrightPath', 'playwrightLock']) requireCondition(config[key], `missing --${key.replace(/[A-Z]/g, letter => '-' + letter.toLowerCase())}`);
  requireCondition(config.versions.length === 2 && config.versions.every(item => item.exe && item.expectedSha256), 'two complete version/exe/pin groups required');
  return config;
}
export function persistTopLevelFailure(root, error, {created = false} = {}) {
  requireCondition(path.isAbsolute(root), 'EvidenceRoot must be absolute for failure evidence');
  if (created) requireCondition(fs.lstatSync(root).isDirectory() && !fs.lstatSync(root).isSymbolicLink(), 'created EvidenceRoot must be a real directory');
  else {
    requireCondition(!fs.existsSync(root), `EvidenceRoot already exists; refusing to overwrite: ${root}`);
    fs.mkdirSync(root);
  }
  const persisted = persistFailure(root, error, 'main');
  requireCondition(persisted.failure.evidenceWriteErrors.length === 0, `cannot write failure evidence: ${persisted.failure.evidenceWriteErrors.map(item => item.message).join('; ')}`);
  return persisted;
}
async function main() {
  const config = parseArgs(process.argv.slice(2));
  if (config.help) { console.log(usage()); return; }
  try {
    const fingerprint = await runAcceptance(config);
    console.log(JSON.stringify({pass:fingerprint.summary.pass, sha256:fingerprint.sha256, evidenceRoot:config.evidenceRoot, versions:fingerprint.summary.versions}, null, 2));
    if (!fingerprint.summary.pass) process.exitCode = 1;
  } catch (error) {
    let persisted;
    try { persisted = persistTopLevelFailure(config.evidenceRoot, error, {created:config.failureEvidenceCreated === true}); }
    catch (failureError) { console.error(failureError.stack || String(failureError)); }
    if (persisted) console.error(JSON.stringify(persisted.failure, null, 2));
    else console.error(error.stack || String(error));
    process.exitCode = 2;
  }
}
if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  main().catch(error => { console.error(error.stack || String(error)); process.exitCode = 2; });
}
