import { parseCompileRanges } from "./compileTypes.ts";
import type { CompilePageRange, CompileRun, CompileScope } from "./compileTypes.ts";

const U32_MAX = 0xffffffff;

function validPages(pages: number): boolean {
  return Number.isSafeInteger(pages) && pages >= 1 && pages <= U32_MAX;
}

function formatRanges(ranges: readonly CompilePageRange[]): string {
  return [...ranges]
    .sort((a, b) => a.start_page - b.start_page || a.end_page - b.end_page)
    .map((range) => range.start_page === range.end_page
      ? `${range.start_page}`
      : `${range.start_page}–${range.end_page}`)
    .join("、");
}

export function guideScope(
  sourceId: string,
  physicalPages: number,
  input: string,
): { scope: CompileScope; pages: number; label: string } {
  if (typeof sourceId !== "string" || !sourceId.trim()) throw new Error("请选择已解析的资料。");
  if (!validPages(physicalPages)) throw new Error("还没有读到有效的 PDF 页数，请重新检查资料。");
  const ranges = parseCompileRanges(input, physicalPages);
  return {
    scope: { schema_version: 1, sources: [{ source_id: sourceId, page_ranges: ranges }] },
    pages: ranges.reduce((sum, range) => sum + range.end_page - range.start_page + 1, 0),
    label: formatRanges(ranges),
  };
}

export function defaultRange(pages: number): string {
  if (!validPages(pages)) return "";
  const end = Math.min(pages, 5);
  return end === 1 ? "1" : `1–${end}`;
}

export function runRange(run: CompileRun): string {
  const sources = run.sources ?? [];
  if (sources.length === 0) return "";
  const ranges = sources.length === 1 && sources[0].page_ranges;
  if (ranges && ranges.length) return formatRanges(ranges);
  const total = validPages(run.selected_pages) ? `已选 ${run.selected_pages} 页` : "选页范围待确认";
  return sources.length === 1 ? total : `${sources.length} 份资料，${total}`;
}
