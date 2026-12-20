import type { CompileRun } from "./compileTypes.ts";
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
  if (notes.length > 0) return notes.join("，");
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
  if (notes.length > 0) return notes.join("，");
  if (run.status === "queued") return "等待开始";
  if (run.status === "paused") return "已暂停";
  if (run.status === "cancelled") return "已取消";
  if (run.status === "failed") return "处理失败";
  if (run.status === "blocked") return "等待解决问题";
  if (run.status === "budget_exhausted") return "预算不足";
  if (run.status.startsWith("budget")) return "预算待处理";
  if (run.status === "interrupted") return "运行已中断";
  if (run.status === "needs_review") return "等待复核";
  if (preparing) return "准备所选页面";
  if (run.status === "completed_with_issues") return "处理结束，仍有问题待核验";
  if (["completed", "succeeded", "ready"].includes(run.status)) return "处理结束，科学质量未核验";
  return "处理中，科学质量未核验";
}

export function runProgress(run: CompileRun): GuideProgress {
  const hasRequestData = run.units_total > 0 || run.units_confirmed > 0 || run.units_failed > 0;
  const preparing = !hasRequestData && (run.status === "queued" || run.status === "preparing" || run.prepared_pages < run.selected_pages || /prepar/i.test(run.stage));
  return preparing
    ? { label: "准备所选页", done: run.prepared_pages, total: run.selected_pages, unit: "页", message: runMessage(run, true) }
    : { label: "请求处理", done: run.units_confirmed + run.units_failed, total: run.units_total, unit: "片段", message: runMessage(run, false) };
}
