'use strict';
// 由 vault_review.cjs --scale 调用。所有确认操作只使用新建的合成根。
const assert = require('node:assert/strict');
const {pathToFileURL} = require('node:url');
const fs = require('node:fs'), path = require('node:path');

function buildFixture(work, write, run, sha256) {
  const total = 3000, pkg = path.join(work, 'pkg'), root = path.join(work, 'root');
  const candidateDir = path.join(work, 'candidate'), notes = [], edits = [], items = [];

  for (let index = 0; index < total; index++) {
    const name = '专题' + String(index).padStart(4, '0');
    const relativePath = `笔记/${name}.md`, baseline = `baseline/${name}.md`;
    const prev = (index + total - 1) % total, next = (index + 1) % total;
    const links = [prev, next].map(i => `[[专题${String(i).padStart(4, '0')}#^item-${i}]]`).join(' ');
    const generated = `# ${name}\n\n原始段落 ^item-${index}\n\n${links}\n`;
    const nextDraft = `# ${name}\n\n修订段落 ^item-${index}\n\n${links}\n`;
    const current = index % 15 === 0 ? generated + `\n个人标注 ${index}。\r\n` : generated;
    write(path.join(pkg, baseline), generated);
    write(path.join(candidateDir, relativePath), nextDraft);
    notes.push({path: relativePath, title: name, baseline, sha256: sha256(generated),
      byte_length: Buffer.byteLength(generated)});
    edits.push({kind: 'edit', path: relativePath});
    items.push({path: relativePath, generated, current, candidate: nextDraft});
  }

  write(path.join(pkg, 'author.json'), JSON.stringify({
    policy: 'managed-vault-update-v1',
    description: '合成规模：3000 篇编辑与 200 篇计划前人工改动',
    notes, resources: [], links: [], operations: ['edit'],
    limits: {max_notes: total, max_resources: 0, max_operations_per_plan: total}
  }, null, 2) + '\n');

  write(path.join(candidateDir, 'operations.json'), JSON.stringify({
    policy: 'managed-vault-update-v1',
    case_id: 'synthetic-scale-review',
    summary: '合成规模：3000 篇编辑，其中 200 篇计划前已人工改动',
    operations: edits
  }, null, 2) + '\n');

  run('vault', 'adopt', path.join(pkg, 'author.json'), root);

  for (let index = 0; index < total; index += 15) {
    const file = items[index];
    fs.appendFileSync(path.join(root, 'vault', file.path), file.current.slice(file.generated.length));
  }
  return items;
}

async function exercise(browser, work, preview, edits, digest) {
  const context = await browser.newContext({
    offline: true, serviceWorkers: 'block', acceptDownloads: true, viewport: {width: 1280, height: 800},
  });
  const url = pathToFileURL(preview).href;
  const page = await context.newPage(), unexpected = [];
  context.on('request', request => { if (request.url() !== url) unexpected.push(request.url()); });
  page.on('pageerror', error => unexpected.push(error.message));
  page.on('websocket', socket => unexpected.push(socket.url()));
  const click = selector => page.locator(selector).click();
  const label = selector => page.locator(selector).textContent();
  async function save(name, expected) {
    await click('#save');
    const [download] = await Promise.all([page.waitForEvent('download'), click('#download')]);
    const file = path.join(work, name + '.json');
    await download.saveAs(file);
    const policy = 'managed-vault-review-v1' + (expected.length === edits.length ? '' : '-draft');
    assert.deepEqual(JSON.parse(fs.readFileSync(file, 'utf8')),
      {policy, plan_sha256: digest, decisions: expected});
    return file;
  }
  try {
    await page.goto(url);
    assert.equal(await label('#total'), '3000 项 · 200 项未选');
    assert.equal(await label('#pages'), '10');
    assert.equal(await page.locator('#list > li').count(), 20);
    assert.match(await label('#viewer'), /个人标注 0/);
    await click('[data-view=full]');
    assert.equal(await page.locator('.pane').count(), 3);
    await click('#forward');
    assert.equal(await label('#title'), '专题0300.md');
    await click('[data-filter=all]');
    assert.equal(await label('#pages'), '150');
    await page.locator('#page').fill('150');
    await page.locator('#page').press('Enter');
    assert.equal(await label('#title'), '专题2980.md');
    await page.locator('#search').fill('2999');
    assert.equal(await label('#title'), '专题2999.md');
    assert.equal(await page.locator('#choices').isVisible(), false);

    await click('#reset');
    await click('[data-filter=manual]');
    await click('#keep');
    const replace = edits.map(({path, current_sha256, candidate_sha256}) =>
      ({path, current_sha256, candidate_sha256, decision: 'replace'}));
    const keepFirst = replace.slice();
    keepFirst[0] = {...replace[0], decision: 'keep'};
    const partial = await save('partial', keepFirst.slice(0, 1));
    await page.reload();
    await page.locator('#input').setInputFiles(partial);
    await click('#download');
    assert.equal(await label('#progressText'), '已决定 1 / 200');
    for (let i = 1; i < edits.length; i++) {
      assert.equal(await label('#title'), path.basename(edits[i].path));
      await click('#replace');
      if (i + 1 < edits.length) await click('#next');
    }
    const hold = await save('hold', keepFirst);
    await page.reload();
    await page.locator('#input').setInputFiles(hold);
    await click('#download');
    assert.equal(await label('#title'), '专题0000.md');
    await click('#replace');
    const approve = await save('approve', replace);
    assert.deepEqual(unexpected, []);
    return {partial, hold, approve};
  } finally { await context.close(); }
}

module.exports = async function scale(work, browser, {write, run, refuse, snapshot, sha256}) {
  const files = buildFixture(work, write, run, sha256);
  const root = path.join(work, 'root'), vault = path.join(root, 'vault');
  const plan = path.join(work, 'plan.json'), preview = path.join(work, 'review.html');
  const initial = snapshot(vault);
  assert.equal(files.length, 3000);
  for (const file of files) {
    assert.equal(initial[path.normalize(file.path)].digest, sha256(file.current));
  }
  const status = run('vault', 'status', root);
  assert.match(status, /与上次生成稿不同：200 项/);
  assert.match(status, /6000 条可解析，0 条待核/);
  run('vault', 'plan', root, path.join(work, 'candidate'), plan);
  const report = JSON.parse(fs.readFileSync(plan, 'utf8'));
  const edits = files.filter((_, i) => i % 15 === 0).map(file => ({
    path: file.path, generation: 0, generated_sha256: sha256(file.generated),
    current_sha256: sha256(file.current), candidate_sha256: sha256(file.candidate),
  }));
  assert.deepEqual(report.manual_edits, edits);
  const before = snapshot(root);
  const blocked = path.join(work, 'blocked.json');
  refuse('manual-review-required', 'vault', 'approve', root, plan, blocked);
  run('vault', 'review', root, plan, preview);
  const html = fs.readFileSync(preview, 'utf8');
  const body = JSON.parse(html.split('<script id="review-data" type="application/json">')[1].split('</script>')[0]);
  assert.equal(body.plan_sha256, report.plan_sha256);
  assert.equal(body.files.length, files.length);
  assert.equal(body.manual_count, 200);
  for (const [i, file] of files.entries()) {
    const row = body.files[i];
    assert.equal(row.path, file.path);
    assert.equal(row.manual, i % 15 === 0);
    for (const key of ['generated', 'current', 'candidate']) {
      const text = file[key];
      assert.deepEqual(row[key], {sha256: sha256(text), bytes: Buffer.byteLength(text), text});
    }
  }
  const {partial, hold, approve} = await exercise(browser, work, preview, edits, report.plan_sha256);
  assert.deepEqual(snapshot(root), before, '生成或查看对照页改变了现场');
  const args = ['vault', 'approve-reviewed', root, plan];
  refuse('manual-review-invalid', ...args, partial, blocked);
  assert.deepEqual(snapshot(root), before, '不完整的意见不应影响后续核对');
  const approval = path.join(work, 'prior.approval');
  run(...args, approve, approval);
  assert.deepEqual(JSON.parse(fs.readFileSync(approval, 'utf8')).reviewed, JSON.parse(fs.readFileSync(approve, 'utf8')));
  refuse('manual-review-kept', ...args, hold, blocked);
  assert.equal(fs.existsSync(blocked), false);
  const held = snapshot(root);
  refuse('manual-review-kept', 'vault', 'publish', root, approval);
  assert.deepEqual(snapshot(root), held, '重放旧批准改变了已保留的现场');
  assert.deepEqual(snapshot(vault), initial);
  console.log('已核对 3000 篇、6000 条块链接、200 份批注及从浏览器返回的三份意见，未发布。');
};
