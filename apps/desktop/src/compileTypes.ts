import type { CorpusPage } from "./corpusTypes";
import type { Failure } from "./workbenchTypes";

export interface CompilePageRange { start_page: number; end_page: number }
export interface CompileScope { schema_version: 1; sources: { source_id: string; page_ranges: CompilePageRange[] }[] }
export function parseCompileRanges(text: string, physicalPages: number): CompilePageRange[] {
  if (!text.trim()) throw new Error("请填写物理页范围。");
  const ranges = text.split(/[,，]/).map((part) => {
    const match = /^\s*(\d+)\s*(?:[-–]\s*(\d+)\s*)?$/.exec(part);
    if (!match) throw new Error("页范围请用 34-56 或 34-40, 45-56 的格式。");
    const start = Number(match[1]); const end = Number(match[2] ?? match[1]);
    if (!Number.isSafeInteger(start) || !Number.isSafeInteger(end) || start < 1 || start > end || end > physicalPages) throw new Error(`物理页须在 1–${physicalPages} 内，且起始页不能大于结束页。`);
    return { start_page: start, end_page: end };
  }).sort((a, b) => a.start_page - b.start_page || a.end_page - b.end_page);
  if (ranges.some((range, index) => index > 0 && range.start_page <= ranges[index - 1].end_page)) throw new Error("物理页范围不能重复或重叠。");
  return ranges;
}
export interface CompileSource { source_id: string; source_sha256: string; display_name: string; byte_length: number; physical_pages: number; scope_schema_version?: number | null; page_ranges?: CompilePageRange[] | null }
export interface CompileBudget { accounted_tokens: number; pending_reserved_tokens: number; remaining_tokens: number; model_attempts: number; stopped?: boolean }
export interface CompileRun {
  schema_version: number; run_id: string; status: string; stage: string; sources: CompileSource[];
  bound_provider?: { mode: string; service: string; model: string; metered?: boolean } | null;
  pause_revision?: number; has_recoverable_attempt?: boolean;
  blank_pages?: number; retryable_units?: number; dispositions?: number; rejected_candidates?: number;
  physical_pages: number; selected_pages: number; out_of_scope_pages: number; request_strategy_version: number;
  prepared_pages: number; unprepared_pages: number; failed_pages: number; units_total: number; units_confirmed: number; units_failed: number;
  pending_ocr_pages: number; unresolved_pages: number; concepts: number; atoms: number; evidence: number;
  attempts: number; ir_revision: number; knowledge_status: string; scientific_quality: string;
  budget: CompileBudget | null; error: Failure | null; created_at: string;
}
export type CompileKind = "concepts" | "atoms" | "evidence";
export type CompileControl = "pause" | "cancel" | "retry";
export interface CompileQuery { schema_version: number; run_id: string; kind: CompileKind; offset: number; limit: number; total: number; items: Record<string, unknown>[] }
export interface CompileEvidence { evidence: Record<string, unknown>; page: CorpusPage }
export const compileStatusLabel: Record<string, string> = {
  queued: "等待开始", preparing: "准备所选页面", running: "正在整理", paused: "已暂停", cancelled: "已取消",
  completed: "处理结束", completed_with_issues: "处理结束，仍有问题", needs_review: "等待复核", failed: "处理失败",
  budget_pending: "预算存在待核算用量", budget_exhausted: "预算不足", blocked: "等待解决问题",
  budget_stop: "用量超限，已停止", budget_stopped: "用量超限，已停止", ready: "处理结束，知识待核验",
  interrupted: "运行已中断，可检查并继续", succeeded: "处理结束，知识待核验",
};
/** The last request can stop after all fragments were attempted. Keep its
 * error and failure counters; they are independent of the readable draft. */
export function stoppedWithDraft(run: CompileRun) {
  return run.status === "failed" && run.error?.code === "COMPILE_UNIT_FAILURES" &&
    run.atoms > 0 && run.evidence > 0 && run.units_confirmed > 0 && run.units_failed > 0 &&
    run.unprepared_pages === 0 && run.units_total === run.units_confirmed + run.units_failed &&
    !run.has_recoverable_attempt;
}
export function draftStatusLabel(run: CompileRun) {
  if (stoppedWithDraft(run)) return "请求已停止 · 草稿可读";
  return compileStatusLabel[run.status] || "状态待确认";
}
export function isCompileActive(run: CompileRun | null) { return !!run && ["running", "preparing"].includes(run.status); }
export function compileNeedsRetry(run: CompileRun | null) { return run?.error != null; }
export function isCompileBudgetStopped(run: CompileRun) {
  return ["budget_stop", "budget_stopped"].includes(run.status) || run.error?.code === "COMPILE_BUDGET_STOP";
}
export function compileBudgetAllowsWork(run: CompileRun) {
  if (isCompileBudgetStopped(run)) return false;
  return !!run.budget && (run.bound_provider?.metered === true || run.has_recoverable_attempt === true || (!run.budget.stopped && run.budget.remaining_tokens > 0));
}
export function compileBlockReason(run: CompileRun) {
  if (isCompileBudgetStopped(run)) return "用量超限，任务已停机。已保存的内容仍可查看，不能恢复或重试。";
  if (run.status === "cancelled") return "任务已取消，不能恢复。";
  if (!run.bound_provider || !["live", "local_openai"].includes(run.bound_provider.mode)) return "无法确认桌面可用的原服务绑定。";
  if (!run.budget) return "原服务的权威余额尚不可读。";
  if (!compileBudgetAllowsWork(run)) return "原服务额度已用尽，本任务没有可恢复的预留请求。";
  if (compileNeedsRetry(run)) return "需先处理错误并显式重试。";
  if (run.has_recoverable_attempt) return "";
  if (["finished", "completed"].includes(run.stage) && run.unprepared_pages === 0 && run.units_total === run.units_confirmed + run.units_failed) {
    return run.retryable_units ? "未处理单元已清空，失败单元需要显式重试。" : "已无可调度单元。";
  }
  return "";
}
export function textField(row: Record<string, unknown>, name: string) { return typeof row[name] === "string" ? row[name] as string : ""; }
export function stringList(row: Record<string, unknown>, name: string) { return Array.isArray(row[name]) ? (row[name] as unknown[]).filter((value): value is string => typeof value === "string") : []; }
export function evidenceIds(row: Record<string, unknown>) {
  return Array.isArray(row.evidence_links) ? row.evidence_links.flatMap((value: unknown) => value && typeof value === "object" && typeof (value as Record<string, unknown>).evidence_id === "string" ? [(value as Record<string, string>).evidence_id] : []) : [];
}
