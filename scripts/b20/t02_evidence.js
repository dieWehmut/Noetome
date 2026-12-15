// Only trusted static element names are used. All workbook and page content is text.
function showEvidence(root, desk, item) {
  const checks = {
    claim: "主张", conditions: "条件", units: "单位", symbols: "符号", details: "细节",
    support: "证据支持", localization: "定位", note_presence: "笔记呈现",
    accuracy: "准确性", evidence_support: "证据支持", claim_fidelity: "主张保真",
    conditions_fidelity: "条件保真", units_fidelity: "单位保真", symbols_fidelity: "符号保真",
    details_fidelity: "细节保真",
  };
  const roles = { supports: "支持", qualifies: "限定", refutes: "反证" };
  const failures = keys => keys.length ? keys.map(key => checks[key] || key).join("、") : "无";
  const encode = new TextEncoder();
  const decode = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });

  function node(tag, text = "", className = "") {
    const el = document.createElement(tag);
    el.className = className;
    el.textContent = text;
    return el;
  }

  function fields(entries) {
    const dl = node("dl");
    for (const [label, value] of entries) {
      const text = Array.isArray(value) ? value.join("、") : value;
      dl.append(node("dt", label), node("dd", text || "未列出"));
    }
    return dl;
  }

  function fold(label, ...children) {
    const details = node("details");
    details.append(node("summary", label), ...children);
    return details;
  }

  function passage(span, index) {
    const section = node("section", "", "passage");
    const { page, start, end, quote, relation, sha256 } = span;
    const role = relation ? roles[relation] + "引文" : "原文";
    section.append(node("p", role + " " + (index + 1) + " · 第 " + page +
      " 页 · UTF-8 字节 [" + start + ", " + end + ")", "meta"));
    const bytes = encode.encode(desk.pages[page]);
    if (end > bytes.length || decode.decode(bytes.subarray(start, end)) !== quote) {
      throw new Error("引文与原页不符。");
    }
    const source = node("p", "", "source");
    source.append(decode.decode(bytes.subarray(0, start)), node("mark", quote), decode.decode(bytes.subarray(end)));
    const detail = fold("查看第 " + page + " 页全文与定位", source, node("p", "引文 SHA-256　" + sha256, "meta"));
    detail.addEventListener("toggle", () => {
      if (!detail.open) return;
      const mark = source.querySelector("mark");
      source.scrollTop += mark.getBoundingClientRect().top - source.getBoundingClientRect().top - 32;
    });
    section.append(node("blockquote", quote, "quote"), detail);
    return section;
  }

  function candidate(cid, index) {
    const c = desk.candidates[cid];
    const box = node("article", "", "candidate");
    box.append(node("h4", "候选 " + (index + 1)), node("p", c.claim, "claim"));
    const facts = [["限定", c.qualifiers]];
    const m = c.measurement;
    if (m) facts.push(["测量值", m.value + " " + m.unit], ["测量条件", m.conditions]);
    facts.push(["自身未通过", failures(c.failed_checks)], ["指标未通过", failures(c.failed_metrics)]);
    box.append(fields(facts), ...c.evidence.map(passage), node("p", "候选 ID　" + cid, "meta"));
    return box;
  }

  const view = document.createDocumentFragment();
  view.append(node("h2", item.claim, "claim"));
  if (item.original_claim !== null) {
    view.append(node("h3", "勘误对照"),
      fields([["原主张", item.original_claim], ["勘误后", item.claim], ["理由", item.errata_reason]]));
  }
  view.append(fields([["条件", item.conditions], ["单位", item.units],
    ["例外", item.exceptions], ["未知项", item.unknowns]]));
  const verdict = item.covered ? "已覆盖" : "未覆盖";
  view.append(node("p", "历史 AI 评审 · " + verdict + "　自身未通过项 · " + failures(item.failed_checks),
    item.gap ? "warning" : "meta"));
  view.append(node("h3", "原文依据"), ...item.passages.map(passage));
  view.append(node("h3", "关联候选 · " + item.candidate_ids.length));
  if (!item.candidate_ids.length) {
    view.append(node("p", "历史评审未关联候选。请对照原页判断是否遗漏。", "warning"));
  } else {
    view.append(node("p", "引文角色沿用历史记录。请另行判断引文能否支持主张。", "meta"),
      ...item.candidate_ids.map(candidate));
  }
  const b = desk.binding;
  const handoff = fold("具名交接所需的来源与摘要", fields([
    ["条目", item.id], ["条目摘要", item.item_sha256], ["工作簿 ID", b.workbook_id],
    ["工作簿摘要", b.workbook_sha256], ["参考摘要", b.reference_sha256],
    ["勘误摘要", b.errata_sha256], ["追踪表摘要", b.trace_sha256], ["来源摘要", b.source_sha256],
  ]));
  handoff.className = "identity";
  view.append(handoff);
  root.replaceChildren(view);
}
