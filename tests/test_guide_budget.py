import json
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MODULE = ROOT / "apps/desktop/src/compileTypes.ts"
_JS = """import {readFileSync} from "node:fs"; import {pathToFileURL} from "node:url";
const mod = await import(pathToFileURL(process.argv[1]).href);
const {fn, args} = JSON.parse(readFileSync(0, "utf8"));
try { process.stdout.write(JSON.stringify({ok: true, value: mod[fn](...args)})); }
catch (error) { process.stdout.write(JSON.stringify({ok: false, error: String(error?.message ?? error)})); }"""

STOP_REASON = "用量超限，任务已停机。已保存的内容仍可查看，不能恢复或重试。"
BUDGET_REASON = "原服务额度已用尽，本任务没有可恢复的预留请求。"

def call(fn, *args):
    cmd = ["node", "--experimental-strip-types", "--input-type=module", "-e", _JS, str(MODULE)]
    data = json.dumps({"fn": fn, "args": list(args)}, ensure_ascii=False)
    proc = subprocess.run(cmd, cwd=ROOT, input=data, encoding="utf-8", capture_output=True, timeout=20)
    if proc.returncode:
        raise AssertionError(proc.stderr or proc.stdout)
    return json.loads(proc.stdout)

def make_run(**changes):
    run = {
        "status": "running",
        "stage": "running",
        "bound_provider": {"mode": "live", "service": "svc", "model": "model"},
        "has_recoverable_attempt": False,
        "unprepared_pages": 1,
        "units_total": 1,
        "units_confirmed": 0,
        "units_failed": 0,
        "retryable_units": 0,
        "budget": {"accounted_tokens": 0, "pending_reserved_tokens": 0, "remaining_tokens": 100, "model_attempts": 0, "stopped": False},
        "error": None,
    }
    budget = changes.pop("budget", None)
    if budget is not None:
        run["budget"].update(budget)
    run.update(changes)
    return run

class GuideBudgetTest(unittest.TestCase):
    def assert_budget_blocked(self, run, expected=STOP_REASON):
        self.assertEqual(call("compileBudgetAllowsWork", run), {"ok": True, "value": False})
        self.assertEqual(call("compileBlockReason", run), {"ok": True, "value": expected})

    def test_budget_stop_statuses_block_with_balance_and_recoverable(self):
        for status in ("budget_stop", "budget_stopped"):
            with self.subTest(status=status):
                self.assert_budget_blocked(make_run(status=status, has_recoverable_attempt=True))

    def test_budget_stop_error_blocks_with_balance_and_recoverable(self):
        run = make_run(has_recoverable_attempt=True, error={"code": "COMPILE_BUDGET_STOP", "message": "预算超限"})
        self.assert_budget_blocked(run)

    def test_stopped_batch_is_not_a_whole_job_failure_when_the_draft_is_readable(self):
        run = make_run(status="failed", stage="extracting", units_total=157, units_failed=23,
                       units_confirmed=134, unprepared_pages=0, atoms=589, evidence=965,
                       error={"code":"COMPILE_UNIT_FAILURES","message":"five attempts"})
        self.assertTrue(call("stoppedWithDraft", run)["value"])
        self.assertEqual(call("draftStatusLabel", run)["value"], "请求已停止 · 草稿可读")
        self.assertTrue(call("compileNeedsRetry", run)["value"])
        for changed in ({"status":"cancelled"},{"status":"running"},{"units_confirmed":133},
                        {"unprepared_pages":1},{"atoms":0},{"evidence":0},
                        {"has_recoverable_attempt":True},{"error":{"code":"COMPILE_SERVICE_STOP"}}):
            self.assertFalse(call("stoppedWithDraft", {**run,**changed})["value"])

    def test_metered_uses_the_same_ledger_without_enforcing_legacy_balance(self):
        run = make_run(budget={"remaining_tokens": 0, "stopped": True})
        run["bound_provider"]["metered"] = True
        self.assertEqual(call("compileBudgetAllowsWork", run), {"ok": True, "value": True})
        self.assertEqual(call("compileBlockReason", run), {"ok": True, "value": ""})
        run["budget"] = None
        self.assertEqual(call("compileBudgetAllowsWork", run), {"ok": True, "value": False})

    def test_empty_balance_blocks(self):
        self.assert_budget_blocked(make_run(budget={"remaining_tokens": 0}), BUDGET_REASON)

    def test_recoverable_reservation_allows_work(self):
        run = make_run(has_recoverable_attempt=True, budget={"remaining_tokens": 0})
        self.assertEqual(call("compileBudgetAllowsWork", run), {"ok": True, "value": True})
        self.assertEqual(call("compileBlockReason", run), {"ok": True, "value": ""})

    def test_positive_balance_allows_work(self):
        run = make_run()
        self.assertEqual(call("compileBudgetAllowsWork", run), {"ok": True, "value": True})
        self.assertEqual(call("compileBlockReason", run), {"ok": True, "value": ""})

    def test_cancelled_remains_blocked(self):
        run = make_run(status="cancelled")
        self.assertEqual(call("compileBlockReason", run), {"ok": True, "value": "任务已取消，不能恢复。"})
