import type { CorpusSource } from "./corpusTypes.ts";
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

// Reuse an explicit selection, never an old request or model response.
export function copyRunScope(run: CompileRun, available: CorpusSource[]): CompileScope | null {
  const sources: CompileScope["sources"] = [];
  let selected = 0;
  let physical = 0;
  for (const old of run.sources) {
    const matches = available.filter(s => s.source_id === old.source_id);
    const now = matches[0];
    if (!old.source_id || matches.length !== 1 || sources.some(s => s.source_id === old.source_id) ||
        !/^[a-f0-9]{64}$/.test(old.source_sha256) || old.source_sha256 !== now.content_sha256 ||
        old.physical_pages !== now.page_count || !validPages(old.physical_pages) ||
        !["ready","needs_review"].includes(now.status)) return null;
    const ranges = old.page_ranges ?? (old.scope_schema_version == null
      ? [{start_page:1, end_page:old.physical_pages}] : []);
    if (!ranges.length || (old.scope_schema_version != null && old.scope_schema_version !== 1)) return null;
    let previous = 0;
    for (const { start_page, end_page } of ranges) {
      if (!validPages(start_page) || !validPages(end_page) || start_page <= previous ||
          end_page < start_page || end_page > old.physical_pages) return null;
      previous = end_page;
      selected += end_page - start_page + 1;
    }
    physical += old.physical_pages;
    sources.push({source_id: old.source_id, page_ranges: ranges.map(r => ({...r}))});
  }
  if (!sources.length || selected !== run.selected_pages || physical !== run.physical_pages ||
      run.out_of_scope_pages !== physical - selected) return null;
  return {schema_version:1, sources};
}

export function runRange(run: CompileRun): string {
  const sources = run.sources ?? [];
  if (sources.length === 0) return "";
  const ranges = sources.length === 1 && sources[0].page_ranges;
  if (ranges && ranges.length) return formatRanges(ranges);
  const total = validPages(run.selected_pages) ? `已选 ${run.selected_pages} 页` : "选页范围待确认";
  return sources.length === 1 ? total : `${sources.length} 份资料，${total}`;
}
