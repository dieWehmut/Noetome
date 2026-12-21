import type { CompileRun } from "./compileTypes";
import type { GuideBinding } from "./GuidePolicy.tsx";

const LIVE_TIMEOUT_MS = 300000;
const LIVE_OUTPUT_TOKENS = 8192;
const LOCAL_TIMEOUT_LIMIT_MS = 300000;
const LOCAL_OUTPUT_TOKEN_LIMIT = 8192;

export function bindingProblem(run: CompileRun, policy: GuideBinding | null): string {
  if (!policy) return "请先选择运行方式。";
  if (!policy.run_id || policy.run_id !== run.run_id) return "运行方式与当前任务不匹配，请重新选择。";
  const bound = run.bound_provider;
  if (!bound || !policy.mode || !policy.service || !policy.model || !bound.mode || !bound.service || !bound.model) {
    return "运行方式与当前服务不一致，请重新选择。";
  }
  if (policy.mode !== bound.mode || policy.service !== bound.service || policy.model !== bound.model) {
    return "运行方式与当前服务不一致，请重新选择。";
  }
  if (policy.mode !== "live" && policy.mode !== "local_openai") return "当前运行方式暂不可用，请重新选择。";
  if (policy.blocked !== null) {
    return typeof policy.blocked === "string" && policy.blocked.trim() ? policy.blocked : "当前运行方式暂不可用，请重新选择。";
  }
  if (policy.metered === true || bound.metered === true) {
    if (policy.metered !== true || bound.metered !== true ||
        policy.output_tokens !== 0 || policy.timeout_ms !== 0 ||
        (policy.mode === "live" && policy.reasoning_effort !== "max")) {
      return "用量记录方式与此任务不一致，请重新核对。";
    }
    return "";
  }
  if (policy.mode === "live") {
    const valid = policy.reasoning_effort === "max" && policy.timeout_ms === LIVE_TIMEOUT_MS && policy.output_tokens === LIVE_OUTPUT_TOKENS;
    return valid ? "" : "在线运行的推理强度、超时或输出上限不符合要求，请重新选择。";
  }
  const timeoutOk = Number.isSafeInteger(policy.timeout_ms) && policy.timeout_ms > 0 && policy.timeout_ms <= LOCAL_TIMEOUT_LIMIT_MS;
  const outputOk = Number.isSafeInteger(policy.output_tokens) && policy.output_tokens > 0 && policy.output_tokens <= LOCAL_OUTPUT_TOKEN_LIMIT;
  return timeoutOk && outputOk ? "" : "本机服务的超时或输出上限不符合要求，请重新选择。";
}
