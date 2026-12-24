/* Exercise an explicit Obsidian binary in a new, offline, plugin-free profile.
 * No files in the supplied chapter are changed. The new root is kept for inspection. */
"use strict";
const fs = require("node:fs"),
  path = require("node:path"),
  crypto = require("node:crypto");
const assert = require("node:assert/strict"),
  net = require("node:net");
const { spawn } = require("node:child_process"),
  { once } = require("node:events");
const [exe, version, source, root, pw] = process.argv.slice(2);
const { chromium } = require(pw);
const pause = (ms) => new Promise((r) => setTimeout(r, ms));
const sha = (file) => crypto.createHash("sha256").update(fs.readFileSync(file)).digest("hex");
const json = (f, data) => fs.writeFileSync(f, JSON.stringify(data), { flag: "wx" });
const expected = ["主题笔记.md", "章节导读.md", "待核对.md", "编排对账.md", "来源索引.md", ".noetome-study.json"];
async function main() {
  assert.equal(process.platform, "win32");
  assert.equal(path.basename(exe).toLowerCase(), "obsidian.exe");
  for (const name of [source, root, exe, pw]) assert(path.isAbsolute(name));
  assert(!fs.existsSync(path.join(source, ".obsidian")));
  const info = JSON.parse(fs.readFileSync(path.join(source, ".noetome-study.json"), "utf8"));
  if (info.report.original) expected.push("课件原文.pdf");
  assert.deepEqual(fs.readdirSync(source).sort(), [...expected].sort());
  fs.mkdirSync(root);
  const profile = path.join(root, "profile"),
    vault = path.join(root, "vault");
  fs.mkdirSync(profile);
  fs.mkdirSync(vault);
  for (const name of expected) {
    const f = path.join(source, name),
      copy = path.join(vault, name);
    assert(fs.lstatSync(f).isFile());
    fs.copyFileSync(f, copy, fs.constants.COPYFILE_EXCL);
    assert.equal(sha(f), sha(copy));
  }
  const body = fs.readFileSync(path.join(vault, "主题笔记.md"), "utf8");
  const headings = body
    .split("\n")
    .filter((s) => s.startsWith("## "))
    .map((s) => s.slice(3));
  const required = expected
    .filter((n) => n.endsWith(".md"))
    .flatMap((n) => {
      const src = fs.readFileSync(path.join(vault, n), "utf8");
      return Array.from(src.matchAll(/\[\[([^\]|]+)(?:\|[^\]]*)?\]\]/g), (m) => ({ from: n, target: m[1] }));
    });
  fs.writeFileSync(path.join(vault, "独立公式测试.md"), "# 自编核对\n\n$S=\\pi r^2$\n\n$$\\frac{1}{2}=0.5$$\n", {
    flag: "wx",
  });
  json(path.join(profile, "obsidian.json"), {
    vaults: { [crypto.randomBytes(8).toString("hex")]: { path: vault, ts: Date.now(), open: true } },
    updateDisabled: true,
  });
  const server = net.createServer();
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const port = server.address().port;
  await new Promise((done) => server.close(done));
  const args = [
    "--user-data-dir=" + profile,
    "--remote-debugging-address=127.0.0.1",
    "--remote-debugging-port=" + port,
    "--disable-sync",
    "--disable-background-networking",
    "--disable-component-update",
    "--proxy-server=http://127.0.0.1:9",
    "--no-first-run",
    vault,
  ];
  const env = { ...process.env, APPDATA: profile, LOCALAPPDATA: profile };
  const child = spawn(exe, args, { windowsHide: true, stdio: "ignore", cwd: root, env });
  const gone = once(child, "exit");
  let browser, page;
  try {
    for (let i = 0; i < 160 && !browser; i++) {
      assert(child.exitCode === null);
      try {
        browser = await chromium.connectOverCDP("http://127.0.0.1:" + port, { timeout: 1200 });
      } catch {
        await pause(200);
      }
    }
    assert(browser, "no connection to isolated runtime");
    for (const context of browser.contexts()) await context.route(/^https?:\/\//, (route) => route.abort());
    for (let i = 0; i < 180 && !page; i++) {
      page = browser
        .contexts()
        .flatMap((c) => c.pages())
        .find((p) => p.url().startsWith("app://obsidian.md"));
      if (!page) await pause(160);
    }
    assert(page);
    await page.waitForFunction(() => globalThis.app?.workspace?.activeLeaf && app.metadataCache && app.vault);
    assert.equal(
      path.normalize(await page.evaluate(() => app.vault.adapter.basePath)).toLowerCase(),
      path.normalize(vault).toLowerCase(),
    );
    const ua = await page.evaluate(() => navigator.userAgent);
    assert(ua.toLowerCase().includes("obsidian/" + version));
    await page.waitForFunction(
      () => app.metadataCache.getFileCache(app.vault.getAbstractFileByPath("主题笔记.md"))?.headings?.length > 1,
    );
    await page.waitForFunction(
      (names) =>
        names.every(
          (name) => app.metadataCache.getFileCache(app.vault.getAbstractFileByPath(name))?.links?.length > 0,
        ),
      [...new Set(required.map((r) => r.from))],
    );
    await page.waitForFunction(() => !!app.metadataCache.getFirstLinkpathDest("主题笔记", "章节导读.md"));
    const checks = await page.evaluate(
      async ({ required, headings }) => {
        const get = (n) => app.vault.getAbstractFileByPath(n);
        const cache = (n) => app.metadataCache.getFileCache(get(n));
        const file = get("主题笔记.md");
        const actual = cache(file.path)
          .headings.filter((h) => h.level === 2)
          .map((h) => h.heading);
        const missing = [];
        for (const { from, target } of required) {
          const [name, anchor] = target.split("#");
          const destination = app.metadataCache.getFirstLinkpathDest(name, from);
          if (!destination || !cache(from)?.links?.some((l) => l.link === target)) {
            missing.push([target, !!destination, cache(from)?.links?.[0]?.link]);
            continue;
          }
          if (anchor?.startsWith("page=")) {
            if (destination.path !== "课件原文.pdf") missing.push(target);
          } else if (anchor && !cache(destination.path)?.headings?.some((h) => h.heading === anchor))
            missing.push(target);
        }
        const leaf = app.workspace.activeLeaf;
        await leaf.openFile(file);
        await leaf.setViewState({
          type: "markdown",
          state: { file: file.path, mode: "source", source: true },
          active: true,
        });
        return {
          missing,
          pluginCount: app.plugins.enabledPlugins.size,
          outline: JSON.stringify(actual) === JSON.stringify(headings),
        };
      },
      { required, headings },
    );
    assert.equal(checks.pluginCount, 0);
    assert(checks.outline);
    assert.deepEqual(checks.missing, []);
    await page.waitForFunction(() => app.workspace.activeLeaf.view.editor?.getValue().includes("## "));
    assert.equal(await page.evaluate(() => app.workspace.activeLeaf.view.editor.getValue()), body);
    await page.screenshot({ path: path.join(root, "editor.png"), scale: "css" });
    await page.evaluate(async () => {
      const leaf = app.workspace.activeLeaf;
      await leaf.setViewState({ type: "markdown", state: { file: "主题笔记.md", mode: "preview" }, active: true });
    });
    await page.waitForFunction(
      (h) => [...document.querySelectorAll(".markdown-preview-view h2")].some((n) => n.textContent.includes(h)),
      headings[0],
    );
    assert.equal(await page.locator(".markdown-preview-view").getByText("查看原文", { exact: true }).count(), 0);
    await page.screenshot({ path: path.join(root, "reading.png"), scale: "css" });
    // Ask Obsidian itself to follow every topic, checking the actual opened file.
    const opened = await page.evaluate(async (heads) => {
      let n = 0;
      for (const h of heads) {
        await app.workspace.openLinkText("主题笔记#" + h, "章节导读.md", false);
        if (app.workspace.getActiveFile()?.path === "主题笔记.md") n++;
      }
      return n;
    }, headings);
    assert.equal(opened, headings.length);
    await page.evaluate(async () => {
      const leaf = app.workspace.activeLeaf;
      await leaf.setViewState({
        type: "markdown",
        state: { file: "独立公式测试.md", mode: "preview" },
        active: true,
      });
    });
    await page.waitForFunction(
      () => document.querySelectorAll(".markdown-preview-view mjx-container").length >= 2,
    );
    assert.equal(await page.locator("mjx-merror").count(), 0);
    const pdfPages = required.map((x) => x.target).filter((t) => t.startsWith("课件原文.pdf#page="));
    assert.equal(pdfPages.length, info.report.original?.pages ?? 0);
    if (pdfPages.length) {
      assert(pdfPages.every((v, i) => v === "课件原文.pdf#page=" + (i + 1)));
      await page.evaluate(async () => app.workspace.openLinkText("课件原文.pdf#page=10", "来源索引.md", false));
      await page.waitForFunction(() => app.workspace.getActiveFile()?.path === "课件原文.pdf");
      await page.waitForFunction(() =>
        document.querySelector(
          '.pdf-viewer .page[data-page-number="10"],.pdf-viewer-container .page[data-page-number="10"]',
        ),
      );
    }
    for (const name of expected) assert.equal(sha(path.join(source, name)), sha(path.join(vault, name)));
    const result = {
      pass: true,
      version,
      pluginCount: checks.pluginCount,
      matchingSource: true,
      opened,
      links: required.length,
      pdfPages: pdfPages.length,
      formulas: 2,
    };
    json(path.join(root, "result.json"), result);
    console.log(JSON.stringify(result));
  } catch (e) {
    if (page) await page.screenshot({ path: path.join(root, "failure.png"), scale: "css" }).catch(() => {});
    throw e;
  } finally {
    if (browser) {
      try {
        await (await browser.newBrowserCDPSession()).send("Browser.close");
      } catch {}
      await browser.close().catch(() => {});
    }
    await Promise.race([gone, pause(2000)]);
    if (child.exitCode === null && child.signalCode === null) child.kill();
    await gone;
  }
}
main().catch((e) => {
  console.error(String(e.stack || e).slice(0, 760));
  process.exitCode = 1;
});
