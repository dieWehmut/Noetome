import { compileStatusLabel, isCompileBudgetStopped, type CompileRun } from "./compileTypes.ts";
import type { CorpusSource } from "./corpusTypes.ts";

export interface GuideProgress {
  label: string;
  done: number;
  total: number;
  unit: string;
  message: string;
}

function parseMessage(source: CorpusSource): string {
  const notes: string[] = [];
  if (source.needs_ocr_pages > 0) notes.push(`待OCR ${source.needs_ocr_pages}页`);
  if (source.blank_pages > 0) notes.push(`空白 ${source.blank_pages}页`);
  if (source.failed_pages > 0) notes.push(`失败 ${source.failed_pages}页`);
  if (source.review_pages > 0) notes.push(`待复核 ${source.review_pages}页`);
  return [parseStatus(source), ...notes].join("，");
}

function parseStatus(source: CorpusSource): string {
  switch (source.status) {
    case "acquiring": return "正在保存原件";
    case "queued": return "等待本地解析";
    case "running": return "正在本地解析";
    case "paused": return "解析已暂停";
    case "interrupted": return "解析已中断";
    case "needs_review": return "原文待复核";
    case "failed": return "解析失败";
    case "ready": return "解析完成，科学内容未核验";
    default: return "等待本地解析";
  }
}

export function parseProgress(source: CorpusSource): GuideProgress {
  return { label: "本地解析", done: source.processed_pages, total: source.page_count ?? 0, unit: "页", message: parseMessage(source) };
}

function runMessage(run: CompileRun, preparing: boolean): string {
  const notes: string[] = [];
  if (run.pending_ocr_pages > 0) notes.push(`待OCR ${run.pending_ocr_pages}页`);
  if ((run.blank_pages ?? 0) > 0) notes.push(`空白 ${run.blank_pages}页`);
  if (run.failed_pages > 0) notes.push(`失败 ${run.failed_pages}页`);
  if (run.units_failed > 0) notes.push(`失败片段 ${run.units_failed}`);
  if ((run.rejected_candidates ?? 0) > 0) notes.push(`驳回候选 ${run.rejected_candidates}`);
  if (!preparing && !notes.length && run.unresolved_pages > 0) notes.push(`待核对 ${run.unresolved_pages} 页`);
  const status = isCompileBudgetStopped(run) ? "用量超限，已停止" : compileStatusLabel[run.status] || "状态待确认";
  return [status, ...notes].join("，");
}

export function runProgress(run: CompileRun): GuideProgress {
  // The number of fragments can grow while the remaining pages are prepared.
  const preparing = run.status === "preparing" ||
    (run.prepared_pages < run.selected_pages && (run.units_total === 0 || /prepar/i.test(run.stage)));
  return preparing
    ? { label: "准备所选页", done: run.prepared_pages, total: run.selected_pages, unit: "页", message: runMessage(run, true) }
    : { label: "已确认片段", done: run.units_confirmed, total: run.units_total, unit: "片段", message: runMessage(run, false) };
}
