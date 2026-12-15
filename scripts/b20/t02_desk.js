// Only the active page holds edits. Downloads contain sparse opinions, never the source text.
(() => {
  const $ = id => document.getElementById(id);
  const { items } = desk;
  const search = $("search"), filter = $("filter"), list = $("list");
  const decision = $("decision"), reason = $("reason"), file = $("file");
  const narrow = () => matchMedia("(max-width: 1020px)").matches;
  const order = new Map(items.map((item, index) => [item.id, index]));
  const firstGap = items.find(item => item.gap) || items[0];
  let current = firstGap, results = [], rows = new Map(), baseline = "[]", reading = false;

  const ordered = () => items.filter(item => rows.has(item.id)).map(item => rows.get(item.id));
  const snapshot = () => JSON.stringify(ordered());
  const changed = () => snapshot() !== baseline;

  function feedback(message, error = false) {
    $("feedback").textContent = message;
    $("feedback").dataset.error = String(error);
  }

  function matches(item) {
    const query = search.value.trim().toLowerCase();
    if (query && ![item.id, item.claim, item.original_claim || "", String(item.page)]
        .some(text => text.toLowerCase().includes(query))) return false;
    switch (filter.value) {
      case "gaps": return item.gap;
      case "unmapped": return !item.candidate_ids.length;
      case "todo": return !rows.has(item.id);
      case "edited": return rows.has(item.id);
      default: return true;
    }
  }

  function status(item) {
    const row = rows.get(item.id);
    const name = !row ? "未写" : row.decision ? "已写" : "待查";
    return "第 " + item.page + " 页 · " + name;
  }

  function counters() {
    $("progress").textContent = "已写 " + rows.size + " / " + items.length;
    $("count").textContent = reason.value.length + " / " + DraftCodec.maxReason;
  }

  function rebuildList() {
    const buttons = results.map(item => {
      const button = document.createElement("button");
      button.dataset.id = item.id;
      if (item === current) button.setAttribute("aria-current", "true");
      for (const [tag, value] of [["strong", item.id], ["small", status(item)], ["span", item.claim]]) {
        const element = document.createElement(tag);
        element.textContent = value;
        button.append(element);
      }
      button.addEventListener("click", () => display(item, true));
      return button;
    });
    list.replaceChildren(...buttons);
    $("result-count").textContent = "条目目录 · " + results.length + " 条";
    const active = list.querySelector("[aria-current]");
    if (active) {
      const delta = active.getBoundingClientRect().top - list.getBoundingClientRect().top;
      if (delta < 0 || delta + active.offsetHeight > list.clientHeight) list.scrollTop += delta;
    }
  }

  function display(preferred, reveal = false) {
    results = items.filter(matches);
    current = results.includes(preferred) ? preferred : results[0];
    if (reveal && narrow()) $("menu").open = false;
    if (narrow() && !reveal) $("menu").open = true;
    rebuildList();
    const index = results.indexOf(current);
    $("prev").disabled = index <= 0;
    $("next").disabled = index < 0 || index === results.length - 1;
    $("editor").disabled = $("opinion").disabled = !current;
    const row = current && rows.get(current.id);
    decision.value = row?.decision || "";
    reason.value = row?.reason || "";
    counters();
    if (current) {
      $("record").textContent = current.id + " · 第 " + current.page + " 页 · " +
        (current.gap ? "必要缺口" : current.classification === "critical" ? "关键" : "必要");
      showEvidence($("evidence"), desk, current);
    } else {
      $("record").textContent = "没有匹配的条目";
      $("evidence").textContent = "请更改筛选条件或清空搜索。";
    }
    if (reveal || (!narrow() && $("workspace").getBoundingClientRect().top < 0)) {
      $("workspace").scrollIntoView({ block: "start" });
      $("workspace").focus({ preventScroll: true });
    }
  }

  function step(direction) {
    if (!current) return;
    const index = order.get(current.id);
    const sequence = direction === 1 ? items : [...items].reverse();
    const target = sequence.find(item => direction * (order.get(item.id) - index) > 0 && matches(item));
    display(target || current, true);
  }

  function issue(row) {
    if (["reject", "accept_with_changes"].includes(row.decision) && !row.reason.trim()) {
      return "修订或拒绝须写理由。";
    }
    try {
      DraftCodec.encode(desk, [row]);
      return "";
    } catch {
      return "请检查理由中的特殊字符或长度。";
    }
  }

  function edit() {
    if (!current) return;
    const { id, item_sha256 } = current;
    const row = { id, item_sha256, decision: decision.value, reason: reason.value };
    if (row.decision || row.reason.trim()) rows.set(id, row);
    else rows.delete(id);
    // Keep this item in place until navigation, even when it no longer matches the filter.
    list.querySelector("[aria-current] small").textContent = status(current);
    counters();
    const error = rows.has(id) && issue(row);
    feedback(error || (changed() ? "修改只保存在此页，离开前请导出。" : "当前没有待导出的修改。"), !!error);
  }

  function download() {
    const draft = ordered();
    const bad = draft.find(row => issue(row));
    if (bad) {
      search.value = "";
      filter.value = "all";
      display(items[order.get(bad.id)], true);
      feedback(bad.id + " 未能导出。" + issue(bad), true);
      reason.focus();
      return;
    }
    try {
      const text = DraftCodec.encode(desk, draft);
      const url = URL.createObjectURL(new Blob([text], { type: "application/json" }));
      const link = document.createElement("a");
      link.href = url;
      link.download = "Noetome-未签意见-" + new Date().toISOString().replace(/[:.]/g, "-") + ".json";
      setTimeout(() => URL.revokeObjectURL(url), 30000);
      link.click();
      baseline = snapshot();
      feedback("已请求下载 " + draft.length + " 条未签意见。关闭前请确认文件已保存。");
    } catch {
      feedback("未能导出，请保留本页并检查浏览器下载权限。", true);
    }
  }

  async function readDraft() {
    const selected = file.files[0];
    file.value = "";
    if (!selected || reading) return;
    if (!selected.size || selected.size > DraftCodec.maxBytes) {
      feedback("草稿为空或超过 3 MiB。当前意见未变。", true);
      return;
    }
    const before = snapshot();
    reading = $("import").disabled = true;
    try {
      const bytes = new Uint8Array(await selected.arrayBuffer());
      const incoming = DraftCodec.decode(desk, bytes);
      if (snapshot() !== before) {
        feedback("读取期间有新的修改，已取消导入。", true);
        return;
      }
      if (before === JSON.stringify(incoming)) {
        baseline = before;
        feedback("导入文件与当前草稿相同。");
        return;
      }
      if ((rows.size || changed()) &&
          !confirm("要用文件中的 " + incoming.length + " 条意见替换当前 " + rows.size + " 条意见吗？")) {
        feedback("已取消导入，当前意见未变。");
        return;
      }
      rows = new Map(incoming.map(row => [row.id, row]));
      baseline = snapshot();
      filter.value = "all";
      search.value = "";
      display(items.find(item => item.gap && !rows.has(item.id)) || items.find(item => !rows.has(item.id)) || firstGap);
      feedback("已载入 " + rows.size + " 条未签意见。");
    } catch {
      feedback("无法导入。请使用本工作台导出的原始 JSON 文件。", true);
    } finally {
      reading = $("import").disabled = false;
    }
  }

  search.addEventListener("input", () => display());
  filter.addEventListener("change", () => display());
  decision.addEventListener("change", edit);
  reason.addEventListener("input", edit);
  reason.addEventListener("paste", event => {
    const text = event.clipboardData.getData("text/plain").replace(/\r\n?/g, "\n");
    if (reason.value.length - (reason.selectionEnd - reason.selectionStart) + text.length > DraftCodec.maxReason) {
      event.preventDefault();
      feedback("粘贴后会超过 2000 个字符，未粘贴。请缩短内容。", true);
    }
  });
  $("prev").addEventListener("click", () => step(-1));
  $("next").addEventListener("click", () => step(1));
  $("opinion").addEventListener("click", () => {
    $("inspector").scrollIntoView({ block: "start" });
    decision.focus({ preventScroll: true });
  });
  $("back").addEventListener("click", () => {
    $("menu").open = true;
    window.scrollTo(0, 0);
    search.focus({ preventScroll: true });
  });
  $("export").addEventListener("click", download);
  $("import").addEventListener("click", () => file.click());
  file.addEventListener("change", readDraft);
  window.addEventListener("beforeunload", event => {
    if (changed()) {
      event.preventDefault();
      event.returnValue = true;
    }
  });
  search.value = "";
  filter.value = "all";
  display(firstGap);
})();
