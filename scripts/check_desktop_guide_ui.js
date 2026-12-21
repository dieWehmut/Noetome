// Run with a fresh Playwright page against web:dev on 127.0.0.1:1421.
// All desktop operations are in-memory test doubles. No provider, PDF, key or Vault is used.
async (page) => {
  const checks = [], errors = [];
  page.on("pageerror", e => errors.push(e.message));
  const check = (condition, name) => {
    if (!condition) throw new Error(name);
    checks.push({ name, passed: true });
  };
  await page.context().addInitScript(() => {
    window.isTauri = true;
    const project = "C:\\synthetic\\demo";
    const name = "本机试题.pdf", id = "unit-source", runId = "test-saved-run";
    const choice = { source_id: id, display_name: name, content_sha256: "a".repeat(64), byte_length: 700, page_count: 9,
      created_at: "2026-01-01T15:00:00Z", status: "ready", text_pages: 9, processed_pages: 9, blank_pages: 0,
      needs_ocr_pages: 0, failed_pages: 0, review_pages: 0 };
    const bound = { service: "https://synthetic.invalid", mode: "live", model: "synthetic-fixture" };
    const limits = { timeout_ms: 300000, output_tokens: 8192, reasoning_effort: "max" };
    const budget = { stopped: false, remaining_tokens: 125000, accounted_tokens: 1500, pending_reserved_tokens: 150,
      model_attempts: 1, approved_total_tokens: 126650 };
    const file = "C:\\synthetic\\" + name;
    const claim = { atom_id: "a1", content: "长度为 50 米。", qualifiers: ["水平方向", "米", "不计坡度"],
      kind: "comparison_value", measurement: { value_status: "known", value: "50", unit: "米", conditions: ["水平方向"] },
      evidence_links: [{ evidence_id: "e1", relation: "supports" }] };
    const load = () => JSON.parse(sessionStorage.getItem("guide-test-run") || "null");
    const save = data => { sessionStorage.setItem("guide-test-run", JSON.stringify(data)); return data; };
    const mock = window.guideTest = { calls: [], locked: true, wrongPolicy: false, badEvidence: "", wrongReceipt: true,
      load, save, release: null };
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
      transformCallback: () => 1, unregisterCallback: () => {},
      invoke: async (cmd, args = {}) => {
        mock.calls.push({ cmd, args: structuredClone(args) });
        const run = load();
        if (["project_open", "project_create_in_parent"].includes(cmd))
          return { path: project, project_id: "p1", created_at: choice.created_at, schema_version: 1, state: "initialized" };
        if (cmd === "source_saved") return { project_id: "p1", sources: [] };
        if (cmd === "corpus_pick") return file;
        if (cmd === "pick_directory") return "C:\\synthetic";
        if (cmd === "corpus_preflight") return { status: mock.locked ? "password_required" : "ready", byte_length: 700,
          encrypted: mock.locked, password_required: mock.locked, page_count: 9, issues: [], outline: [], text_sample: [],
          limits: { max_file_bytes: null, max_pages: null, default_batch_pages: 5 } };
        if (cmd === "corpus_import") { sessionStorage.setItem("guide-import", "1"); return { ...choice, status: "queued" }; }
        if (cmd === "corpus_process") return choice;
        if (cmd === "corpus_list") return sessionStorage.getItem("guide-import") ? [choice] : [];
        if (cmd === "corpus_pages") return { source_id: id, pages: [], offset: 0, total: 9, limit: args.limit };
        if (cmd === "compile_list") return run ? [run] : [];
        if (cmd === "compile_status") return run;
        if (cmd === "compile_create") return save({
          schema_version: 1, run_id: runId, status: "queued", stage: "prepare", pause_revision: 0, ir_revision: 0,
          created_at: choice.created_at, sources: [{ source_id: id, source_sha256: choice.content_sha256, display_name: name,
            physical_pages: 9, page_ranges: args.scope.sources[0].page_ranges }], request_strategy_version: 6, physical_pages: 9,
          selected_pages: 2, prepared_pages: 0, unprepared_pages: 2, out_of_scope_pages: 7, blank_pages: 0, failed_pages: 0,
          unresolved_pages: 2, pending_ocr_pages: 0, units_total: 0, units_failed: 0, units_confirmed: 0, concepts: 0,
          evidence: 0, atoms: 0, attempts: 0, has_recoverable_attempt: false, bound_provider: bound, budget, error: null,
        });
        if (cmd === "compile_policy") return { ...bound, ...limits, ...(run.bound_provider.metered ? {metered:true,timeout_ms:0,output_tokens:0} : {}), run_id: runId, blocked: null,
          model: mock.wrongPolicy ? "a-different-model" : bound.model };
        if (cmd === "compile_control") {
          if (args.action === "retry:empty:latest" && run.bound_provider.metered) return save({...run,status:"queued",units_failed:0,failed_pages:0,retryable_units:0});
          if (args.action !== "pause") throw Error("unexpected control");
          const paused = save({ ...run, status: "paused", pause_revision: run.pause_revision + 1 });
          if (mock.release) { mock.release(paused); mock.release = null; }
          return paused;
        }
        if (cmd === "compile_run") {
          if (args.pauseRevision !== run.pause_revision) throw Error("wrong pause revision");
          if (run.pause_revision === 0) return new Promise(resolve => { mock.release = resolve; });
          return save({ ...run, status: "needs_review", stage: "finished", units_total: 2, units_confirmed: 2, ir_revision: 3,
            prepared_pages: 2, unprepared_pages: 0, unresolved_pages: 1, attempts: 2, atoms: 1, concepts: 1, evidence: 1 });
        }
        if (cmd === "compile_query" && args.kind === "failed_units") {
          return {schema_version:1,run_id:runId,kind:args.kind,limit:args.limit,offset:0,total:1,
            items:[{unit_id:"empty",request_id:"latest",source_id:id,page_number:5,codes:["COMPILE_NO_ATOMS"]}]};
        }
        if (cmd === "compile_query") {
          const items = args.kind === "atoms" && run?.atoms ? [claim] : [];
          return { schema_version: 1, run_id: args.runId, kind: args.kind, limit: args.limit, offset: args.offset, total: items.length, items };
        }
        if (cmd === "compile_evidence") {
          const page_number = mock.badEvidence === "range" ? 9 : 2;
          const quote = "50 米", text = "长" + quote;
          return { page: { source_id: id, page_number, text }, evidence: { source_id: id, source_sha256: mock.badEvidence === "source" ? "c".repeat(64) : choice.content_sha256,
            page_number, page_sha256: "e".repeat(64), evidence_id: mock.badEvidence === "id" ? "other" : args.evidenceId,
            quote, start_byte: mock.badEvidence === "utf8" ? 1 : 3, end_byte: new TextEncoder().encode(text).length } };
        }
        if (cmd === "compile_read_export" && mock.publishBusy) throw Error("文件仍被占用，未能发布笔记。请稍后重新导出，无需再次请求模型。");
        if (cmd === "compile_read_export") return { revision: mock.wrongReceipt ? 9 : run.ir_revision, raw_pdf_included: args.includeOriginal === true,
          run_id: runId, receipt: "b".repeat(64), path: args.parent + "\\" + args.name };
        if (cmd === "open_study_export") return null;
        if (cmd === "get_close_behavior") return "hide_to_tray";
        if (cmd === "task_kinds") return [];
        if (cmd.startsWith("plugin:")) return cmd.endsWith("|listen") ? 1 : false;
        throw Error("unhandled mock " + cmd);
      }
    };
  });
  const guide = page.locator(".guide");
  const btn = name => guide.getByRole("button", { name, exact: true });
  const calls = cmd => page.evaluate(target => window.guideTest.calls.filter(c => c.cmd === target).map(c => c.args), cmd);
  const update = patch => page.evaluate(value => Object.assign(window.guideTest, value) && true, patch);
  await page.goto("http://127.0.0.1:1421/");
  await btn("选择 PDF").click();
  await guide.getByText(/这份文件需要打开密码/).waitFor();
  check(await btn("创建并导入").count() === 0 && !(await calls("corpus_import")).length, "password required blocks import");
  await update({ locked: false }); await btn("换一份").click();
  await page.locator("#guide-project-directory").fill("C:\\synthetic");
  await page.locator("#guide-project-name").fill("demo"); await btn("创建并导入").click();
  const range = guide.getByLabel("需要整理的页码", { exact: true });
  await range.waitFor();
  check(await range.inputValue() === "1–5" && (await calls("corpus_import")).length === 1, "import once and default to five pages");
  for (const invalid of ["", "0", "1–10", "1,1", "7–5"]) {
    await range.fill(invalid); check(await btn("核对发送内容").isDisabled(), "invalid selection " + invalid);
  }
  await range.fill("2, 5"); await update({ wrongPolicy: true }); await btn("核对发送内容").click();
  await guide.getByRole("alert").filter({hasText:"不一致"}).waitFor();
  const created = await calls("compile_create");
  const ranges = created[0]?.scope?.sources[0]?.page_ranges;
  check(created.length === 1 && JSON.stringify(ranges) === JSON.stringify([{start_page:2,end_page:2},{start_page:5,end_page:5}]), "exact disjoint scope");
  check(await btn("确认发送并生成").isDisabled() && !(await calls("compile_run")).length, "policy mismatch sends nothing");
  await update({wrongPolicy:false}); await btn("重新核对").click();
  await btn("确认发送并生成").click(); await btn("暂停整理").click();
  await btn("确认继续整理").waitFor();
  check((await calls("compile_run")).length === 1 && (await calls("compile_control"))[0]?.action === "pause", "one explicit run then pause");
  await page.reload();
  await guide.locator(".g-item").click();
  await btn("确认继续整理").waitFor();
  check(!(await calls("compile_run")).length, "reopening a project never resumes implicitly");
  await btn("确认继续整理").click(); await btn("阅读草稿").click();
  check((await calls("compile_run"))[0].pauseRevision === 1, "explicit resume uses the saved revision");
  await guide.locator(".g-claim").waitFor();
  const body = await guide.locator(".g-claim").innerText();
  check(["50", "米", "水平方向", "不计坡度"].every(word => body.includes(word)), "units, conditions and exceptions remain visible");
  for (const code of ["id", "utf8", "range", "source"]) {
    await update({badEvidence:code}); await btn("查看原文").click();
    await guide.locator(".g-reading-side [role=alert]").waitFor();
    check(!(await guide.locator("mark").count()), "reject invalid evidence " + code);
    await page.keyboard.press("Escape");
  }
  await update({badEvidence:""}); await btn("查看原文").click();
  await guide.locator("mark").waitFor();
  check(await guide.locator("mark").textContent() === "50 米", "exact UTF-8 highlight");
  await page.keyboard.press("Escape");
  await btn("导出到 Obsidian").click(); await btn("选择文件夹").click(); await btn("生成新仓库").click();
  await guide.getByRole("alert").waitFor();
  check(!(await guide.locator("#guide-receipt-path").count()), "reject stale export receipt");
  check(await guide.getByRole("checkbox", {name:/附带原课件/}).count() === 0 &&
    (await calls("compile_read_export")).every(s => s.includeOriginal===false),"partial selection never offers or requests the whole PDF");
  const sends = (await calls("compile_run")).length;
  const outputName = await guide.locator("#guide-export-name").inputValue();
  await update({wrongReceipt:false, publishBusy:true}); await btn("生成新仓库").click();
  await guide.getByRole("alert").filter({hasText:"文件仍被占用"}).waitFor();
  check(!(await guide.locator("#guide-receipt-path").count()) &&
    await guide.locator("#guide-export-name").inputValue() === outputName, "a failed publish keeps the destination and grants no receipt");
  await update({publishBusy:false}); await btn("生成新仓库").click();
  await page.locator("#guide-receipt-path").waitFor();
  const saves = await calls("compile_read_export");
  check(saves.length === 3 && saves.every(s => s.revision === 3 && s.runId === "test-saved-run" && s.name === outputName),
    "exports use the visible snapshot");
  check(await guide.getByText(/管理仓库.*Manage vaults/).isVisible(), "show manual vault chooser for older Obsidian");
  await btn("选择本地仓库").click();
  await btn("跳转到笔记").click();
  const opened = await calls("open_study_export");
  check(opened.length === 2 && opened[0].action === "choose" && opened[1].action === "obsidian" &&
    opened.every(s => s.receipt === "b".repeat(64) && s.runId === "test-saved-run"), "only the active receipt may launch a reading target");
  check((await calls("compile_run")).length === sends, "publishing again and opening notes never send a model request");
  await btn("返回草稿").click(); await btn("返回任务").click(); await btn("返回工作台").click();
  await page.evaluate(() => {const m=window.guideTest; m.save({...m.load(),status:"budget_stop",units_confirmed:1,units_failed:1,error:{code:"COMPILE_BUDGET_STOP",message:"测试停机"}});});
  await page.reload(); await guide.locator(".g-item").click(); await btn("阅读草稿").waitFor();
  check(!(await btn("确认继续整理").count()) && !(await btn("重新排队失败片段").count()) && !(await calls("compile_run")).length,"overrun permits reading only");
  await guide.getByText(/查看未生成内容的片段/).click();
  await guide.getByText(/第 5 页.*模型未给出知识点/).waitFor();
  check(!(await calls("compile_run")).length, "missing claim points at exact page without a new request");
  await btn("查看处理明细").click();
  const main = page.locator("#main-content");
  const stoppedActions = ["恢复整理", "开始整理", "重试失败片段", "暂停整理", "取消任务"];
  await main.getByText(/COMPILE_BUDGET_STOP/).first().waitFor();
  for (const name of stoppedActions) {
    check(!(await main.getByRole("button", { name, exact:true }).count()), "stopped task has no action " + name);
  }
  check(!(await main.innerText()).includes("再选择“重试失败片段”") && !(await calls("compile_control")).length,
    "stop never offers a retry or a state change");
  await main.getByRole("button", { name:"在工作台打开", exact:true }).click();
  await btn("阅读草稿").waitFor();
  await btn("返回工作台").click();
  await update({locked:false}); await btn("选择 PDF").click();
  await btn("导入并解析").evaluate(button => { button.click(); button.click(); });
  await range.waitFor();
  const sameProject = await calls("corpus_import");
  check(sameProject.length === 1 && sameProject[0].project === "C:\\synthetic\\demo" &&
    !(await calls("project_create_in_parent")).length && !(await calls("compile_run")).length,
    "existing project rapid double click imports once without creating or sending");
  await page.evaluate(() => {
    const m=window.guideTest, prev=m.load();
    m.save({...prev,status:"needs_review",stage:"finished", error:null, failed_pages:1, retryable_units:1, units_failed:1,units_confirmed:1,units_total:2,
      attempts:2,unprepared_pages:0,bound_provider:{...prev.bound_provider,metered:true},
      budget:{...prev.budget,stopped:true,remaining_tokens:0}});
  });
  await page.reload(); await guide.locator(".g-item").click();
  await guide.getByText(/输出长度由模型服务决定/).waitFor();
  await guide.getByText(/查看未生成内容的片段/).click();
  await btn("单独排队").click();
  await guide.getByText(/已排队 1 个片段/).waitFor();
  const retry = await calls("compile_control");
  check(retry.length===1 && retry[0].action==="retry:empty:latest" && !(await calls("compile_run")).length,
    "selective queue binds exact failure and never sends");
  check(await btn("确认继续整理").isEnabled(), "new task can continue when old allowance is exhausted");
  await page.evaluate(() => {
    const m=window.guideTest, prev=m.load();
    m.save({...prev, sources:[{...prev.sources[0],page_ranges:[{start_page:1,end_page:9}]}],selected_pages:9,prepared_pages:9,
      out_of_scope_pages:0, units_total:1,units_failed:0,units_confirmed:1,status:"needs_review",stage:"finished"});
  });
  await page.reload();await guide.locator(".g-item").click();await btn("导出到 Obsidian").click();
  const withOriginal=guide.getByRole("checkbox",{name:/附带原课件/});
  check(!(await withOriginal.isChecked()),"original PDF requires explicit selection");
  await withOriginal.check();await update({wrongReceipt:false});await btn("选择文件夹").click();await btn("生成新仓库").click();
  await page.locator("#guide-receipt-path").waitFor();
  check((await calls("compile_read_export")).at(-1).includeOriginal===true && !(await calls("compile_run")).length,
    "attaching a complete source uses the local export only");
  await page.evaluate(() => {
    const m=window.guideTest, prev=m.load();
    m.save({...prev,status:"failed",stage:"extracting",units_total:6,units_confirmed:1,units_failed:5,
      retryable_units:5,unprepared_pages:0,error:{code:"COMPILE_UNIT_FAILURES",message:"连续五个没有候选"}});
  });
  await page.reload();await guide.locator(".g-item").click();
  await guide.getByText("请求已停止 · 草稿可读").waitFor();
  const actionRect=await btn("阅读草稿").boundingBox();
  check(!!actionRect && actionRect.y > 0 && actionRect.y+actionRect.height<800 &&
    !(await guide.getByText("发送前确认",{exact:true}).count()) && !(await btn("确认继续整理").count()),
    "drained batch failure keeps the readable result in the first viewport");
  await guide.getByText("查看停止原因").click();
  await guide.getByText(/COMPILE_UNIT_FAILURES/).waitFor();
  check(!(await calls("compile_run")).length && !(await calls("compile_control")).length,
    "last stop stays inspectable without resubmitting the completed queue");
  await page.evaluate(() => {
    const m=window.guideTest, run=m.load();
    m.save({...run,bound_provider:{...run.bound_provider,metered:false},request_strategy_version:1,
      budget:{...run.budget,stopped:true,remaining_tokens:0},has_recoverable_attempt:false});
  });
  await page.reload();await guide.locator(".g-item").click();
  await guide.getByText(/原服务额度已用尽/).first().waitFor();
  check(await btn("重新排队失败片段").isDisabled() && await btn("导出到 Obsidian").isDisabled() &&
    !(await guide.getByText(/无需重跑即可阅读和导出/).count()),
    "old quota explains a disabled retry and an unavailable export is not promised");
  check(errors.length === 0, "no browser exceptions");
  return {passed:checks.length,failed:0,checks};
}
