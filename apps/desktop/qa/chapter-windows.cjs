/* Windows-only: fresh application data, an explicit trusted test entry and local WebView2. */
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs"),
  path = require("node:path"),
  net = require("node:net"),
  crypto = require("node:crypto");
const { spawn } = require("node:child_process");
const { once } = require("node:events");
const [exe, entry, evidence, pw, comparison, attached] = process.argv.slice(2);
const { chromium } = require(pw);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const hash = (file) => crypto.createHash("sha256").update(fs.readFileSync(file)).digest("hex");
const root = path.resolve(evidence);
fs.mkdirSync(root);
const data = path.join(root, "data");
const exportsRoot = path.join(root, "exports");
fs.mkdirSync(exportsRoot);
const checks = [];
async function port() {
  const server = net.createServer();
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const n = server.address().port;
  await new Promise((r) => server.close(r));
  return n;
}
async function withApp(label, run) {
  const n = await port();
  const env = {
    ...process.env,
    NOETOME_DESKTOP_DATA_ROOT: data,
    WEBVIEW2_USER_DATA_FOLDER: path.join(data, "webview"),
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:
      "--remote-debugging-address=127.0.0.1 --remote-debugging-port=" + n + " --disable-background-networking",
  };
  for (const k of Object.keys(env))
    if (k.startsWith("NOETOME_") && k !== "NOETOME_DESKTOP_DATA_ROOT") delete env[k];
  const child = spawn(exe, ["--chapter", entry], { cwd: root, windowsHide: true, stdio: "ignore", env });
  const gone = once(child, "exit");
  let browser, page;
  try {
    for (let i = 0; i < 150 && !browser; i++) {
      if (child.exitCode !== null) throw Error("Application exited before WebView creation: " + child.exitCode);
      try {
        browser = await chromium.connectOverCDP("http://127.0.0.1:" + n, { timeout: 1200 });
      } catch {
        await sleep(200);
      }
    }
    assert(browser);
    for (let i = 0; i < 100 && !page; i++) {
      page = browser
        .contexts()
        .flatMap((c) => c.pages())
        .find((p) => p.url().includes("tauri.localhost"));
      if (!page) await sleep(150);
    }
    assert(page, "no local app page");
    const errors = [];
    page.on("pageerror", (x) => errors.push(String(x)));
    page.setDefaultTimeout(60000);
    await page.locator(".chapter").waitFor();
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(350);
    await run(page);
    assert.deepEqual(errors, []);
    checks.push(label);
  } catch (e) {
    if (page) {
      await page.screenshot({ path: path.join(root, label + "-failure.png") }).catch(() => {});
      const message = await page
        .locator("[role=alert]")
        .allTextContents()
        .catch(() => []);
      console.error("alert", message.join(" | ").slice(0, 180));
    }
    throw e;
  } finally {
    if (browser) await browser.close().catch(() => {});
    if (child.exitCode === null && child.signalCode === null) child.kill();
    await gone;
    await sleep(700);
  }
}
async function main() {
  assert(process.platform === "win32" && path.isAbsolute(entry));
  const spec = JSON.parse(fs.readFileSync(entry, "utf8"));
  const original = fs.readFileSync(path.join(spec.vault, "主题笔记.md"), "utf8");
  const paragraphs = original.split(/\r?\n/).filter((l) => l && !l.startsWith("#"));
  const headings = original
    .split(/\r?\n/)
    .filter((l) => l.startsWith("## "))
    .map((l) => l.slice(3));
  const term = "首尾相连";
  const target = paragraphs.findIndex((p) => p.includes(term));
  assert(target >= 0);
  const shot = (p, name) => p.screenshot({ path: path.join(root, name + ".png"), scale: "css" });
  await withApp("reading", async (p) => {
    const book = p.locator(".chapter");
    const btn = (name) => book.getByRole("button", { name, exact: true });
    assert.deepEqual(await book.locator("[data-line]").allTextContents(), paragraphs);
    assert.deepEqual(await book.locator("article h2").allTextContents(), headings);
    await shot(p, "chapter");
    const search = book.getByRole("searchbox", { name: "搜索主题和正文" });
    await search.fill("不存在的词组αβγ");
    await book.getByText("没有找到相关段落。").waitFor();
    await search.fill(term);
    await book.locator(".ch-nav button").first().click();
    const line = book.locator('[data-line="' + target + '"]');
    assert((await line.locator("mark").count()) > 0);
    await line.click();
    await book.locator(".g-page-text mark").waitFor();
    const options = book.locator("#ch-evidence option");
    const count = await options.count();
    assert(count > 1);
    for (let i = 0; i < count; i++) {
      if (i) await book.locator("#ch-evidence").selectOption(String(i));
      await book.locator(".g-page-text mark").waitFor();
      if ((await book.locator(".g-page-text mark").textContent()).replace(/\s/g, "").includes(term)) break;
    }
    assert((await book.locator(".g-page-text mark").textContent()).replace(/\s/g, "").includes(term));
    await shot(p, "source");
    await btn("关闭查证").click();
    await search.fill("");
    await btn(
      "待核对 " + JSON.parse(fs.readFileSync(path.join(spec.vault, ".noetome-study.json"), "utf8")).report.pending,
    ).click();
    const issues = book.getByRole("searchbox", { name: "搜索待核对项" });
    await issues.fill("同时存在反证");
    await book.getByRole("button", { name: "查证此项" }).first().click();
    await book.locator(".g-page-text mark").waitFor();
    const refutations = book.locator("#ch-evidence option").filter({ hasText: "反证" });
    const refId = await refutations.first().getAttribute("value");
    await book.locator("#ch-evidence").selectOption(refId);
    await book.locator(".g-page-text mark").waitFor();
    assert((await book.locator(".g-page-text mark").innerText()).length > 0);
    await shot(p, "refutation");
    await btn("关闭查证").click();
    await issues.fill("未形成独立要点");
    assert((await book.locator(".ch-issues section").count()) > 0);
    await btn("阅读正文").click();
    await btn("复验").click();
    await book.getByText("已从项目重新核对正文、来源和去向。").waitFor();
    await book.locator(".ch-nav button").nth(5).click();
    await p.waitForTimeout(450);
    await shot(p, "saved");
    checks.push({ paragraphs: paragraphs.length, headings: headings.length, citations: count });
  });
  await withApp("reopen", async (p) => {
    const book = p.locator(".chapter");
    assert((await book.locator('.ch-nav button[aria-current="location"]').innerText()).includes(headings[5]));
    await p.setViewportSize({ width: 760, height: 670 });
    await p.waitForTimeout(300);
    assert(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    await shot(p, "narrow");
    await p.setViewportSize({ width: 1300, height: 850 });
    for (const [name, reference, include] of [
      ["notes", comparison, false],
      ["with-original", attached, true],
    ]) {
      const btn = (label) => book.getByRole("button", { name: label, exact: true });
      await btn("导出主题笔记").click();
      await book.locator("#ch-parent").fill(exportsRoot);
      await book.locator("#ch-name").fill(name);
      const box = book.locator("input[type=checkbox]");
      assert(!(await box.isChecked()));
      if (include) await box.check();
      await btn("生成新仓库").click();
      await book
        .getByText("学习笔记已生成", { exact: true })
        .or(book.getByRole("alert"))
        .waitFor({ timeout: 120000 });
      assert.equal(await book.getByRole("alert").count(), 0);
      const out = path.join(exportsRoot, name);
      assert.deepEqual(fs.readdirSync(out).sort(), fs.readdirSync(reference).sort());
      for (const file of fs.readdirSync(out))
        assert.equal(hash(path.join(out, file)), hash(path.join(reference, file)), file);
      checks.push({ export: name, files: fs.readdirSync(out).length });
      await btn("返回阅读").click();
    }
  });
  console.log(JSON.stringify({ passed: true, checks }));
}
main().catch((e) => {
  console.error(String(e.stack || e).slice(0, 850));
  process.exitCode = 1;
});
