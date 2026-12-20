import type { CompileWorkbench } from "./useCompile";
import { compileBlockReason, compileBudgetAllowsWork, compileNeedsRetry, isCompileActive, isCompileBudgetStopped, type CompileRun } from "./compileTypes";
import { bindingProblem } from "./guideBinding";
import GuideMeter from "./GuideMeter";
import GuidePolicy from "./GuidePolicy";
import GuideResult from "./GuideResult";
import useGuidePolicy from "./useGuidePolicy";
import { runProgress } from "./guideProgress";
import { runRange } from "./guideRange";

interface Props {
  c: CompileWorkbench; run: CompileRun; project: string; visible: boolean;
  onRead: () => void; onExport: () => void; onDetails: () => void; onModel: () => void;
}

export default function GuideRun({ c, run, project, visible, onRead, onExport, onDetails, onModel }: Props) {
  const active = isCompileActive(run) || c.runningIds.includes(run.run_id);
  const cancelled = run.status === "cancelled";
  const stopped = isCompileBudgetStopped(run);
  const finished = ["finished", "completed"].includes(run.stage) && run.unprepared_pages === 0 &&
    run.units_total === run.units_confirmed + run.units_failed && !run.has_recoverable_attempt;
  const retry = compileNeedsRetry(run) || (run.retryable_units ?? 0) > 0;
  const showPolicy = !active && !cancelled && !stopped && (!finished || retry);
  const { policy, error, busy, reload } = useGuidePolicy(project, run.run_id, visible && showPolicy);
  const problem = error || (policy ? bindingProblem(run, policy) : "");
  const allowed = !!policy && !problem && !busy && !c.busy && c.selected?.run_id === run.run_id;
  const block = compileBlockReason(run);
  const resume = run.status === "paused" || run.status === "interrupted" || run.attempts > 0;
  const title = run.sources[0]?.display_name ?? "整理任务";
  const hasResult = finished || cancelled || stopped || run.units_failed > 0 || run.atoms > 0;

  return <>
    {!active && showPolicy && <>
      {policy ? <GuidePolicy run={run} policy={policy} /> :
        busy && <p role="status" className="g-muted">正在核对服务与余额…</p>}
      {problem && <p role="alert" className="g-error">{problem}</p>}
      {!problem && !busy && !run.budget && <p className="g-muted" role="status">等待原账本返回余额…</p>}
    </>}
    {(active || resume || !showPolicy) && <section className="g-panel g-stack">
      <div className="g-between"><h2>{title}</h2><span className="g-muted">物理页 {runRange(run)}</span></div>
      <GuideMeter progress={runProgress(run)} active={active} />
      {active && <div className="g-between">
        <span className="g-muted">已保存 {run.atoms} 条草稿 · 已记录 {run.attempts} 次尝试</span>
        <button className="g-button" disabled={!!c.busy} onClick={() => void c.control("pause")}>暂停整理</button>
      </div>}
      {active && <p className="g-muted">请保持应用开启。暂停会保留已完成的内容，未结算请求仍占用预留额度。</p>}
    </section>}
    {stopped && <p role="alert" className="g-error">{block}</p>}
    {run.error && <p className="g-warn">{run.error.message}</p>}
    {showPolicy && <>
      {block && run.budget && (!finished || retry) && <p className="g-warn">{block}</p>}
      <div className="g-actions">
        {!finished && !compileNeedsRetry(run) &&
          <button className="g-button g-primary" disabled={!allowed || !!block}
            onClick={() => void c.start(run.run_id)}>{resume ? "确认继续整理" : "确认发送并生成"}</button>}
        {retry && <button className="g-button" disabled={!allowed || !compileBudgetAllowsWork(run)}
          onClick={() => void c.control("retry")}>重新排队失败片段</button>}
        {run.status === "queued" && <button className="g-button" disabled={!!c.busy}
          onClick={() => void c.control("pause")}>稍后继续</button>}
        <button className="g-link" onClick={onModel}>模型与预算</button>
        <button className="g-link" disabled={busy || !!c.busy} onClick={() => { reload(); void c.refresh(); }}>重新核对</button>
      </div>
    </>}
    {c.error && <p className="g-error" role="alert">{c.error}</p>}
    {!active && hasResult && <GuideResult run={run} onRead={onRead} onExport={onExport}
      onDetails={onDetails} busy={!!c.busy} />}
  </>;
}
