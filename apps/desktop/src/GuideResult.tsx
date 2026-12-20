import AppIcon from "./AppIcon";
import { compileStatusLabel, type CompileRun } from "./compileTypes";

export default function GuideResult({ run, onRead, onExport, onDetails, busy }: { run: CompileRun; onRead: () => void; onExport: () => void; onDetails: () => void; busy: boolean }) {
  const hasDrafts = run.atoms > 0;
  const rejected = run.rejected_candidates ?? 0;
  const missing = run.unresolved_pages ?? 0;
  const failedUnits = run.units_failed ?? 0;
  const partial = rejected > 0 || missing > 0 || failedUnits > 0;
  const noDraftReason = run.status === "cancelled" ? "任务已取消，没有生成草稿，暂不能阅读或导出。"
    : run.status === "failed" ? "任务结束时没有生成草稿，可先查看处理明细。"
    : partial ? "因存在驳回、缺页或失败片段，本次没有生成草稿，暂不能阅读或导出。"
    : "本次没有生成草稿，暂不能阅读或导出，可查看处理明细了解原因。";
  const exportReason = run.request_strategy_version < 2 || run.request_strategy_version > 6
    ? "当前任务暂不支持增强导出；如需指定原始导出位置，请使用高级任务。"
    : run.evidence === 0 ? "没有可定位证据，暂不能增强导出；如需指定原始导出位置，请使用高级任务。" : "";
  return (
    <section className="g-panel" aria-labelledby="guide-result-title" aria-busy={busy || undefined}>
      <div className="g-between">
        <h2 id="guide-result-title">整理结果</h2>
        <span className="g-tag">{compileStatusLabel[run.status] ?? "状态未知"}</span>
      </div>
      <div className="g-stack">
        {hasDrafts ? (
          <>
            <p className="g-muted">以下是实际生成的部分结果，不代表内容完整。</p>
            <div className="g-row" aria-label="结果统计">
              <span className="g-tag">{run.atoms} 条草稿</span>
              <span className="g-tag">{run.evidence} 条可定位证据</span>
              <span className="g-tag">{run.concepts} 个概念</span>
            </div>
          </>
        ) : (
          <p className="g-muted" id="guide-result-no-draft">{noDraftReason}</p>
        )}
        {rejected > 0 && <p className="g-warn">{rejected} 条候选被驳回，未纳入结果。</p>}
        {missing > 0 && <p className="g-warn">有 {missing} 页内容缺失，草稿可能不完整。</p>}
        {failedUnits > 0 && <p className="g-warn">{failedUnits} 个片段处理失败，相关内容可能缺失。</p>}
        <p className="g-warn">风险提示：仅核对原文位置，语义仍待核验。</p>
        {hasDrafts && exportReason && <p className="g-muted" id="guide-result-export-hint">{exportReason}</p>}
        <div className="g-actions">
          <button type="button" className="g-button g-primary" onClick={onRead} disabled={busy || !hasDrafts} aria-describedby={hasDrafts ? undefined : "guide-result-no-draft"}>
            <AppIcon name="book" /> 阅读草稿
          </button>
          <button type="button" className="g-button" onClick={onExport} disabled={busy || !hasDrafts || !!exportReason} aria-describedby={!hasDrafts ? "guide-result-no-draft" : exportReason ? "guide-result-export-hint" : undefined}>
            <AppIcon name="arrow" /> 导出到 Obsidian
          </button>
          <button type="button" className="g-button" onClick={onDetails} disabled={busy}>
            <AppIcon name="info" /> 查看处理明细
          </button>
        </div>
        {busy && <p className="g-muted" role="status">正在处理，请稍候。</p>}
      </div>
    </section>
  );
}
