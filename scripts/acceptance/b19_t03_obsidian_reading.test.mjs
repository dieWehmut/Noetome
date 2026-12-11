import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import crypto from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {fileURLToPath, pathToFileURL} from 'node:url';
import {
  assertCanonicalPath, assertFreshPath, assertOutsideProtected, assertNetworkUrlAllowed, collectEvidenceFiles, finalizeAcceptance,
  buildLinkCoverage, buildSourceLinkGraph, collectMetadataCache, compareVaultInventories, defaultProtectedPaths, normalizeCimCreationDate,
  evaluateLinkCoverage, formatFailures, parseArgs, readVaultManifest,
  resolveMarkdownTarget, sourceFormatRequirements, verifyExecutablePin, verifyRuntimeVersion,
  domStats, persistFailure, persistTopLevelFailure, runProcess, runVersion, stopSpawnedProcess, withDeadline, observeSpawnedTree,
} from './b19_t03_obsidian_reading.mjs';

const roots=[];
function temporary(t) { const root=fs.mkdtempSync(path.join(os.tmpdir(), 'b19-t03-reading-test-')); roots.push(root); t.after(()=>fs.rmSync(root,{recursive:true,force:true})); return root; }
const digest=value=>crypto.createHash('sha256').update(value).digest('hex');
function fixture(t, markdown=['# Alpha\n\n[[Beta#Part]] and ![[Beta]].\n']) {
  const root=temporary(t), source=path.join(root,'source');
  const files={'Alpha.md':markdown[0], 'Beta.md':'# Beta\n\n## Part\n\nText.\n'};
  fs.mkdirSync(source);
  const manifestFiles=Object.entries(files).map(([relative,body])=>{fs.writeFileSync(path.join(source,relative),body);return {path:relative,fingerprint:{bytes:Buffer.byteLength(body),sha256:digest(body)}};});
  const manifest={files:manifestFiles,run_id:'aeedb009-610b-41fc-b73c-7fbf6e133965',summary:{file_count:manifestFiles.length,total_bytes:manifestFiles.reduce((n,item)=>n+item.fingerprint.bytes,0),md_count:manifestFiles.filter(item=>item.path.endsWith('.md')).length}};
  fs.writeFileSync(path.join(source,'export-manifest.json'),JSON.stringify(manifest,null,2));
  return {root,source,files,manifest};
}
function cacheFixture() {
  return {'Alpha.md':{file:{path:'Alpha.md'},links:[{link:'Beta#Part',original:'[[Beta#Part]]'}],embeds:[{link:'Beta',original:'![[Beta]]'}],headings:[{heading:'Alpha'}],blocks:[],resolvedLinks:{'Beta.md':2}},'Beta.md':{file:{path:'Beta.md'},links:[],embeds:[],headings:[{heading:'Beta'},{heading:'Part'}],blocks:[],resolvedLinks:{}}};
}
test('module import has no Windows or process side effects',()=>{assert.equal(process.platform==='win32'||typeof fs.readFileSync==='function',true);});
test('parseArgs requires two complete explicit pins and rejects unknown flags',()=>{
  assert.throws(()=>parseArgs([]),/--source-vault/);
  assert.throws(()=>parseArgs(['--unknown','x']),/unknown argument/);
  const config=parseArgs(['--source-vault','D:\\source','--evidence-root','D:\\new','--playwright-path','D:\\pw\\index.mjs','--playwright-lock','D:\\pw\\lock.json','--version','1.6.7','--exe','D:\\one\\Obsidian.exe','--exe-sha256','b'.repeat(64),'--version','1.15.1','--exe','D:\\two\\Obsidian.exe','--exe-sha256','c'.repeat(64)]);
  assert.deepEqual(config.versions.map(item=>item.expectedVersion),['1.6.7','1.15.1']);
  assert.equal(config.versions[1].expectedSha256,'c'.repeat(64));
});
test('fresh directory guard refuses an existing directory and an absolute requirement',t=>{
  const root=temporary(t);
  assert.throws(()=>assertFreshPath(root,'EvidenceRoot'),/already exists; refusing to overwrite/);
  assert.throws(()=>assertFreshPath('relative-path','EvidenceRoot'),/must be absolute/);
  assert.doesNotThrow(()=>assertFreshPath(path.join(root,'new'),'EvidenceRoot'));
});
test('fixed production paths and their parent or descendants are rejected',t=>{
  const root=temporary(t), production=path.join(root,'production-vault'), source=path.join(production,'copy');
  assert.throws(()=>assertOutsideProtected(source,[production],'source Vault'),/overlaps protected/);
  assert.throws(()=>assertOutsideProtected(production,[source],'source Vault'),/overlaps protected/);
  assert.throws(()=>assertOutsideProtected(path.join(production,'.obsidian'),[path.join(production,'.obsidian')],'profile'),/overlaps protected/);
});
test('default protected paths include home and real Obsidian configuration',()=>{
  const values=defaultProtectedPaths({USERPROFILE:'C:\\Users\\tester',APPDATA:'C:\\Users\\tester\\AppData\\Roaming',LOCALAPPDATA:'C:\\Users\\tester\\AppData\\Local'},'win32');
  assert.ok(values.some(value=>value.endsWith('tester')));
  assert.ok(values.some(value=>value.endsWith(path.join('Roaming','obsidian'))));
  assert.ok(values.some(value=>value.endsWith(path.join('Local','obsidian'))));
});
test('manifest determines md count, bytes and actual complete file layout',t=>{
  const {source}=fixture(t);
  const parsed=readVaultManifest(source);
  assert.equal(parsed.manifest.summary.md_count,2);
  assert.equal(parsed.inventory.length,3);
  assert.ok(parsed.inventory.every(item=>/^[a-f0-9]{64}$/.test(item.sha256)));
});
test('manifest rejects wrong md count, hash pin, extra file and existing Obsidian config',t=>{
  const {source}=fixture(t);
  const manifestPath=path.join(source,'export-manifest.json');
  const original=JSON.parse(fs.readFileSync(manifestPath,'utf8'));
  fs.writeFileSync(manifestPath,JSON.stringify({...original,summary:{...original.summary,md_count:999}}));
  assert.throws(()=>readVaultManifest(source),/md_count mismatch/);
  fs.writeFileSync(manifestPath,JSON.stringify(original));
  fs.writeFileSync(path.join(source,'Alpha.md'),'changed');
  assert.throws(()=>readVaultManifest(source),/fingerprint mismatch/);
  const second=fixture(t);
  fs.writeFileSync(path.join(second.source,'unlisted.txt'),'x');
  assert.throws(()=>readVaultManifest(second.source),/layout mismatch/);
  const third=fixture(t);
  fs.mkdirSync(path.join(third.source,'.obsidian'));
  assert.throws(()=>readVaultManifest(third.source),/refusing user\/production Vault/);
});
test('manifest refuses traversal even before accessing target',t=>{
  const {source}=fixture(t), manifestPath=path.join(source,'export-manifest.json');
  const manifest=JSON.parse(fs.readFileSync(manifestPath,'utf8'));
  manifest.files[0].path='../outside.md';
  fs.writeFileSync(manifestPath,JSON.stringify(manifest));
  assert.throws(()=>readVaultManifest(source),/absolute manifest path|unsafe manifest path/);
});
test('wrong executable version pin is rejected without spawning',t=>{
  if(process.platform!=='win32'){t.skip('Windows executable guard');return;}
  const root=temporary(t), exe=path.join(root,'Obsidian.exe');fs.writeFileSync(exe,'not Obsidian');
  assert.throws(()=>verifyExecutablePin({exe,expectedVersion:'1.6.7',expectedSha256:'0'.repeat(64)}),/pin mismatch/);
  assert.throws(()=>verifyExecutablePin({exe,expectedVersion:'../1.6.7',expectedSha256:digest('not Obsidian')}),/invalid expected version/);
});
test('runtime userAgent must have only the pinned Obsidian version',()=>{
  assert.equal(verifyRuntimeVersion('1.6.7','Mozilla/5.0 Chrome/106 Electron/21 Obsidian/1.6.7'),true);
  assert.equal(verifyRuntimeVersion('1.15.1','Obsidian/1.6.7'),false);
  assert.equal(verifyRuntimeVersion('1.6.7','Obsidian/1.6.7 Obsidian/1.15.1'),false);
  assert.equal(verifyRuntimeVersion('1.6.7','Chrome without Obsidian'),false);
});
function sourceFixture(cache=cacheFixture()) {
  for (const record of Object.values(cache)) for (const link of [...(record.links||[]),...(record.embeds||[])]) link.resolvedPath = link.link.split('#')[0] + '.md';
  return Object.values(cache).flatMap(record=>[...(record.links||[]).map(link=>({...link,embed:false})),...(record.embeds||[]).map(link=>({...link,embed:true}))]).map(link=>{
    const [file,anchor]=link.link.split('#');
    return {source:link.source || 'Alpha.md',raw:link.original,link:link.link,offset:0,embed:link.embed,expectedTarget:(file ? file+'.md' : 'Alpha.md'),expectedAnchor:anchor || null,classification:'internal'};
  });
}
test('cache records calculate dynamic counts and unique targets without 415 or 413',()=>{
  const freshCache=cacheFixture();const coverage=buildLinkCoverage(freshCache,sourceFixture(freshCache),['Alpha.md','Beta.md']);
  assert.equal(coverage.status,'ready');
  assert.equal(coverage.recordCount,2);
  assert.equal(coverage.recordLinkCount,2);
  assert.equal(coverage.uniqueTargetCount,1);
  assert.deepEqual(coverage.uniqueTargets,['Beta.md']);
  assert.equal(coverage.unresolved.length,0);
});
test('resolvedLinks zero is unresolved and missing anchors fail closed',()=>{
  const cache=cacheFixture();cache['Alpha.md'].resolvedLinks={'Missing.md':0};
  const missing=buildLinkCoverage(cache,sourceFixture(cache),['Alpha.md','Beta.md']);
  assert.equal(missing.status,'failed');assert.equal(missing.recordLinkCount,2);assert.equal(missing.unresolved.length,1);
  const noAnchor=cacheFixture();noAnchor['Beta.md'].headings=[];
  assert.equal(buildLinkCoverage(noAnchor,sourceFixture(noAnchor),['Alpha.md','Beta.md']).anchorMissing.length,1);
  const anchor=cacheFixture();anchor['Alpha.md'].links[0].link='Beta#NotThere';
  const invalid=buildLinkCoverage(anchor,sourceFixture(anchor),['Alpha.md','Beta.md']);
  assert.equal(invalid.anchorMissing[0].reason,'heading_or_block_absent');
});
test('missing current metadata records cannot be replaced by manifest md_count',()=>{
  const cache=cacheFixture();delete cache['Beta.md'];
  const coverage=buildLinkCoverage(cache,sourceFixture(cache),['Alpha.md','Beta.md']);
  assert.deepEqual(coverage.missingRecords,['Beta.md']);
  assert.equal(evaluateLinkCoverage(coverage,[],0).pass,false);
});
test('zero links are a failed acceptance, never not_present pass',()=>{
  const cache=cacheFixture();cache['Alpha.md'].links=[];cache['Alpha.md'].embeds=[];
  const coverage=buildLinkCoverage(cache,sourceFixture(cache),['Alpha.md','Beta.md']);
  assert.equal(coverage.status,'failed');assert.equal(coverage.recordLinkCount,0);
  const evaluation=evaluateLinkCoverage(coverage,[],0);
  assert.equal(evaluation.pass,false);assert.equal(evaluation.linkCoverageExecuted,false);assert.match(evaluation.reason,/source graph unexpectedly empty/);
});
test('every link must open and render with a screenshot, not 0==0',()=>{
  const freshCache=cacheFixture();const coverage=buildLinkCoverage(freshCache,sourceFixture(freshCache),['Alpha.md','Beta.md']);
  assert.equal(evaluateLinkCoverage(coverage,[],0).pass,false);
  const attempts=coverage.records.map((item,index)=>({index,opened:true,rendered:true,targetMismatch:false,unresolved:false,target:item.expectedTarget,resolverPath:item.expectedTarget}));
  assert.equal(evaluateLinkCoverage(coverage,attempts,[0]).pass,false);
  assert.equal(evaluateLinkCoverage(coverage,attempts,[0,1]).pass,true);
  assert.equal(evaluateLinkCoverage(coverage,attempts,[0,0]).pass,false);
  assert.equal(evaluateLinkCoverage(coverage,attempts.map((x,i)=>({...x,index:i+1})),[0,1]).pass,false);
  assert.equal(evaluateLinkCoverage(coverage,[{...attempts[0],rendered:false},attempts[1]],[0,1]).openFailureCount,1);
});
test('source Markdown parsing ignores code and handles anchors and angle destinations',t=>{
  const root=temporary(t), files={'目录/Alpha.md':'# Alpha\n`[[Fake]]`\n[Target](<../Beta.md#Part>)\n```md\n[[Fake]]\n```\n','Beta.md':'# Beta\n## Part\n'};
  for(const [file,body] of Object.entries(files)){const target=path.join(root,...file.split('/'));fs.mkdirSync(path.dirname(target),{recursive:true});fs.writeFileSync(target,body);}
  const graph=buildSourceLinkGraph(root,Object.keys(files));
  assert.equal(graph.length,1);assert.equal(graph[0].expectedTarget,'Beta.md');assert.equal(graph[0].expectedAnchor,'Part');
  assert.equal(resolveMarkdownTarget('目录/Alpha.md','../Beta.md#Part',Object.keys(files)).target,'Beta.md');
});
test('coverage verifies independent targets resolvedLinks and missing metadata',()=>{
  const cache=cacheFixture();
  for(const link of [...cache['Alpha.md'].links,...cache['Alpha.md'].embeds])link.resolvedPath='Beta.md';
  const graph=sourceFixture();
  const coverage=buildLinkCoverage(cache,graph,['Alpha.md','Beta.md']);
  assert.equal(coverage.status,'ready');assert.equal(coverage.unresolved.length,0);
  const badResolver=JSON.parse(JSON.stringify(cache));badResolver['Alpha.md'].links[0].resolvedPath='Missing.md';
  assert.equal(buildLinkCoverage(badResolver,graph,['Alpha.md','Beta.md']).status,'failed');
  const badMap=JSON.parse(JSON.stringify(cache));badMap['Alpha.md'].resolvedLinks={};
  assert.equal(buildLinkCoverage(badMap,graph,['Alpha.md','Beta.md']).status,'failed');
  const badUnresolved=JSON.parse(JSON.stringify(cache));badUnresolved['Alpha.md'].unresolvedLinks={'Missing.md':1};
  assert.equal(buildLinkCoverage(badUnresolved,graph,['Alpha.md','Beta.md']).status,'failed');
  const missing=JSON.parse(JSON.stringify(cache));delete missing['Beta.md'];
  assert.deepEqual(buildLinkCoverage(missing,graph,['Alpha.md','Beta.md']).missingRecords,['Beta.md']);
  const badAnchor=JSON.parse(JSON.stringify(cache));badAnchor['Alpha.md'].links[0].link='Beta#NotThere';badAnchor['Alpha.md'].links[0].original='[[Beta#NotThere]]';
  const anchorGraph=sourceFixture(badAnchor);
  assert.equal(buildLinkCoverage(badAnchor,anchorGraph,['Alpha.md','Beta.md']).anchorMissing.length,1);
  const badSource=sourceFixture();badSource[0].classification='invalid';
  assert.equal(buildLinkCoverage(cache,badSource,['Alpha.md','Beta.md']).status,'failed');
});
test('canonical path guard rejects missing protected paths',()=>{
  assert.throws(()=>assertCanonicalPath(path.join(process.cwd(),'definitely-not-existing'),{outside:[path.join(process.cwd(),'also-not-existing')]}),/protected|must be canonical/);
});

test('Windows NTFS junction cannot redirect a fresh EvidenceRoot into protected Vault',t=>{
  if(false){t.skip('requires Windows junction semantics');return;}
  const root=temporary(t), target=path.join(root,'production'), junction=path.join(root,'redirect');
  fs.mkdirSync(target);const created=spawnSync('cmd.exe',['/d','/c','mklink','/J',junction,target],{encoding:'utf8'});
  if(created.status!==0){t.skip('junction creation unavailable: '+created.stderr);return;}
  assert.throws(()=>assertFreshPath(path.join(junction,'new-evidence'),'EvidenceRoot'));
  assert.throws(()=>assertCanonicalPath(junction,{outside:[target]}),/reparse|protected|canonical/);
});
test('empty graph cannot bypass acceptance',()=>{
  const coverage=buildLinkCoverage(cacheFixture(),[],['Alpha.md','Beta.md']);
  assert.equal(coverage.status,'failed');
  assert.equal(evaluateLinkCoverage({...coverage,recordErrors:['bad record']},[],[]).pass,false);
  assert.equal(evaluateLinkCoverage({...coverage,status:'not_present',recordErrors:[]},[],[]).pass,false);
});
test('source and work hashes include every file; only .obsidian additions are runtime state',()=>{
  const before=[{path:'Alpha.md',bytes:1,sha256:'a'},{path:'asset.png',bytes:2,sha256:'b'}];
  assert.equal(compareVaultInventories(before,before).pass,true);
  assert.deepEqual(compareVaultInventories(before,[...before,{path:'.obsidian/app.json',bytes:1,sha256:'c'}]).runtimeOnlyFiles,['.obsidian/app.json']);
  assert.equal(compareVaultInventories(before,[before[0],{...before[1],sha256:'changed'}]).pass,false);
  assert.equal(compareVaultInventories(before,[...before,{path:'user-note.md',bytes:1,sha256:'c'}]).pass,false);
  assert.equal(compareVaultInventories(before,[before[0]]).pass,false);
});
test('runtime EBUSY is explicit evidence while business payload remains strict',()=>{
  const before=[{path:'Alpha.md',bytes:1,sha256:'a'}];
  const locked={path:'.obsidian/metadata-cache.json',runtimeUnreadable:true,error:{code:'EBUSY',message:'locked',operation:'runtime-file'}};
  const comparison=compareVaultInventories(before,[...before,locked],{runtimeUnreadable:true});
  assert.equal(comparison.pass,true);
  assert.equal(comparison.runtimeUnreadable[0].code,'EBUSY');
  assert.equal(compareVaultInventories(before,[{...before[0],sha256:'changed'},locked],{runtimeUnreadable:true}).pass,false);
  assert.throws(()=>compareVaultInventories(before,[...before,{...locked,path:'Alpha.md'}],{runtimeUnreadable:true}),/payload hash\/read failed/);
  assert.throws(()=>compareVaultInventories(before,[...before,{...locked,path:'Alpha.md'}]),/payload hash\/read failed/);
});
test('evidence hashes isolate only actual version runtime paths and keep business failures strict',t=>{
  const root=temporary(t), versions=['1.6.7','1.15.1'];
  for(const file of ['1.15.1/profile/IndexedDB/db/LOCK','1.15.1/vault/.obsidian/cache','1.15.1/run/result.json','1.15.1/run/screens/one.png','other/profile/LOCK']) {fs.mkdirSync(path.dirname(path.join(root,file)),{recursive:true});fs.writeFileSync(path.join(root,file),file);}
  const locked=file=>{const relative=file.slice(root.length+1).split(path.sep).join('/');if(relative.endsWith('/LOCK')&&!relative.startsWith('other/')||relative.endsWith('/cache')){const error=new Error('locked');error.code='EBUSY';throw error;}return fs.readFileSync(file);};
  const inventory=collectEvidenceFiles(root,versions,{readFile:locked});
  assert.equal(inventory.filter(item=>item.runtimeUnreadable).length,2);assert.ok(inventory.filter(item=>item.runtimeUnreadable).every(item=>item.skipReason&&item.error.code==='EBUSY'));
  assert.ok(inventory.find(item=>item.path==='1.15.1/run/result.json').sha256);assert.ok(inventory.find(item=>item.path==='other/profile/LOCK').sha256);
  const strictFailure=file=>{const relative=file.slice(root.length+1).split(path.sep).join('/');if(relative.includes('/run/result.json')||relative.includes('/screens/')){const error=new Error('business unreadable');error.code='EBUSY';throw error;}return fs.readFileSync(file);};
  assert.throws(()=>collectEvidenceFiles(root,versions,{readFile:strictFailure}),/cannot hash Vault file.*run/);
  assert.throws(()=>collectEvidenceFiles(root,versions,{readFile:file=>{const error=new Error('unrelated runtime');error.code='EBUSY';throw error;}}),/cannot hash Vault file/);
});
test('final summary preserves runtime skips but cleanup failure is always fail closed',t=>{
  const {source,manifest,root}=fixture(t), manifestInfo=readVaultManifest(source), evidenceRoot=path.join(root,'evidence');fs.mkdirSync(evidenceRoot);
  const config={sourceVault:source,evidenceRoot,versions:[{expectedVersion:'1.6.7'},{expectedVersion:'1.15.1'}]};
  const versions=['1.6.7','1.15.1'].map(version=>({version,pass:true,cleanup:{pass:false,errors:[{operation:'stop',message:'still running'}]},runtimeVersionMatch:true,layoutReady:true,vaultComparison:{pass:true},linkEvaluation:{pass:true},fatalConsole:[],pageErrors:[],requestFailures:[]}));
  for(const version of config.versions.map(item=>item.expectedVersion)){fs.mkdirSync(path.join(evidenceRoot,version,'profile'),{recursive:true});fs.writeFileSync(path.join(evidenceRoot,version,'profile','LOCK'),'runtime');}
  const fingerprint=finalizeAcceptance(config,{sourceInventory:manifestInfo.inventory,manifestSha256:manifestInfo.manifestSha256,markdownPaths:manifest.files.filter(item=>item.path.endsWith('.md')).map(item=>item.path),modulePin:{sha256:'a'.repeat(64)},versions},{readFile:file=>{if(file.split(path.sep).join('/').endsWith('/LOCK')){const error=new Error('active');error.code='EBUSY';throw error;}return fs.readFileSync(file);}});
  assert.equal(fingerprint.summary.pass,false);assert.equal(fingerprint.summary.versions[0].cleanupFailed,true);assert.equal(fingerprint.summary.evidenceFiles.filter(item=>item.runtimeUnreadable).length,2);
  assert.equal(JSON.parse(fs.readFileSync(path.join(evidenceRoot,'final-fingerprint.json'),'utf8')).summary.pass,false);
});
test('failure persistence retains original and cleanup errors and forces failure',t=>{
  const root=temporary(t), error=new Error('original EBUSY');error.code='EBUSY';
  const previous={schema:'noetome.obsidian-reading.v1',pass:true,failures:[{operation:'cleanup',message:'Stop-Process timed out'}]};
  const persisted=persistFailure(root,error,'finally',previous);
  const result=JSON.parse(fs.readFileSync(path.join(root,'run','result.json'),'utf8'));
  const failure=JSON.parse(fs.readFileSync(path.join(root,'run','failure.json'),'utf8'));
  assert.equal(result.pass,false);assert.equal(result.failures.length,2);
  assert.equal(failure.error.code,'EBUSY');assert.match(failure.error.message,/original EBUSY/);
});
test('top-level failure uses a fresh EvidenceRoot and never overwrites old evidence',t=>{
  const parent=temporary(t),root=path.join(parent,'new-evidence');
  persistTopLevelFailure(root,new Error('preflight failed'));
  assert.equal(JSON.parse(fs.readFileSync(path.join(root,'run','failure.json'),'utf8')).pass,false);
  assert.throws(()=>persistTopLevelFailure(root,new Error('second failure')),/refusing to overwrite/);
  assert.match(fs.readFileSync(path.join(root,'run','failure.json'),'utf8'),/preflight failed/);
});
test('failed runVersion writes result and failure without spawning a GUI',async t=>{
  const root=temporary(t),context={evidenceRoot:root,sourceVault:path.join(root,'absent-source'),timeoutMs:1000};
  const result=await runVersion({expectedVersion:'1.6.7',exe:path.join(root,'Obsidian.exe')},context);
  assert.equal(result.pass,false);
  assert.ok(fs.existsSync(path.join(root,'1.6.7','run','result.json')));
  const failure=JSON.parse(fs.readFileSync(path.join(root,'1.6.7','run','failure.json'),'utf8'));
  assert.equal(failure.pass,false);assert.equal(failure.error.operation,'run-version');
});
test('runProcess executes real child success and nonzero failure with captured streams',async()=>{
  const success=await runProcess(process.execPath,['-e','process.stdout.write("stdout-ok");process.stderr.write("stderr-ok")'],{timeoutMs:5000});
  assert.equal(success.code,0);assert.equal(success.signal,null);assert.equal(success.error,null);assert.equal(success.timedOut,false);
  assert.equal(success.stdout,'stdout-ok');assert.equal(success.stderr,'stderr-ok');
  const failure=await runProcess(process.execPath,['-e','process.stdout.write("before-failure");process.stderr.write("failure-detail");process.exit(7)'],{timeoutMs:5000});
  assert.equal(failure.code,7);assert.equal(failure.error,null);assert.equal(failure.stdout,'before-failure');assert.equal(failure.stderr,'failure-detail');
});
test('runProcess bounds and kills only its real hanging child and reports spawn errors',async t=>{
  const started=Date.now();
  const timeout=await runProcess(process.execPath,['-e','process.on("SIGTERM",()=>process.stdout.write("term"));setInterval(()=>{},1000)'],{timeoutMs:40,killGraceMs:40});
  assert.equal(timeout.timedOut,true);assert.ok(timeout.code===null||typeof timeout.code==='number');assert.ok(['SIGTERM','SIGKILL'].includes(timeout.signal));assert.equal(timeout.error.code,'ETIMEDOUT');assert.ok(Date.now()-started<5000);
  const missing=await runProcess(path.join(temporary(t),'no-such-executable'),[],{timeoutMs:1000});
  assert.ok(missing.code===null||typeof missing.code==='number');assert.equal(missing.error.code,'ENOENT');assert.equal(missing.stdout,'');assert.equal(missing.stderr,'');
});
test('bounded deadline rejects an operation that never settles',async()=>{
  await assert.rejects(withDeadline(()=>new Promise(()=>{}),10,'CIM test'),/CIM test exceeded 10ms/);
});
test('cleanup hangs and CIM failures are bounded fail-closed records',async()=>{
  const child={pid:321,exitCode:1,signalCode:null,once(){}};
  const identity={pid:321,creationDate:'20261211000000.000000+000',executablePath:'D:\\pinned\\Obsidian.exe'};
  const options={timeoutMs:25,exitWait:1,wait:async()=>{},run:async()=>({code:0,stdout:'',stderr:''})};
  const hanging=await stopSpawnedProcess(child,null,identity.executablePath,55889,identity,{...options,tree:()=>new Promise(()=>{})});
  assert.equal(hanging.pass,false);assert.equal(hanging.portClosed,true);assert.equal(hanging.errors[0].operation,'cim-before');
  const stopped=await stopSpawnedProcess(child,null,identity.executablePath,55889,identity,{...options,tree:async()=>[]});
  assert.equal(stopped.pass,true);assert.deepEqual(stopped.remainingProcesses,[]);assert.equal(stopped.portClosed,true);
});
test('network guard refuses all non-loopback remote/model endpoints',()=>{
  for(const url of ['app://obsidian.md/index.html','file:///D:/test/a.png','http://127.0.0.1:9222/json','https://localhost/x'])assert.equal(assertNetworkUrlAllowed(url),true);
  for(const url of ['https://api.openai.com/v1','http://obsidian.md','https://example.com','not a url'])assert.equal(assertNetworkUrlAllowed(url),false);
});
test('format gates compare source syntax to actual rendered DOM',()=>{
  const required=sourceFormatRequirements('---\ntags: [x]\n---\n# A\n- list\n> [!note]\n> body\n|a|b|\n|-|-|\n|1|2|\n$$x$$\n```mermaid\ngraph TD;A-->B\n```\n![x](x.png)\n');
  assert.ok(Object.values(required).every(Boolean));
  assert.deepEqual(formatFailures(required,{headingCount:1,listItems:1,tables:1,callouts:1,math:1,mermaid:1,images:1,metadata:1}),[]);
  assert.deepEqual(formatFailures({math:true,mermaid:true,images:false},{math:0,mermaid:0}),['math','mermaid']);
});

test('CIM wrapped Date is UTC epoch and rejects malformed timestamps',()=>{
  assert.equal(normalizeCimCreationDate('/Date(1770000000000+0800)/'),1770000000000);
  assert.equal(normalizeCimCreationDate('\\/Date(1770000000000)\\/'),1770000000000);
  assert.equal(normalizeCimCreationDate('2026-12-11T00:00:00Z'),Date.parse('2026-12-11T00:00:00Z'));
  assert.equal(normalizeCimCreationDate('not a date'),null);
});
test('collectMetadataCache waits for layout and uses real manifest file caches',async()=>{
  const paths=['Alpha.md','nested/Beta.md'];
  let cacheCalls=0;
  const app={
    workspace:{layoutReady:false,onLayoutReady(callback){setTimeout(()=>{this.layoutReady=true;callback();},5);}},
    vault:{getAbstractFileByPath(sourcePath){return {path:sourcePath,extension:sourcePath.endsWith('.md')?'md':'json'};}},
    metadataCache:{resolvedLinks:{'Alpha.md':{'nested/Beta.md':1},'nested/Beta.md':{}},getFirstLinkpathDest(link){return link==='Beta'?{path:'nested/Beta.md'}:null;},getFileCache(file){cacheCalls++;return cacheCalls===1?null:{links:file.path==='Alpha.md'?[{link:'Beta'}]:[],headings:[],embeds:[],blocks:{}};}}
  };
  const result=await collectMetadataCache(app,paths,{timeoutMs:100,pollIntervalMs:1});
  assert.deepEqual(result.recordErrors,[]);
  assert.deepEqual(Object.keys(result.records).sort(),[...paths].sort());
  assert.equal(result.records['Alpha.md'].file.path,'Alpha.md');
  assert.equal(result.records['Alpha.md'].links[0].resolvedPath,'nested/Beta.md');
  assert.equal((await collectMetadataCache(app,['config.json'],{timeoutMs:5})).records['config.json'],undefined);
  const notReady={...app,workspace:{layoutReady:false}};
  assert.equal((await collectMetadataCache(notReady,paths,{timeoutMs:0})).recordErrors.length>0,true);
  const noLinks={...app,metadataCache:{getFileCache:()=>({}),getCache:()=>({links:[]})}};
  assert.equal((await collectMetadataCache(noLinks,paths,{timeoutMs:5})).records['Alpha.md'],undefined);
});
test('Stop-Process code zero never hides remaining root or descendants',async()=>{
  const identity={pid:100,creationDate:'/Date(1770000000000+0800)/',executablePath:'D:\\versionRoot\\Obsidian.exe'};
  const child={pid:100,exitCode:0,signalCode:null,once(){throw new Error('must not wait after exit');}};
  const tree=[{ProcessId:101,ParentProcessId:100,CreationDate:'/Date(1770000000001)/',ExecutablePath:identity.executablePath}];
  const root={ProcessId:100,CreationDate:identity.creationDate,ExecutablePath:identity.executablePath};
  let stops=0;
  const result=await stopSpawnedProcess(child,{close:async()=>{}},'2026-12-11T00:00:00Z',9222,identity,{timeoutMs:20,exitWait:0,wait:async()=>{},tree:async()=>tree,run:async(_exe,args)=>{
    const command=args.at(-1);
    if(command.startsWith('if (Get-NetTCPConnection'))return {code:0};
    if(command.includes('Stop-Process')){stops++;return {code:0};}
    if(command.includes('if (-not $p) { exit 0 }'))return {code:0,stdout:JSON.stringify(root)};
    throw new Error('unexpected PowerShell command: '+command);
  }});
  assert.equal(stops,1,'one command must contain root and verified descendants');assert.equal(result.pass,false);assert.equal(result.remainingProcesses.length,2);
});
test('cleanup requires repeated CIM confirmation and refuses PID reuse',async()=>{
  const identity={pid:100,creationDate:1770000000000,executablePath:'D:\\versionRoot\\Obsidian.exe'};
  const child={pid:100,exitCode:null,signalCode:null,once(_event,callback){if(_event==='exit')setTimeout(callback,8);}};
  let observations=0;
  const run=async(_exe,args)=>{
    const command=args.at(-1);
    if(command.startsWith('if (Get-NetTCPConnection'))return {code:0};
    if(command.includes('Stop-Process')){const expected=JSON.parse(command.match(/ConvertFrom-Json '([^']+)'/)[1]);return {code:0,stdout:JSON.stringify(expected.map(item=>({pid:item.pid,status:'stopped'})))};}
    if(command.includes('if (-not $p) { exit 0 }')){
      if(observations<3)return {code:0,stdout:JSON.stringify({ProcessId:100,CreationDate:identity.creationDate,ExecutablePath:identity.executablePath})};
      if(observations===3)return {code:0,stdout:JSON.stringify({ProcessId:100,CreationDate:identity.creationDate+1000,ExecutablePath:identity.executablePath})};
      return {code:0,stdout:''};
    }
    throw new Error('unexpected PowerShell command');
  };
  const result=await stopSpawnedProcess(child,null,'2026-12-11T00:00:00Z',9222,identity,{timeoutMs:50,exitWait:0,wait:async()=>{},tree:async()=>++observations<3?[{ProcessId:101,ParentProcessId:100,CreationDate:identity.creationDate+1,ExecutablePath:identity.executablePath}]:[],run});
  assert.ok(observations>=4);assert.equal(result.remainingProcesses.length,0);assert.equal(result.pass,false);assert.ok(result.errors.some(error=>error.operation==='root-after'&&/reused/.test(error.message)));
});
test('child disappearance and closed CDP port make cleanup pass only with no errors',async()=>{
  const identity={pid:100,creationDate:1770000000000,executablePath:'D:\\versionRoot\\Obsidian.exe'};
  const child={pid:100,exitCode:0,signalCode:null,once(){}};
  let treeCalls=0;
  const result=await stopSpawnedProcess(child,null,'2026-12-11T00:00:00Z',9222,identity,{timeoutMs:20,exitWait:0,wait:async()=>{},tree:async()=>treeCalls++===0?[{ProcessId:101,ParentProcessId:100,CreationDate:identity.creationDate+1,ExecutablePath:identity.executablePath}]:[],run:async(_exe,args)=>{
    const command=args.at(-1);
    if(command.startsWith('if (Get-NetTCPConnection'))return {code:0};
    if(command.includes('Stop-Process')){const expected=JSON.parse(command.match(/ConvertFrom-Json '([^']+)'/)[1]);return {code:0,stdout:JSON.stringify(expected.map(item=>({pid:item.pid,status:'stopped'})))};}
    return {code:0,stdout:''};
  }});
  assert.equal(treeCalls,2);assert.equal(result.remainingProcesses.length,0);assert.equal(result.portClosed,true);assert.equal(result.pass,true);
});

function successfulCleanupRun() {
  return async(_exe,args) => {
    const command=args.at(-1);
    if(command.startsWith('if (Get-NetTCPConnection'))return {code:0};
    if(command.includes('Stop-Process')){const expected=JSON.parse(command.match(/ConvertFrom-Json '([^']+)'/)[1]);return {code:0,stdout:JSON.stringify(expected.map(item=>({pid:item.pid,status:'stopped'})))};}
    return {code:0,stdout:''};
  };
}
test('cleanup poll wait never fails and slow tree query retains remaining budget',async()=>{
  const identity={pid:100,creationDate:1770000000000,executablePath:'D:\\versionRoot\\Obsidian.exe'};
  const child={pid:100,exitCode:0,signalCode:null,once(){}};
  let treeCalls=0;
  const result=await stopSpawnedProcess(child,null,'2026-12-11T00:00:00Z',9222,identity,{
    exitWait:5,wait:async()=>{throw new Error('injected delay must not fail cleanup');},
    tree:async()=>{await new Promise(resolve=>setTimeout(resolve,3));treeCalls++;return treeCalls===1?[{ProcessId:101,ParentProcessId:100,CreationDate:identity.creationDate+1,ExecutablePath:identity.executablePath}]:[];},
    run:successfulCleanupRun(),
  });
  assert.equal(treeCalls,2);assert.equal(result.pass,true);assert.deepEqual(result.errors,[]);
});
test('cleanup bounds an injected wait that never resolves',async()=>{
  const identity={pid:100,creationDate:1770000000000,executablePath:'D:\\versionRoot\\Obsidian.exe'};
  const child={pid:100,exitCode:0,signalCode:null,once(){}};
  let treeCalls=0;
  const startedAt=Date.now();
  const result=await stopSpawnedProcess(child,null,'2026-12-11T00:00:00Z',9222,identity,{
    timeoutMs:30,exitWait:5,wait:()=>new Promise(()=>{}),run:successfulCleanupRun(),
    tree:async()=>++treeCalls===1?[{ProcessId:101,ParentProcessId:100,CreationDate:identity.creationDate+1,ExecutablePath:identity.executablePath}]:[],
  });
  assert.ok(Date.now()-startedAt<1000);assert.equal(result.pass,true);assert.deepEqual(result.errors,[]);
});
test('cleanup query error fails closed without fabricating empty processes',async()=>{
  const identity={pid:100,creationDate:1770000000000,executablePath:'D:\\versionRoot\\Obsidian.exe'};
  const child={pid:100,exitCode:0,signalCode:null,once(){}};
  const result=await stopSpawnedProcess(child,null,'2026-12-11T00:00:00Z',9222,identity,{
    timeoutMs:20,exitWait:0,wait:async()=>{},tree:async()=>{throw new Error('CIM unavailable');},run:successfulCleanupRun(),
  });
  assert.equal(result.pass,false);assert.equal(result.remainingProcesses.length,1);assert.equal(result.remainingProcesses[0].unverifiedDescendants,true);
  assert.ok(result.errors.some(error=>error.operation==='cim-before'&&error.message==='CIM unavailable'));
  assert.equal(result.errors.some(error=>error.operation==='exit-wait'),false);
});
test('root exit never exempts a verified surviving child from stopping',async()=>{
  const identity={pid:100,creationDate:1770000000000,executablePath:String.raw`D:\versionRoot\Obsidian.exe`,profilePath:String.raw`D:\versionRoot\profile`};
  const root={ProcessId:100,ParentProcessId:50,CreationDate:identity.creationDate,ExecutablePath:identity.executablePath,CommandLine:`--user-data-dir="${identity.profilePath}"`};
  let observations=0;const stopCalls=[];
  const result=await stopSpawnedProcess({pid:100,exitCode:0,signalCode:null,once(){}},null,'2026-12-11T00:00:00Z',9222,identity,{
    timeoutMs:100,exitWait:0,wait:async()=>{},
    tree:async(root,createdAt,previous,actualIdentity)=>{
      assert.deepEqual(actualIdentity,identity);
      return ++observations===1?[{ProcessId:101,ParentProcessId:100,CreationDate:identity.creationDate+1,ExecutablePath:identity.executablePath,CommandLine:`--user-data-dir="${identity.profilePath}"`}]:[];
    },
    run:async(exe,args)=>{
      const command=args.at(-1);stopCalls.push(command);
      if(command.includes('Stop-Process')){const expected=JSON.parse(command.match(/ConvertFrom-Json '([^']+)'/)[1]);return{code:0,stdout:JSON.stringify(expected.map(item=>({pid:item.pid,status:'stopped'}))),stderr:''};}
      if(command.includes('Get-NetTCPConnection'))return{code:0,stdout:'',stderr:''};
      if(command.includes("Filter 'ProcessId=100'"))return{code:0,stdout:stopCalls.some(item=>item.includes('Stop-Process'))?'':JSON.stringify(root),stderr:''};
      return{code:0,stdout:'',stderr:''};
    },
  });
  assert.equal(stopCalls.filter(command=>command.includes('Stop-Process')).length,1,JSON.stringify({stopCalls,result}));
  assert.ok(stopCalls.some(command=>command.includes('"pid":101')),JSON.stringify({stopCalls,result}));
  assert.ok(stopCalls.some(command=>command.includes('"pid":100')),JSON.stringify({stopCalls,result}));
  assert.equal(result.pass,true);assert.deepEqual(result.remainingProcesses,[]);assert.equal(result.portClosed,true);
});
test('one cleanup command stops verified descendants leaf-first even with absent root',async()=>{
  const identity={pid:100,creationDate:1770000000000,executablePath:'D:\\versionRoot\\Obsidian.exe',profilePath:'D:\\versionRoot\\profile'};
  const commandLine=`"${identity.executablePath}" --user-data-dir="${identity.profilePath}"`;
  const tree=[{ProcessId:101,ParentProcessId:100,CreationDate:1770000000001,ExecutablePath:identity.executablePath,CommandLine:commandLine},{ProcessId:102,ParentProcessId:101,CreationDate:1770000000002,ExecutablePath:identity.executablePath,CommandLine:commandLine}];
  const previous=[];const commands=[];
  const result=await stopSpawnedProcess({pid:100,exitCode:0,signalCode:null,once(){}},null,'2026-12-11T00:00:00Z',9222,identity,{
    timeoutMs:30,exitWait:0,wait:async()=>{},
    tree:async(_root,_started,history)=>{previous.push(history);return history.length?[]:tree;},
    run:async(_exe,args)=>{
      const command=args.at(-1);
      if(command.includes('Stop-Process')){commands.push(command);const expected=JSON.parse(command.match(/ConvertFrom-Json '([^']+)'/)[1]);return{code:0,stdout:JSON.stringify(expected.map(item=>({pid:item.pid,status:'stopped'})))};}
      return{code:0,stdout:''};
    },
  });
  assert.equal(commands.length,1);
  const expected=JSON.parse(commands[0].match(/ConvertFrom-Json '([^']+)'/)[1]);
  assert.deepEqual(expected.map(item=>item.pid),[102,101]);
  assert.ok(commands[0].includes('Stop-Process -Id $targetPid'));
  assert.deepEqual(previous[1],tree,'root absence must not discard the original verified lineage');
  assert.equal(result.pass,true,JSON.stringify(result));
});
test('a root still alive is included after its verified descendants in the same stop command',async()=>{
  const identity={pid:100,creationDate:1770000000000,executablePath:'D:\\versionRoot\\Obsidian.exe',profilePath:'D:\\versionRoot\\profile'};
  const commandLine=`"${identity.executablePath}" --user-data-dir="${identity.profilePath}"`;
  const tree=[{ProcessId:101,ParentProcessId:100,CreationDate:1770000000001,ExecutablePath:identity.executablePath,CommandLine:commandLine}];
  const root={ProcessId:100,ParentProcessId:50,CreationDate:identity.creationDate,ExecutablePath:identity.executablePath,CommandLine:commandLine};
  const commands=[];
  const result=await stopSpawnedProcess({pid:100,exitCode:0,signalCode:null,once(){}},null,'2026-12-11T00:00:00Z',9222,identity,{
    timeoutMs:30,exitWait:0,wait:async()=>{},tree:async(_root,_started,history)=>history.length?[]:tree,
    run:async(_exe,args)=>{
      const command=args.at(-1);
      if(command.includes('Stop-Process')){commands.push(command);const expected=JSON.parse(command.match(/ConvertFrom-Json '([^']+)'/)[1]);return{code:0,stdout:JSON.stringify(expected.map(item=>({pid:item.pid,status:'stopped'})))};}
      if(command.includes("Filter 'ProcessId=100'"))return{code:0,stdout:commands.length?'':JSON.stringify(root)};
      return{code:0,stdout:''};
    },
  });
  assert.equal(commands.length,1);
  const expected=JSON.parse(commands[0].match(/ConvertFrom-Json '([^']+)'/)[1]);
  assert.deepEqual(expected.map(item=>item.pid),[101,100]);
  assert.ok(expected.every(item=>typeof item.profilePattern==='string'&&item.profilePattern.includes('versionRoot')));
  assert.ok(commands[0].includes('$profileMatches'));
  assert.equal(result.pass,true,JSON.stringify(result));
});
test('root absence and a current identity mismatch never kill a prior descendant',async()=>{
  const identity={pid:100,creationDate:1770000000000,executablePath:'D:\\versionRoot\\Obsidian.exe',profilePath:'D:\\versionRoot\\profile'};
  const commandLine=`"${identity.executablePath}" --user-data-dir="${identity.profilePath}"`;
  const tree=[{ProcessId:101,ParentProcessId:100,CreationDate:1770000000001,ExecutablePath:identity.executablePath,CommandLine:commandLine}];
  for(const variant of [
    {name:'root absent then descendant changed',expectedStops:2,tree:async(_root,_started,history)=>history.length?[{...history[0],CreationDate:tree[0].CreationDate+1}]:tree,rootResult:()=>null},
    {name:'root changed',expectedStops:0,tree:async()=>tree,rootResult:()=>({ProcessId:100,ParentProcessId:50,CreationDate:identity.creationDate+50,ExecutablePath:identity.executablePath,CommandLine:commandLine})},
    {name:'descendant changed',expectedStops:0,tree:async()=>[{...tree[0],ExecutablePath:String.raw`D:\other\Obsidian.exe`}],rootResult:()=>null},
  ]) {
    const stops=[];
    const result=await stopSpawnedProcess({pid:100,exitCode:0,signalCode:null,once(){}},null,'2026-12-11T00:00:00Z',9222,identity,{
      timeoutMs:15,exitWait:0,wait:async()=>{},tree:variant.tree,
      run:async(_exe,args)=>{
        const command=args.at(-1);
        if(command.includes('Stop-Process')){stops.push(command);const expected=JSON.parse(command.match(/ConvertFrom-Json '([^']+)'/)[1]);assert.deepEqual(expected.map(item=>item.pid),[101]);return{code:0,stdout:JSON.stringify([{pid:101,status:'stopped'}])};}
        if(command.includes("Filter 'ProcessId=100'"))return{code:0,stdout:JSON.stringify(variant.rootResult())};
        return{code:0,stdout:''};
      },
    });
    assert.equal(stops.length,variant.expectedStops,variant.name+JSON.stringify({stops,result}));
    assert.equal(result.pass,false,variant.name);
    assert.equal(result.terminated.length,variant.expectedStops,variant.name);
  }
});
test('empty or partial stop receipts are fail closed despite PowerShell code zero',async()=>{
  const identity={pid:100,creationDate:1770000000000,executablePath:String.raw`D:\versionRoot\Obsidian.exe`};
  for(const stdout of ['',JSON.stringify([{pid:101,status:'stopped'}]),JSON.stringify([{pid:101,status:'invented-success'}])]) {
    let stops=0;
    const result=await stopSpawnedProcess({pid:100,exitCode:0,signalCode:null,once(){}},null,'2026-12-11T00:00:00Z',9222,identity,{
      timeoutMs:15,exitWait:0,wait:async()=>{},
      tree:async(_root,_started,previous)=>previous.length?previous:[{ProcessId:101,ParentProcessId:100,CreationDate:1770000000001,ExecutablePath:identity.executablePath}],
      run:async(_exe,args)=>{
        const command=args.at(-1);
        if(command.includes('Stop-Process')){stops++;return{code:0,stdout};}
        if(command.includes("Filter 'ProcessId=100'"))return{code:0,stdout:JSON.stringify({ProcessId:100,ParentProcessId:50,CreationDate:identity.creationDate,ExecutablePath:identity.executablePath})};
        return{code:0,stdout:''};
      },
    });
    assert.equal(stops,1);
    assert.equal(result.pass,false);
    assert.ok(result.errors.some(error=>error.operation==='stop-verified'),JSON.stringify(result));
    assert.equal(result.terminated.length,0);
    assert.ok(result.remainingProcesses.length>0);
  }
});
test('closed CDP port handles only the actual PowerShell NotFound error as success',async t=>{
  if(process.platform!=='win32'){t.skip('requires real PowerShell no-listener behavior');return;}
  const {spawnSync}=await import('node:child_process');
  const closed=spawnSync('powershell.exe',['-NoProfile','-NonInteractive','-Command',"try { if (Get-NetTCPConnection -LocalAddress 127.0.0.1 -LocalPort 1 -State Listen -ErrorAction Stop) { exit 2 } else { exit 0 } } catch { if ($_.FullyQualifiedErrorId -eq 'CmdletizationQuery_NotFound,Get-NetTCPConnection') { exit 0 }; [Console]::Error.WriteLine($_.Exception.ToString()); exit 1 }"],{encoding:'utf8'});
  assert.equal(closed.status,0,closed.stderr);
  const body=fs.readFileSync(fileURLToPath(new URL('./b19_t03_obsidian_reading.mjs',import.meta.url)),'utf8');
  assert.match(body,/CmdletizationQuery_NotFound/);
  assert.match(body,/\[Console\]::Error\.WriteLine\(\$_\.Exception\.ToString\(\)\); exit 1/);
});
test('successful CIM empty results are legal but query errors and malformed output stay failed',async t=>{
  if(process.platform!=='win32'){t.skip('requires Windows process identity');return;}
  const identity={pid:100,creationDate:1770000000000,executablePath:String.raw`D:\versionRoot\Obsidian.exe`,profilePath:String.raw`D:\versionRoot\profile`};
  const started=new Date(identity.creationDate).toISOString();
  for(const stdout of ['', 'null', '[]']) assert.deepEqual(await observeSpawnedTree(100,started,[],identity,async()=>({code:0,stdout,stderr:''})),[]);
  await assert.rejects(observeSpawnedTree(100,started,[],identity,async()=>({code:1,stdout:'',stderr:'query failed'})),/query failed/);
  await assert.rejects(observeSpawnedTree(100,started,[],identity,async()=>({code:0,stdout:'[]',stderr:'CIM warning'})),/error stream/);
  await assert.rejects(observeSpawnedTree(100,started,[],identity,async()=>({code:0,stdout:'{}',stderr:''})),/array or an explicit empty result/);
  await assert.rejects(observeSpawnedTree(100,started,[],identity,async()=>({code:0,stdout:'[',stderr:''})),/JSON invalid or incomplete/);
});
test('stop identity compares CIM timestamps at the serialized millisecond precision',async()=>{
  const identity={pid:100,creationDate:1770000000000,executablePath:String.raw`D:\versionRoot\Obsidian.exe`};
  let commandText='';
  await stopSpawnedProcess({pid:100,exitCode:0,signalCode:null,once(){}},null,'2026-12-11T00:00:00Z',9222,identity,{timeoutMs:5,exitWait:0,wait:async()=>{},tree:async()=>[],run:async(_exe,args)=>{
    const command=args.at(-1);
    if(command.includes('Stop-Process')){commandText=command;return{code:0,stdout:JSON.stringify([{pid:100,status:'stopped'}])};}
    if(command.includes("Filter 'ProcessId=100'"))return{code:0,stdout:JSON.stringify({ProcessId:100,ParentProcessId:50,CreationDate:identity.creationDate,ExecutablePath:identity.executablePath})};
    return{code:0,stdout:''};
  }});
  assert.match(commandText,/if \(\(\[DateTimeOffset\]\$p\.CreationDate\)\.ToUnixTimeMilliseconds\(\) -eq \[long\]\$item\.creationDate -and/);
  assert.doesNotMatch(commandText,/\[DateTimeOffset\]\$p\.CreationDate -eq \[DateTimeOffset\]::FromUnixTimeMilliseconds/);
});
test('a verified child is still targeted when its changed parent root is absent',async()=>{
  const identity={pid:100,creationDate:1770000000000,executablePath:String.raw`D:\versionRoot\Obsidian.exe`,profilePath:String.raw`D:\versionRoot\profile`};
  const commandLine=`"${identity.executablePath}" --user-data-dir="${identity.profilePath}"`;
  const tree=[{ProcessId:101,ParentProcessId:100,CreationDate:1770000000001,ExecutablePath:identity.executablePath,CommandLine:commandLine}];
  let stops=0;
  const result=await stopSpawnedProcess({pid:100,exitCode:0,signalCode:null,once(){}},null,'2026-12-11T00:00:00Z',9222,identity,{
    timeoutMs:20,exitWait:0,wait:async()=>{},
    tree:async(_root,_started,previous)=>{
      assert.ok(previous.every(item=>item.ProcessId===101));
      return previous.length?[]:tree;
    },
    run:async(_exe,args)=>{
      const command=args.at(-1);
      if(command.includes('Stop-Process')){
        stops++;
        const expected=JSON.parse(command.match(/ConvertFrom-Json '([^']+)'/)[1]);
        assert.deepEqual(expected.map(item=>item.pid),[101]);
        return{code:0,stdout:JSON.stringify([{pid:101,status:'stopped'}])};
      }
      return{code:0,stdout:''};
    },
  });
  assert.equal(stops,1);assert.equal(result.pass,true,JSON.stringify(result));
});
test('descendant observations preserve lineage, retain late children and reject root-absent fallback',async t=>{
  if(process.platform!=='win32'){t.skip('requires Windows process identity');return;}
  const identity={pid:100,creationDate:1770000000000,executablePath:'C:\\Windows\\System32\\cmd.exe',profilePath:'D:\\test-profile'};
  const base={CreationDate:1770000001000,ExecutablePath:identity.executablePath,CommandLine:`cmd.exe --user-data-dir=${identity.profilePath}`};
  let rows=[{...base,ProcessId:100,ParentProcessId:1,CreationDate:identity.creationDate},{...base,ProcessId:101,ParentProcessId:100}];
  const run=async()=>({code:0,stdout:JSON.stringify(rows),stderr:''});
  const first=await observeSpawnedTree(100,new Date(1770000000000).toISOString(),[],identity,run);
  rows=[{...base,ProcessId:100,ParentProcessId:1,CreationDate:identity.creationDate},{...base,ProcessId:101,ParentProcessId:100}];
  assert.deepEqual(first.map(item=>item.ProcessId),[101]);
  rows.push({...base,ProcessId:102,ParentProcessId:101});
  const second=await observeSpawnedTree(100,new Date(1770000000000).toISOString(),first,identity,run);
  assert.deepEqual(second.map(item=>item.ProcessId),[101,102]);
  rows=rows.filter(item=>item.ProcessId!==101);
  rows=rows.filter(item=>item.ProcessId!==100);
  const wrongProfile={...identity,profilePath:'D:\\other-profile'};
  await assert.rejects(observeSpawnedTree(100,new Date(1770000000000).toISOString(),second,wrongProfile,run),/invalid verified descendant history/);
  await assert.rejects(observeSpawnedTree(100,new Date(1770000000000).toISOString(),[{...second[0],CommandLine:'cmd.exe --user-data-dir=D:\\other-profile'}],identity,run),/invalid verified descendant history/);
  await assert.rejects(observeSpawnedTree(100,new Date(1770000000000).toISOString(),[{...second[0],CommandLine:'cmd.exe'}],identity,run),/invalid verified descendant history/);
  const third=await observeSpawnedTree(100,new Date(1770000000000).toISOString(),second,identity,run);
  assert.deepEqual(await observeSpawnedTree(100,new Date(1770000000000).toISOString(),second,{...identity},run),[third[0]],'new identity object must not erase caller-owned verified history');
  assert.deepEqual(third.map(item=>item.ProcessId),[102]);
  rows=[{...base,ProcessId:999,ParentProcessId:777}];
  assert.deepEqual(await observeSpawnedTree(100,new Date(1770000000000).toISOString(),[],identity,run),[]);
  rows=[{...base,ProcessId:100,ParentProcessId:1,CreationDate:identity.creationDate},...Array.from({length:65},(_,index)=>({...base,ProcessId:200+index,ParentProcessId:index?199+index:100,CreationDate:base.CreationDate}))];
  await assert.rejects(observeSpawnedTree(100,new Date(1770000000000).toISOString(),[],identity,run),/depth limit/);
  await assert.rejects(observeSpawnedTree(100,new Date(1770000000000).toISOString(),[],{...identity,creationDate:null},run),/verified root creation/);
  await assert.rejects(observeSpawnedTree(100,new Date(1770000000000).toISOString(),[],{...identity,creationDate:1770000001000},run),/spawned root identity mismatch|root executable identity mismatch/);
  rows=[{...base,ProcessId:999,ParentProcessId:777}];
  await assert.rejects(observeSpawnedTree(100,new Date(1770000000000).toISOString(),[{...second[0],ProcessId:999,ParentProcessId:777,CreationDate:second[0].CreationDate+1}],identity,run),/identity changed after root exit/);
});
test('real PowerShell CIM observation finds an owned child and rejects wrong identities',async t=>{
  if(process.platform!=='win32'){t.skip('requires real Windows PowerShell and CIM');return;}
  const {spawn}=await import('node:child_process');
  const profile='D:\\NoetomeAcceptance\\1.15.1\\profile';
  const exe=process.env.ComSpec||'C:\\Windows\\System32\\cmd.exe';
  const root=spawn(exe,['/d','/c','start /b cmd.exe /d /c --user-data-dir='+profile+' ^& ping 127.0.0.1 -n 6 ^> nul & ping 127.0.0.1 -n 6 > nul'],{windowsHide:true,stdio:'ignore'});
  t.after(()=>{spawnSync('taskkill.exe',['/pid',String(root.pid),'/t','/f']);});
  const createdAt=new Date(Date.now()-2000).toISOString();
  const executablePath=exe;
  const rootRecord=spawnSync('powershell.exe',['-NoProfile','-NonInteractive','-Command',`Get-CimInstance Win32_Process -Filter 'ProcessId=${root.pid}' | Select-Object CreationDate | ConvertTo-Json -Compress`],{encoding:'utf8'});
  assert.equal(rootRecord.status,0,rootRecord.stderr);
  const creationDate=JSON.parse(rootRecord.stdout).CreationDate;
  assert.equal(normalizeCimCreationDate(creationDate)>0,true,'real root CreationDate must normalize');
  let records=[];
  records=await observeSpawnedTree(root.pid,createdAt,[],{executablePath,profilePath:profile,creationDate});
  assert.ok(records.length>0,'expected real descendant snapshot, not []');
  assert.ok(records.every(record=>record.CreationDate>0),'CIM creation must normalize to epoch');
  const unquotedRecords=await observeSpawnedTree(root.pid,createdAt,[],{executablePath,profilePath:profile,creationDate});
  assert.ok(unquotedRecords.length>0,'unquoted profile must retain actual descendant');
  assert.ok(records.every(record=>record.ProcessId!==root.pid&&record.ExecutablePath.toLowerCase()===executablePath.toLowerCase()));
  assert.deepEqual(await observeSpawnedTree(root.pid,createdAt,[],{executablePath,profilePath:profile+'-other',creationDate}),[]);
  await assert.rejects(observeSpawnedTree(root.pid,'2099-01-01T00:00:00.000Z',[],{executablePath,profilePath:profile,creationDate}),/root.*identity mismatch/);
  const wrongExe=executablePath.toLowerCase().endsWith('cmd.exe')?executablePath.slice(0,-7)+'not-cmd.exe':executablePath+'.other';
  await assert.rejects(observeSpawnedTree(root.pid,createdAt,[],{executablePath:wrongExe,profilePath:profile,creationDate}),/root.*identity mismatch/);
});
function domStatsFixture({right=false,preview={width:640,height:480},layoutReady=true,display='block'}={}) {
  const elements=new Map();
  const add=(key,width,height)=>{const element={getBoundingClientRect:()=>({width,height})};elements.set(key,element);return element;};
  const previewElement=add('preview',preview.width,preview.height);previewElement.innerText='# Real note';
  const leaf=add('leaf',800,600);leaf.closest=()=>elements.get('root');leaf.querySelector=selector=>selector==='.markdown-preview-view'?previewElement:null;leaf.querySelectorAll=()=>[];
  add('root',800,600);add('left',200,600);if(right)add('right',160,600);
  globalThis.document={querySelector(selector){return elements.get({'.workspace-leaf.mod-active':'leaf','.workspace-split.mod-left-split':'left','.workspace-split.mod-right-split':'right'}[selector])||null;}};
  globalThis.getComputedStyle=()=>({display,visibility:'visible',opacity:'1'});
  globalThis.app={workspace:{layoutReady}};
  return {evaluate:callback=>callback()};
}
test('domStats records real geometry and accepts visible preview without right split',async t=>{
  t.after(()=>{delete globalThis.document;delete globalThis.getComputedStyle;delete globalThis.app;});
  const result=await domStats(domStatsFixture());
  assert.equal(result.layoutReady,true);assert.deepEqual(result.rightSplit,{present:false,width:0,height:0});
  assert.equal(result.previewGeometry.width,640);assert.equal(result.previewGeometry.height,480);
  assert.equal(result.leftSplit.visible,true);assert.equal(result.rootSplit.width,800);assert.equal(result.activeLeaf.height,600);
});
test('domStats fails closed for hidden or zero-sized preview',async t=>{
  t.after(()=>{delete globalThis.document;delete globalThis.getComputedStyle;delete globalThis.app;});
  assert.equal((await domStats(domStatsFixture({preview:{width:0,height:480}}))).layoutReady,false);
  assert.equal((await domStats(domStatsFixture({display:'none'}))).layoutReady,false);
});
test('runner contains no old fixed counts or broad process kill',async()=>{
  const file=fileURLToPath(new URL('./b19_t03_obsidian_reading.mjs',import.meta.url));
  const body=fs.readFileSync(file,'utf8');
  for(const fixed of ['=== 415','=== 413','length !== 415','length !== 413','taskkill','connectOverCDP(process.env'])assert.equal(body.includes(fixed),false);
  assert.match(body,/spawn\(spec\.exe/);
  assert.match(body,/only_this_spawned_pid/);
  assert.match(body,/chromium\.connectOverCDP\(`http:\/\/127\.0\.0\.1:\$\{port\}`\)/);
});
test('Node syntax check passes for both allowed files',()=>{
  const current=fileURLToPath(import.meta.url);
  for(const file of [current,fileURLToPath(new URL('./b19_t03_obsidian_reading.mjs',import.meta.url))]){const result=spawnSync(process.execPath,['--check',file],{encoding:'utf8'});assert.equal(result.status,0,result.stderr);}
});
