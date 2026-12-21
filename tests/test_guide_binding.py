import json
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MODULE = ROOT / "apps/desktop/src/guideBinding.ts"
_JS = """import {readFileSync} from "node:fs"; import {pathToFileURL} from "node:url";
const mod = await import(pathToFileURL(process.argv[1]).href);
const {fn, args} = JSON.parse(readFileSync(0, "utf8"));
try { process.stdout.write(JSON.stringify({ok: true, value: mod[fn](...args)})); }
catch (error) { process.stdout.write(JSON.stringify({ok: false, error: String(error?.message ?? error)})); }"""

RUN_ID = "run-1"
SERVICE = "service-a"
MODEL = "model-a"
SELECT_POLICY = "请先选择运行方式。"
RUN_MISMATCH = "运行方式与当前任务不匹配，请重新选择。"
SERVICE_MISMATCH = "运行方式与当前服务不一致，请重新选择。"
UNAVAILABLE = "当前运行方式暂不可用，请重新选择。"
LIVE_INVALID = "在线运行的推理强度、超时或输出上限不符合要求，请重新选择。"
LOCAL_INVALID = "本机服务的超时或输出上限不符合要求，请重新选择。"


def call(fn, *args):
    cmd = ["node", "--experimental-strip-types", "--input-type=module", "-e", _JS, str(MODULE)]
    data = json.dumps({"fn": fn, "args": list(args)}, ensure_ascii=False)
    proc = subprocess.run(cmd, cwd=ROOT, input=data, encoding="utf-8", capture_output=True, timeout=20)
    if proc.returncode:
        raise AssertionError(proc.stderr or proc.stdout)
    result = json.loads(proc.stdout)
    if not result["ok"]:
        raise AssertionError(result["error"])
    return result["value"]


def make_run(*, run_id=RUN_ID, **bound_overrides):
    bound = {"mode": "live", "service": SERVICE, "model": MODEL}
    bound.update(bound_overrides)
    return {"run_id": run_id, "bound_provider": bound}


def make_policy(**overrides):
    policy = {
        "run_id": RUN_ID,
        "mode": "live",
        "service": SERVICE,
        "model": MODEL,
        "reasoning_effort": "max",
        "timeout_ms": 300000,
        "output_tokens": 8192,
        "blocked": None,
    }
    policy.update(overrides)
    return policy


class GuideBindingTest(unittest.TestCase):
    def test_metered_requires_both_bindings_and_retains_live_reasoning(self):
        run = make_run(metered=True)
        policy = make_policy(metered=True, timeout_ms=0, output_tokens=0)
        self.assertEqual(call("bindingProblem", run, policy), "")
        self.assertTrue(call("bindingProblem", make_run(), policy))
        for change in ({"metered": False}, {"reasoning_effort": "none"}, {"output_tokens": 8192}, {"timeout_ms": 300000}):
            self.assertTrue(call("bindingProblem", run, {**policy, **change}))

    def test_policy_and_run_id_mismatch(self):
        self.assertEqual(call("bindingProblem", make_run(), None), SELECT_POLICY)
        for policy_run_id in ("", "run-2", None):
            with self.subTest(policy_run_id=policy_run_id):
                self.assertEqual(
                    call("bindingProblem", make_run(), make_policy(run_id=policy_run_id)),
                    RUN_MISMATCH,
                )
        self.assertEqual(
            call("bindingProblem", make_run(run_id="run-2"), make_policy()),
            RUN_MISMATCH,
        )

    def test_service_model_and_mode_mismatch(self):
        cases = [
            ("service", {"service": "service-b"}),
            ("model", {"model": "model-b"}),
            ("mode", {"mode": "local_openai"}),
            ("empty_service", {"service": ""}),
            ("empty_model", {"model": ""}),
            ("empty_mode", {"mode": ""}),
            ("missing_service", {"service": None}),
        ]
        for name, fields in cases:
            with self.subTest(target="policy", case=name):
                self.assertEqual(
                    call("bindingProblem", make_run(), make_policy(**fields)),
                    SERVICE_MISMATCH,
                )
            with self.subTest(target="bound", case=name):
                self.assertEqual(
                    call("bindingProblem", make_run(**fields), make_policy()),
                    SERVICE_MISMATCH,
                )

        self.assertEqual(
            call("bindingProblem", {"run_id": RUN_ID, "bound_provider": None}, make_policy()),
            SERVICE_MISMATCH,
        )
        self.assertEqual(
            call("bindingProblem", make_run(mode="remote"), make_policy(mode="remote")),
            UNAVAILABLE,
        )

    def test_live_requires_max_and_exact_limits(self):
        self.assertEqual(call("bindingProblem", make_run(), make_policy()), "")
        invalid_policies = [
            make_policy(reasoning_effort="high"),
            make_policy(reasoning_effort=None),
            make_policy(timeout_ms=299999),
            make_policy(timeout_ms=300001),
            make_policy(output_tokens=8191),
            make_policy(output_tokens=8193),
        ]
        missing_effort = make_policy()
        missing_effort.pop("reasoning_effort")
        invalid_policies.append(missing_effort)
        for policy in invalid_policies:
            with self.subTest(policy=policy):
                self.assertEqual(call("bindingProblem", make_run(), policy), LIVE_INVALID)

    def test_local_accepts_valid_limits_and_rejects_over_limit(self):
        local_run = make_run(mode="local_openai")
        for timeout_ms, output_tokens in ((1, 1), (120000, 4096), (300000, 8192)):
            with self.subTest(valid=(timeout_ms, output_tokens)):
                policy = make_policy(
                    mode="local_openai",
                    timeout_ms=timeout_ms,
                    output_tokens=output_tokens,
                )
                self.assertEqual(call("bindingProblem", local_run, policy), "")

        invalid_limits = [
            (300001, 8192),
            (300000, 8193),
            (300001, 8193),
            (0, 8192),
            (300000, 0),
            (300000.5, 8192),
            (300000, 8192.5),
            (None, 8192),
            (300000, None),
        ]
        for timeout_ms, output_tokens in invalid_limits:
            with self.subTest(timeout_ms=timeout_ms, output_tokens=output_tokens):
                policy = make_policy(
                    mode="local_openai",
                    timeout_ms=timeout_ms,
                    output_tokens=output_tokens,
                )
                self.assertEqual(call("bindingProblem", local_run, policy), LOCAL_INVALID)

    def test_blocked_prompt_and_unavailable_fallback(self):
        prompt = "预算保护已触发，请调整后重试。"
        for mode in ("live", "local_openai"):
            with self.subTest(mode=mode):
                policy = make_policy(mode=mode, blocked=prompt)
                self.assertEqual(call("bindingProblem", make_run(mode=mode), policy), prompt)

        policy = make_policy(timeout_ms=1, output_tokens=1, blocked=prompt)
        self.assertEqual(call("bindingProblem", make_run(), policy), prompt)
        for blocked in ("", "   "):
            with self.subTest(blocked=blocked):
                policy = make_policy(blocked=blocked)
                self.assertEqual(call("bindingProblem", make_run(), policy), UNAVAILABLE)
