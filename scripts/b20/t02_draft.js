// Drafts are unsigned notes. Re-encode with the trusted desk's binding and a fixed
// field order to reject unknown fields, duplicate JSON keys and stale identities.
const DraftCodec = (() => {
  const maxBytes = 3 * 1024 * 1024;
  const maxReason = 2000;
  const format = "noetome-review-draft-v1";
  const hashes = ["workbook_sha256", "reference_sha256", "errata_sha256", "trace_sha256", "source_sha256"];
  const decisions = new Set(["", "accept", "accept_with_changes", "reject"]);
  const sha = value => typeof value === "string" && /^[0-9a-f]{64}$/.test(value);

  function check(ok) {
    if (!ok) throw new Error("草稿格式、条目或来源不匹配。");
  }

  function fields(object, keys) {
    check(object && typeof object === "object" && !Array.isArray(object));
    check(Object.keys(object).length === keys.length && keys.every(key => Object.hasOwn(object, key)));
    return Object.fromEntries(keys.map(key => [key, object[key]]));
  }

  function encode(desk, rows) {
    const binding = fields(desk.binding, ["workbook_id", ...hashes]);
    check(typeof binding.workbook_id === "string" && binding.workbook_id && hashes.every(k => sha(binding[k])));
    check(Array.isArray(desk.items) && Array.isArray(rows) && rows.length <= desk.items.length);
    const index = new Map();
    for (const [n, item] of desk.items.entries()) {
      check(item && typeof item.id === "string" && item.id && !index.has(item.id) && sha(item.item_sha256));
      index.set(item.id, n);
    }
    let previous = -1;
    const normalized = [];
    for (const input of rows) {
      const row = fields(input, ["id", "item_sha256", "decision", "reason"]);
      const n = index.get(row.id);
      check(n > previous && desk.items[n].item_sha256 === row.item_sha256);
      previous = n;
      const { decision, reason } = row;
      check(decisions.has(decision) && typeof reason === "string" && reason.length <= maxReason);
      // With the u flag, valid surrogate pairs are single code points outside this range.
      check(!/[\x00-\x08\x0b-\x1f\x7f-\x9f\ud800-\udfff]/u.test(reason));
      check(decision === "accept" || reason.trim());
      normalized.push(row);
    }
    const text = JSON.stringify({ format, binding, rows: normalized });
    check(new TextEncoder().encode(text).length <= maxBytes);
    return text;
  }

  function decode(desk, bytes) {
    check(bytes instanceof Uint8Array && bytes.byteLength <= maxBytes);
    try {
      // Preserve any BOM so that it cannot disappear before the exact comparison.
      const text = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(bytes);
      const { rows } = JSON.parse(text);
      check(encode(desk, rows) === text);
      return rows;
    } catch {
      // Parser errors may quote private reviewer input.
      throw new Error("无法读取。请使用本工作台导出的原始 JSON 草稿。");
    }
  }
  return Object.freeze({ encode, decode, maxBytes, maxReason });
})();
