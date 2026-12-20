import json
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MODULE = ROOT / "apps/desktop/src/guideProgress.ts"
_JS = """import {readFileSync} from "node:fs"; import {pathToFileURL} from "node:url";
const mod = await import(pathToFileURL(process.argv[1]).href);
const {fn, args} = JSON.parse(readFileSync(0, "utf8"));
try { process.stdout.write(JSON.stringify({ok: true, value: mod[fn](...args)})); }
catch (error) { process.stdout.write(JSON.stringify({ok: false, error: String(error?.message ?? error)})); }"""

def call(fn, *args):
    cmd = ["node", "--experimental-strip-types", "--input-type=module", "-e", _JS, str(MODULE)]
    proc = subprocess.run(cmd, cwd=ROOT, input=json.dumps({"fn": fn, "args": list(args)}),
                          encoding="utf-8", capture_output=True, timeout=20)
    if proc.returncode:
        raise AssertionError(proc.stderr or proc.stdout)
    result = json.loads(proc.stdout)
    if not result["ok"]:
        raise AssertionError(result["error"])
    return result["value"]

class GuideProgressTest(unittest.TestCase):
    def test_parse_progress_counts_and_unknown_total(self):
        cases = [
            ({"processed_pages": 4, "page_count": 10, "blank_pages": 2, "status": "running"}, (4, 10, "页")),
            ({"processed_pages": 3, "page_count": None, "status": "running"}, (3, 0, "页")),
            ({"processed_pages": 2, "page_count": 8, "failed_pages": 2, "status": "failed"}, (2, 8, "页")),
        ]
        for source, expected in cases:
            with self.subTest(expected=expected):
                progress = call("parseProgress", source)
                self.assertEqual((progress["done"], progress["total"], progress["unit"]), expected)
                self.assertTrue(progress["message"])

    def test_pending_pages_do_not_get_called_missing_or_unverified_before_start(self):
        run = {"status": "queued", "stage": "preparing", "units_total": 0,
               "units_confirmed": 0, "units_failed": 0, "selected_pages": 3,
               "prepared_pages": 0, "unresolved_pages": 3}
        self.assertEqual(call("runProgress", run)["message"], "等待开始")
        run.update(status="running", prepared_pages=3, units_total=5)
        self.assertIn("待核对 3 页", call("runProgress", run)["message"])

    def test_partial_preparation_and_failed_fragments_do_not_inflate_success(self):
        run = {"status": "preparing", "prepared_pages": 4, "selected_pages": 10, "stage": "prepare",
               "units_total": 2, "units_confirmed": 0, "units_failed": 0}
        progress = call("runProgress", run)
        self.assertEqual((progress["done"], progress["total"], progress["unit"]), (4, 10, "页"))
        run.update(status="paused", stage="extract", prepared_pages=10, units_total=10, units_confirmed=7, units_failed=3)
        progress = call("runProgress", run)
        self.assertEqual((progress["done"], progress["total"], progress["label"]), (7, 10, "已确认片段"))
        self.assertIn("已暂停", progress["message"])
        self.assertIn("失败片段 3", progress["message"])
        run.update(status="failed")
        self.assertIn("处理失败", call("runProgress", run)["message"])
        run.update(status="budget_stop")
        self.assertIn("已停止", call("runProgress", run)["message"])

    def test_run_progress_counts_paused_and_unknown_total(self):
        cases = [
            ({"status": "preparing", "prepared_pages": 2, "selected_pages": 5,
              "units_total": 0, "units_confirmed": 0, "units_failed": 0, "stage": ""}, (2, 5, "页")),
            ({"status": "running", "units_total": 10, "units_confirmed": 6, "units_failed": 2,
              "prepared_pages": 0, "selected_pages": 0, "stage": ""}, (6, 10, "片段")),
            ({"status": "paused", "units_total": 10, "units_confirmed": 4, "units_failed": 0,
              "prepared_pages": 0, "selected_pages": 0, "stage": ""}, (4, 10, "片段")),
            ({"status": "running", "units_total": 0, "units_confirmed": 3, "units_failed": 1,
              "prepared_pages": 0, "selected_pages": 0, "stage": ""}, (3, 0, "片段")),
        ]
        for run, expected in cases:
            with self.subTest(expected=expected):
                progress = call("runProgress", run)
                self.assertEqual((progress["done"], progress["total"], progress["unit"]), expected)
                self.assertTrue(progress["message"])
