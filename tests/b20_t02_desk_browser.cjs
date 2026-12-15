// Optional local integration test. Run from the repository root with Playwright
// available to Node. The only HTML loaded is generated from the synthetic fixture.
const assert = require("node:assert/strict");
const { execFileSync } = require("node:child_process");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const { pathToFileURL } = require("node:url");
const { chromium } = require("playwright");

async function exercise(browser, file) {
  const page = await browser.newPage({ offline: true, acceptDownloads: true });
  page.setDefaultTimeout(6000);
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  page.on("console", msg => { if (msg.type() === "error") errors.push(msg.text()); });
  page.on("request", request => { if (request.url() !== file) errors.push("unexpected request"); });
  const el = id => page.locator("#" + id);
  const upload = buffer => el("file").setInputFiles({ name: "test.json", mimeType: "application/json", buffer });
  async function download() {
    const [file] = await Promise.all([page.waitForEvent("download"), el("export").click()]);
    return fs.readFile(await file.path());
  }

  await page.goto(file);
  assert.deepEqual(errors, []);
  assert.ok(await el("file").isHidden());
  assert.match(await el("record").innerText(), /A002/);
  await el("filter").selectOption("gaps");
  assert.equal(await page.locator("#list button").count(), 2);
  await el("next").click();
  assert.match(await el("record").innerText(), /A162/);
  assert.match(await el("evidence").innerText(), /勘误/);
  await el("decision").selectOption("reject");
  await el("export").click();
  assert.match(await el("feedback").innerText(), /理由/);

  const opinion = "合成意见 🧭\n第二行\t<&> e\u0301";
  await el("reason").fill(opinion);
  await el("filter").selectOption("unmapped");
  assert.match(await el("record").innerText(), /A003/);
  await el("reason").fill("暂不判断");
  const raw = await download();
  assert.deepEqual(JSON.parse(raw).rows.map(row => row.id), ["A003", "A162"]);
  await page.reload();
  await upload(raw);
  await page.waitForFunction(() => document.querySelector("#progress").textContent.includes("2 / 4"));
  await el("search").fill("A162");
  assert.equal(await el("reason").inputValue(), opinion);
  assert.deepEqual(await download(), raw);

  const invalid = JSON.parse(raw);
  invalid.rows[0].signed = true;
  for (const data of [Buffer.from(JSON.stringify(invalid)), Buffer.from([255]), Buffer.alloc(3145729)]) {
    await page.evaluate(() => { document.querySelector("#feedback").dataset.error = ""; });
    await upload(data);
    await page.waitForSelector('#feedback[data-error="true"]');
    assert.equal(await el("reason").inputValue(), opinion);
  }
  await el("reason").fill("新的输入");
  page.once("dialog", dialog => dialog.dismiss());
  await upload(raw);
  await page.waitForFunction(() => document.querySelector("#feedback").textContent.includes("取消导入"));
  assert.equal(await el("reason").inputValue(), "新的输入");

  // Slow down this one synthetic file read so that the next edit happens in flight.
  await page.evaluate(() => {
    const read = File.prototype.arrayBuffer;
    File.prototype.arrayBuffer = function () {
      File.prototype.arrayBuffer = read;
      return new Promise(resolve => { window.releaseRead = () => resolve(read.call(this)); });
    };
  });
  await upload(raw);
  await page.waitForFunction(() => typeof window.releaseRead === "function");
  assert.ok(await el("import").isDisabled());
  await el("reason").fill("读取期间的新意见");
  await page.evaluate(() => window.releaseRead());
  await page.waitForFunction(() => !document.querySelector("#import").disabled);
  assert.equal(await el("reason").inputValue(), "读取期间的新意见");
  for (const width of [1280, 768, 360, 320]) {
    await page.setViewportSize({ width, height: 800 });
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  }
  await el("opinion").click();
  assert.ok(await el("decision").evaluate(e => e === document.activeElement));
  await el("back").click();
  assert.ok(await el("search").evaluate(e => e === document.activeElement));
  assert.deepEqual(errors, []);
}

async function main() {
  const dir = await fs.mkdtemp(path.join(os.tmpdir(), "noetome-desk-"));
  const file = path.join(dir, "fixture.html");
  try {
    execFileSync(process.env.PYTHON || "python", ["-B", "-c", [
      "import sys, pathlib",
      "sys.path.insert(0, 'tests')",
      "from test_b20_t02_desk_data import _fixture",
      "from scripts.b20 import t02_desk, t02_desk_data",
      "desk = t02_desk_data.project(*_fixture())",
      "pathlib.Path(sys.argv[1]).write_bytes(t02_desk.render(desk))",
    ].join("\n"), file]);
    const browser = await chromium.launch({ channel: process.env.TEST_BROWSER || "chrome" });
    try {
      await exercise(browser, pathToFileURL(file).href);
      console.log("Synthetic offline review desk passed:", browser.version());
    } finally {
      await browser.close();
    }
  } finally {
    await fs.rm(file, { force: true });
    await fs.rmdir(dir);
  }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
