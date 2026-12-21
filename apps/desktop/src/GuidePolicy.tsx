import AppIcon from "./AppIcon";
import type { CompileRun } from "./compileTypes";
import { runRange } from "./guideRange";
export interface GuideBinding {
  run_id: string; mode: string; service: string; model: string; reasoning_effort: string | null;
  metered?: boolean; output_tokens: number; timeout_ms: number; blocked: string | null;
}
const textOr = (value: string | null | undefined, fallback: string) => value?.trim() || fallback;
const tokenText = (value: number | null | undefined) => value != null && Number.isFinite(value) ? `${value.toLocaleString("zh-CN")} Token` : "待确认";
const limitText = (value: number, unit: string, scale = 1) => Number.isFinite(value) && value > 0 ? `${(value / scale).toLocaleString("zh-CN")} ${unit}` : "待确认";
function modeLabel(mode: string): string {
  const value = mode.trim().toLowerCase();
  if (value === "local_openai" || value === "local") return "本机";
  if (value === "live" || value === "cloud") return "云端";
  return "待确认";
}
function dataScope(mode: string, indexed: boolean): string {
  const fields = indexed ? "选页原文分行、位置、请求编号和提示词" : "选页原文、定位信息、相关概念和提示词";
  return mode === "本机" ? `将把${fields}交给本机服务。` : `将把${fields}发送给上述云端服务。`;
}
export default function GuidePolicy({ run, policy }: { run: CompileRun; policy: GuideBinding }) {
  const mode = modeLabel(policy.mode);
  const files = (run.sources ?? []).map((source) => source.display_name.trim()).filter(Boolean).join("、") || "待确认";
  return (
    <section className="g-panel">
      <div className="g-stack">
        <div className="g-row"><AppIcon name="info" /><h2>发送前确认</h2><span className="g-tag">{mode}</span></div>
        <div className="g-row"><span className="g-label">文件</span><span className="g-path g-fill">{files}</span></div>
        <div className="g-row"><span className="g-label">选取物理页</span><span>{runRange(run) || "待确认"}</span></div>
        <dl className="g-facts">
          <div><dt>模型与服务</dt><dd>{textOr(policy.model, "待确认")}</dd><dd className="g-path">{textOr(policy.service, "待确认")}</dd></div>
          <div><dt>思考与输出</dt><dd>{policy.reasoning_effort === "max" ? "最高（max）" : policy.reasoning_effort === "none" ? "不启用推理" : textOr(policy.reasoning_effort, "未指定")}</dd>{policy.metered ? <dd>输出长度由模型服务决定</dd> : <dd>输出上限 {limitText(policy.output_tokens, "tokens")} · 超时 {limitText(policy.timeout_ms, "秒", 1000)}</dd>}</div>
          {policy.metered ? <div><dt>累计已用</dt><dd>{tokenText(run.budget?.accounted_tokens)}</dd></div> :
            <div><dt>剩余额度</dt><dd>{tokenText(run.budget?.remaining_tokens)}</dd></div>}
          <div><dt>未结算预留</dt><dd>{tokenText(run.budget?.pending_reserved_tokens)}</dd></div>
        </dl>
        <p className="g-muted">{dataScope(mode, run.request_strategy_version === 6)} {policy.metered ? "按实际用量记账，不设 Token 上限。处理整份资料可能产生较高费用，可随时暂停。" : "超限即停止。未结算的用量继续占用额度。"}</p>
      </div>
    </section>
  );
}
