import type { CompileWorkbench } from "./useCompile";
import { compileBlockReason, compileBudgetAllowsWork, compileNeedsRetry, isCompileActive, isCompileBudgetStopped, stoppedWithDraft, type CompileRun } from "./compileTypes";
import { bindingProblem } from "./guideBinding";
import GuideMeter from "./GuideMeter";
import GuidePolicy from "./GuidePolicy";
import GuideResult from "./GuideResult";
import GuideFailures from "./GuideFailures";
import useGuidePolicy from "./useGuidePolicy";
import { runProgress } from "./guideProgress";
import { runRange } from "./guideRange";

interface Props {
  c: CompileWorkbench; run: CompileRun; project: string; visible: boolean;
  onChapter: () => void; onRead: () => void; onExport: () => void; onDetails: () => void; onModel: () => void;
}

export default function GuideRun({ c, run, project, visible, onChapter, onRead, onExport, onDetails, onModel }: Props) {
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

  const stoppedAfterLast = stoppedWithDraft(run);
  const resultFirst = !active && run.atoms > 0 && (finished || stoppedAfterLast || stopped || cancelled);
  const result = !active && hasResult && <GuideResult run={run} onChapter={onChapter} onRead={onRead} onExport={onExport}
    onDetails={onDetails} busy={!!c.busy} />;

  return <>
    {resultFirst && <>
      <div className="g-between"><h2>{title}</h2><span className="g-muted">物理页 {runRange(run)}</span></div>
      {result}
    </>}
    {showPolicy && !resultFirst && <>
      {policy ? <GuidePolicy run={run} policy={policy} /> :
        busy && <p role="status" className="g-muted">正在核对服务与用量记录…</p>}
      {problem && <p role="alert" className="g-error">{problem}</p>}
      {!problem && !busy && !run.budget && <p className="g-muted" role="status">正在读取原账本…</p>}
    </>}
    {!resultFirst && (active || resume || !showPolicy) && <section className="g-panel g-stack">
      <div className="g-between"><h2>{title}</h2><span className="g-muted">物理页 {runRange(run)}</span></div>
      <GuideMeter progress={runProgress(run)} active={active} />
      {active && <div className="g-between">
        <span className="g-muted">已保存 {run.atoms} 条草稿 · 已记录 {run.attempts} 次尝试</span>
        <button className="g-button" disabled={!!c.busy} onClick={() => void c.control("pause")}>暂停整理</button>
      </div>}
      {active && <p className="g-muted">请保持应用开启。暂停会保留已完成的内容，尚未结算的请求单独记账。</p>}
    </section>}
    {run.units_failed > 0 && <GuideFailures project={project} run={run} visible={visible}
      retry={!active && allowed && !run.error && run.bound_provider?.metered && run.stage === "finished" &&
        (run.status === "needs_review" || run.status === "queued") ? (unit,request) => void c.control("retry",{unit,request}) : undefined} />}
    {stopped ? <section role="alert" className="g-warn">
      <strong>{block}</strong>
      {run.error && <p>{run.error.message}</p>}
      {run.budget && run.budget.remaining_tokens > 0 && <p>停机时使用的是旧任务规则。账本仍有余额，已保存的草稿可以阅读和导出。</p>}
    </section> : stoppedAfterLast ? <details className="g-failure-detail"><summary>查看停止原因</summary>
      <p>{run.error?.code} · {run.error?.message}</p></details>
      : run.error && <p role="alert" className="g-warn">{run.error.message}</p>}
    {run.pending_ocr_pages > 0 && <p className="g-muted">本任务按建立时的资料版本统计待识别页。最新 OCR 进度请到「资料」查看。</p>}
    {!active && run.status === "queued" && run.stage === "finished" && <p className="g-muted" role="status">已排队 {run.units_total-run.units_confirmed-run.units_failed} 个片段，尚未发送。确认后只处理已排队的部分。</p>}
    {showPolicy && <>
      {resultFirst && (problem ? <p className="g-muted">重新排队前需要核对服务。{problem}</p> :
        busy ? <p role="status" className="g-muted">正在核对重试条件…</p> : policy && <p className="g-muted">{policy.model} · {policy.metered ? "输出长度由模型服务决定。" : "沿用已保存的服务设置。"}重新排队不发送，确认后才会调用服务，可能再次计费。</p>)}
      {block && (!resultFirst || !compileBudgetAllowsWork(run)) && (run.budget || resultFirst) && (!finished || retry) &&
        <p className="g-warn">{block}</p>}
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
    {!resultFirst && result}
  </>;
}
