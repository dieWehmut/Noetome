'use strict';
const assert = require('node:assert/strict');
const {spawnSync} = require('node:child_process');
const {createHash} = require('node:crypto'), {pathToFileURL} = require('node:url');
const fs = require('node:fs'), os = require('node:os'), path = require('node:path');

const [cliArg, mode, ...extra] = process.argv.slice(2);
if (!cliArg || (mode !== undefined && mode !== '--scale') || extra.length) {
  console.error('请运行 node scripts/acceptance/vault_review.cjs <CLI路径> [--scale]');
  process.exit(2);
}
const cli = path.resolve(cliArg);
const {chromium} = require('playwright');
const sha256 = data => createHash('sha256').update(data).digest('hex');
const text = async locator => (await locator.textContent()).trim();

function write(file, data) {
  fs.mkdirSync(path.dirname(file), {recursive: true});
  fs.writeFileSync(file, data);
}
function invoke(args, refusal) {
  const timeout = mode === '--scale' ? 120000 : 30000;
  const result = spawnSync(cli, args, {encoding: 'utf8', timeout, windowsHide: true});
  if (result.error) throw result.error;
  const output = result.stdout + result.stderr;
  assert.equal(result.status, refusal ? 3 : 0, `${args.slice(0, 2).join(' ')} 结果异常\n${output.slice(0, 600)}`);
  if (refusal) assert.ok(output.includes(refusal), `应明确报告 ${refusal}`);
  return result.stdout;
}
const run = (...args) => invoke(args);
const refuse = (reason, ...args) => invoke(args, reason);
function snapshot(dir, base = dir) {
  const out = {};
  for (const entry of fs.readdirSync(dir, {withFileTypes: true})) {
    const full = path.join(dir, entry.name), rel = path.relative(base, full);
    if (entry.isDirectory()) Object.assign(out, {[rel + '/']: 'dir'}, snapshot(full, base));
    else {
      const {ino, mtimeNs} = fs.statSync(full, {bigint: true});
      out[rel] = {ino, mtimeNs, digest: sha256(fs.readFileSync(full))};
    }
  }
  return out;
}
async function checkDiff(page, {range, contains, minus, plus}) {
  const value = await text(page.locator('.ranges'));
  assert.ok(!/内容相同|均无此文件/.test(value), `误报相同: ${value}`);
  if (range) assert.equal(value, range);
  if (contains) assert.match(value, contains);
  assert.equal(await page.locator('.panes .pane').count(), 2);
  if (minus) assert.match(await text(page.locator('.pane.minus')), minus);
  if (plus) assert.match(await text(page.locator('.pane.plus')), plus);
}

(async () => {
  const work = fs.mkdtempSync(path.join(os.tmpdir(), 'noetome-vault-review-'));
  const pkg = path.join(work, 'pkg'), root = path.join(work, 'root');
  const candidate = path.join(work, 'candidate'), plan = path.join(work, 'plan.json');
  const review = path.join(work, 'review.html'), invalid = path.join(work, 'invalid.json');
  const emptyPath = '笔记/空.md', oldPath = '笔记/原.md';
  const emptyBase = '', oldBase = '接管时的正文\n' + '甲'.repeat(4001) + '\r\n';
  const edited = '候选重新写入的正文\n';
  const note = (file, title, base, data) => ({path: file, title, baseline: `baseline/${base}`,
    sha256: sha256(data), byte_length: Buffer.byteLength(data)});
  write(path.join(pkg, 'baseline/empty.md'), emptyBase);
  write(path.join(pkg, 'baseline/old.md'), oldBase);
  write(path.join(pkg, 'author.json'), JSON.stringify({
    policy: 'managed-vault-update-v1', description: '合成回归：缺失与空文件',
    notes: [note(emptyPath, '空', 'empty.md', emptyBase), note(oldPath, '原', 'old.md', oldBase)],
    resources: [], links: [], operations: ['edit'], limits: {max_notes: 2, max_resources: 0, max_operations_per_plan: 2}
  }, null, 2) + '\n');
  write(path.join(candidate, 'operations.json'), JSON.stringify({
    policy: 'managed-vault-update-v1', case_id: 'synthetic-missing-empty',
    summary: '合成回归：移走文件后重建内容与空文件',
    operations: [{kind: 'edit', path: emptyPath}, {kind: 'edit', path: oldPath}]
  }, null, 2) + '\n');
  write(path.join(candidate, emptyPath), edited);
  write(path.join(candidate, oldPath), '');
  write(invalid, '{"policy":"invalid"}\n');
  run('vault', 'adopt', path.join(pkg, 'author.json'), root);
  fs.renameSync(path.join(root, 'vault', emptyPath), path.join(work, 'moved-empty.md'));
  fs.renameSync(path.join(root, 'vault', oldPath), path.join(work, 'moved-old.md'));
  run('vault', 'plan', root, candidate, plan);
  const before = snapshot(root);
  run('vault', 'review', root, plan, review);
  const channel = process.env.NOETOME_REVIEW_BROWSER?.trim();
  const browser = await chromium.launch({headless: true, ...(channel ? {channel} : {})});
  try {
    const context = await browser.newContext({viewport: {width: 360, height: 640}, offline: true});
    const page = await context.newPage(), outbound = [], errors = [];
    page.on('request', request => { if (request.url() !== pathToFileURL(review).href) outbound.push(request.url()); });
    page.on('pageerror', error => errors.push(error.message));
    page.on('websocket', socket => outbound.push(socket.url()));
    await page.goto(pathToFileURL(review).href);
    await page.setInputFiles('#input', invalid);
    await page.locator('#notice').waitFor({state: 'visible'});
    assert.match(await page.locator('#message').textContent(), /无法载入/);
    await page.locator('#toggle').click();
    assert.equal(await page.locator('#toggle').getAttribute('aria-expanded'), 'true');
    await page.locator(`#list button[title="${emptyPath}"]`).click();
    assert.equal(await page.locator('#title').textContent(), '空.md');
    await checkDiff(page, {range: '空文件已不在原位置。', minus: /文件存在，内容为空。/, plus: /该版本没有这个文件。/});
    await page.locator('[data-view="changes"]').click();
    await checkDiff(page, {contains: /变化范围/, minus: /该版本没有这个文件。/, plus: /候选重新写入的正文/});
    await page.locator('#toggle').click();
    await page.locator(`#list button[title="${oldPath}"]`).click();
    assert.equal(await page.locator('#title').textContent(), '原.md');
    await checkDiff(page, {contains: /变化范围/, minus: /接管时的正文/, plus: /该版本没有这个文件。/});
    await page.locator('#wrap').click();
    const lastLine = page.locator('.pane.minus .line').last();
    assert.equal(await lastLine.locator('.eol').count(), 1, '折叠的长行也必须显示行尾');
    assert.equal(await text(lastLine.locator('.eol')), 'CRLF');
    await lastLine.getByRole('button', {name: /展开本行/}).click();
    assert.equal(await text(lastLine.locator('.eol')), 'CRLF');
    await page.locator('[data-view="changes"]').click();
    await checkDiff(page, {range: '新增了空文件。', minus: /该版本没有这个文件。/, plus: /文件存在，内容为空。/});
    assert.deepEqual(snapshot(root), before, '预览或浏览器操作改写了托管根');
    assert.deepEqual(errors, [], '页面运行异常');
    assert.deepEqual(outbound, [], '页面尝试外联');
    console.log('已验证空文件、缺失文件、长行行尾、窄屏提示及只读边界。');
    await context.close();
    if (mode === '--scale') {
      const scale = require('./vault_review_scale.cjs');
      await scale(path.join(work, 'scale'), browser, {write, run, refuse, snapshot, sha256});
    }
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
