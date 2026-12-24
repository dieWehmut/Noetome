import AppIcon from "./AppIcon";
import { draftStatusLabel, stoppedWithDraft, type CompileRun } from "./compileTypes";

export default function GuideResult({ run, onChapter, onRead, onExport, onDetails, busy }: { run: CompileRun; onChapter: () => void; onRead: () => void; onExport: () => void; onDetails: () => void; busy: boolean }) {
  const hasDrafts = run.atoms > 0;
  const canChapter = hasDrafts && run.evidence > 0 && run.unprepared_pages === 0 &&
    run.request_strategy_version === 6 && ["needs_review","completed","failed"].includes(run.status);
  const rejected = run.rejected_candidates ?? 0;
  const flagged = run.unresolved_pages ?? 0;
  const failedUnits = run.units_failed ?? 0;
  const partial = rejected > 0 || flagged > 0 || failedUnits > 0;
  const noDraftReason = run.status === "cancelled" ? "任务已取消，没有生成草稿，暂不能阅读或导出。"
    : run.status === "failed" ? "任务结束时没有生成草稿，可先查看处理明细。"
    : partial ? "没有可阅读的草稿，请查看下方提示和处理明细。"
    : "本次没有生成草稿，暂不能阅读或导出，可查看处理明细了解原因。";
  const exportReason = run.request_strategy_version < 2 || run.request_strategy_version > 6
    ? "当前任务暂不支持增强导出；如需指定原始导出位置，请使用高级任务。"
    : run.evidence === 0 ? "没有可定位证据，暂不能增强导出；如需指定原始导出位置，请使用高级任务。" : "";
  return (
    <section className="g-panel" aria-labelledby="guide-result-title" aria-busy={busy || undefined}>
      <div className="g-between">
        <h2 id="guide-result-title">整理结果</h2>
        <span className="g-tag">{draftStatusLabel(run)}</span>
      </div>
      <div className="g-stack">
        {hasDrafts ? (
          <>
            <p className="g-muted">AI 草稿仅核对了引文位置，请对照原文确认含义与完整性。</p>
            {stoppedWithDraft(run) && <p role="status">全部 {run.units_total} 个片段均已尝试，{run.units_confirmed} 个生成了草稿。最后连续 5 个片段没有可用要点，系统已停止发送。{exportReason ? "仍可查看已保存的草稿。" : "无需重跑即可阅读和导出。"}</p>}
            <div className="g-row" aria-label="结果统计">
              <span className="g-tag">{run.atoms} 条草稿</span>
              <span className="g-tag">{run.evidence} 条可定位证据</span>
              <span className="g-tag">{run.concepts} 个概念</span>
            </div>
          </>
        ) : (
          <p className="g-muted" id="guide-result-no-draft">{noDraftReason}</p>
        )}
        {partial && <div className="g-warn">
          {flagged > 0 && <p>有 {flagged} 页仍需核对，请留意版式、图表或未处理的内容。</p>}
          {rejected > 0 && <p>{rejected} 条候选被驳回，未纳入结果。</p>}
          {failedUnits > 0 && <p>{failedUnits} 个片段未生成可用要点，相关内容可能缺失。</p>}
        </div>}
        {hasDrafts && exportReason && <p className="g-muted" id="guide-result-export-hint">{exportReason}</p>}
        <div className="g-actions">
          {canChapter&&<button type="button" className="g-button g-primary" onClick={onChapter} disabled={busy}>
            <AppIcon name="book" /> 阅读学习笔记
          </button>}
          <button type="button" className={canChapter?"g-button":"g-button g-primary"} onClick={onRead} disabled={busy || !hasDrafts} aria-describedby={hasDrafts ? undefined : "guide-result-no-draft"}>
            <AppIcon name="book" /> 阅读草稿
          </button>
          <button type="button" className="g-button" onClick={onExport} disabled={busy || !hasDrafts || !!exportReason} aria-describedby={!hasDrafts ? "guide-result-no-draft" : exportReason ? "guide-result-export-hint" : undefined}>
            <AppIcon name="arrow" /> 导出到 Obsidian
          </button>
          <button type="button" className="g-button" onClick={onDetails} disabled={busy}>
            <AppIcon name="info" /> 查看处理明细
          </button>
        </div>
        {canChapter&&<p className="g-muted">学习笔记在本机按主题摘编。阅读草稿与导出到 Obsidian 保留逐条候选格式。</p>}
        {busy && <p className="g-muted" role="status">正在处理，请稍候。</p>}
      </div>
    </section>
  );
}
