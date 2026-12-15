import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const js = readFileSync(new URL('../scripts/b20/t02_draft.js', import.meta.url), 'utf8');
const codec = vm.runInNewContext(js + '\nDraftCodec', { TextEncoder, TextDecoder, Uint8Array });
const sha = text => createHash('sha256').update(text).digest('hex');
const bytes = text => new TextEncoder().encode(text);
const binding = {
  workbook_id: 'synthetic-workbook', workbook_sha256: sha('book'), reference_sha256: sha('refs'),
  errata_sha256: sha('errata'), trace_sha256: sha('trace'), source_sha256: sha('source'),
};
const items = ['A001', 'A002', 'A162'].map(id => ({ id, item_sha256: sha(id), claim: '私有原文' }));
const desk = { binding, items };
const format = 'noetome-review-draft-v1';
const row = (n = 0, decision = 'accept', reason = '') =>
  ({ id: items[n].id, item_sha256: items[n].item_sha256, decision, reason });
const document = rows => JSON.stringify({ format, binding, rows });
const decode = text => codec.decode(desk, bytes(text));
const reverse = value => Object.fromEntries(Object.entries(value).reverse());

function roundTrip(rows) {
  const raw = codec.encode(desk, rows);
  assert.equal(raw, document(rows));
  assert.equal(JSON.stringify(decode(raw)), JSON.stringify(rows));
  assert.ok(!raw.includes('私有原文'));
  return raw;
}

function invalid(rows) {
  assert.throws(() => codec.encode(desk, rows));
  assert.throws(() => decode(document(rows)));
}

test('文件上限与意见长度上限', () => {
  assert.equal(codec.maxBytes, 3 * 1024 * 1024);
  assert.equal(codec.maxReason, 2000);
});
test('空草稿', () => roundTrip([]));
test('稀疏意见、多行中文、制表符、组合字符与 emoji', () => {
  roundTrip([row(), row(2, '', '下一步\n核对\t🧭 e\u0301')]);
});
test('四种判断的理由规则', () => {
  for (const decision of ['', 'accept', 'accept_with_changes', 'reject']) {
    roundTrip([row(0, decision, '有理由')]);
    if (decision !== 'accept') {
      invalid([row(0, decision)]);
      invalid([row(0, decision, ' \t\n')]);
    }
  }
});
test('编码按固定字段顺序写入，与来源对象的键顺序无关', () => {
  assert.equal(codec.encode({ items, binding: reverse(binding) }, [reverse(row())]), document([row()]));
});
test('UTF-16 长度边界、控制字符与孤立代理码元', () => {
  const full = '😀'.repeat(999) + 'ab';
  roundTrip([row(0, 'reject', full)]);
  invalid([row(0, 'reject', full + 'c')]);
  for (const bad of ['\r', '\0', '\x01', '\x7f', '\x85', '\ud800', '\udc00']) {
    invalid([row(0, 'accept_with_changes', '甲' + bad + '乙')]);
  }
});
test('行必须唯一且按工作簿顺序，不能冒用另一项或附加签署', () => {
  const a = row();
  for (const rows of [
    null, { 0: a }, [a, a], [a, row(0, 'reject', '另一条')], [row(1), a], [{ ...a, id: 'Z999' }],
    [{ ...a, item_sha256: sha('wrong') }], [{ ...a, signed: true }], [{ ...a, reason: undefined }],
    [row(0, 'approve')], [row(0, 1)], [row(0, 'accept', null)], [row(0, 'accept', 42)],
  ]) invalid(rows);
});
test('拒绝重复键、转义改写、额外字段、错序键和不支持的格式', () => {
  const a = row(0, 'accept', '留档');
  const raw = document([a]);
  const doc = JSON.parse(raw);
  for (const bad of [
    raw.replace('"format":', '"format":"noetome-review-draft-v1","format":'),
    raw.replace('"decision":', '"decision":"accept","decision":'),
    raw.replace('留档', '\\u7559\\u6863'), ' ' + raw, raw + '\n', JSON.stringify(doc, null, 2),
    JSON.stringify(reverse(doc)), JSON.stringify({ ...doc, binding: reverse(binding) }),
    document([reverse(a)]), JSON.stringify({ ...doc, signed: true }),
    JSON.stringify({ ...doc, binding: { ...binding, signed: true } }),
    JSON.stringify({ ...doc, format: 'noetome-review-draft-v2' }),
  ]) {
    assert.notEqual(bad, raw);
    assert.throws(() => decode(bad));
  }
});
test('拒绝格式正确但类型不匹配的 JSON、空值和截断文件', () => {
  for (const bad of ['', '{}', 'null', '[]', document([row()]).slice(0, -1)]) {
    assert.throws(() => decode(bad));
  }
});
test('来源六字段或条目摘要变化时旧草稿失效', () => {
  const raw = bytes(roundTrip([row(), row(1, 'reject', '证据不足')]));
  for (const field of Object.keys(binding)) {
    const changed = { ...desk, binding: { ...binding, [field]: sha('changed') } };
    assert.throws(() => codec.decode(changed, raw));
  }
  const changed = structuredClone(desk);
  changed.items[0].item_sha256 = sha('changed');
  assert.throws(() => codec.decode(changed, raw));
});
test('严格 UTF-8，无 BOM、非法字节和尾换行', () => {
  const raw = document([row(0, 'accept', '严格')]);
  const corrupt = Buffer.from(raw);
  corrupt[corrupt.indexOf('严格')] = 0xff;
  for (const bad of [raw, bytes('\ufeff' + raw), bytes(raw + '\n'), corrupt]) {
    assert.throws(() => codec.decode(desk, bad));
  }
});
test('3 MiB 上限同时约束输入和输出', () => {
  const many = Array.from({ length: 1700 }, (_, i) => ({ id: 'test' + i, item_sha256: sha(String(i)) }));
  const rows = many.map(item => ({ ...item, decision: 'reject', reason: 'x'.repeat(codec.maxReason) }));
  const bigDesk = { items: many, binding };
  const input = bytes(document(rows));
  assert.ok(input.length > codec.maxBytes);
  assert.throws(() => codec.encode(bigDesk, rows));
  assert.throws(() => codec.decode(bigDesk, input));
  assert.throws(() => codec.decode(desk, new Uint8Array(codec.maxBytes + 1)));
});
test('解析失败不回显意见', () => {
  const marker = '绝密合成输入片段甲';
  const rows = [row(0, 'reject', marker + '\r尾')];
  const privateError = e => !String(e).includes(marker);
  assert.throws(() => codec.encode(desk, rows), privateError);
  assert.throws(() => decode(document(rows)), privateError);
  assert.throws(() => decode('{"' + marker + '":'), privateError);
});
