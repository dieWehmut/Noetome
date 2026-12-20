import type { CompileEvidence, CompileRun } from "./compileTypes";

export interface Passage {
  before: string; quote: string; after: string;
  page: number; name: string; start: number; end: number;
}

const SHA256_HEX = /^[0-9a-f]{64}$/i;
const UTF8 = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });

function decodeStrict(bytes: Uint8Array): string {
  try {
    return UTF8.decode(bytes);
  } catch {
    throw new Error("引文位置落在文字中间，无法准确读取。");
  }
}

function requiredText(row: Record<string, unknown>, key: string, message: string): string {
  const value = row[key];
  if (typeof value !== "string" || value.trim() === "") throw new Error(message);
  return value;
}

function readOffset(value: unknown): number {
  if (typeof value !== "number" || !Number.isSafeInteger(value) || value < 0) throw new Error("引文位置无效，无法定位原文。");
  return value;
}

export function passageFor(result: CompileEvidence, run: CompileRun, expectedId: string): Passage {
  const evidence = result?.evidence;
  const page = result?.page;
  if (!evidence || typeof evidence !== "object" || !page) throw new Error("证据数据不完整，无法定位原文。");
  const evidenceId = requiredText(evidence, "evidence_id", "证据编号为空，无法定位原文。");
  if (expectedId.trim() === "" || evidenceId !== expectedId) throw new Error("证据编号与当前条目不一致。");
  const sourceId = requiredText(evidence, "source_id", "证据缺少来源文件，无法定位原文。");
  const sources = run.sources.filter((source) => source.source_id === sourceId);
  if (sources.length !== 1) throw new Error(sources.length === 0 ? "找不到该证据对应的来源文件。" : "来源文件标识不唯一，无法确认引文出处。");
  const source = sources[0];
  // The corpus page revision is a different digest. Its saved bytes are
  // checked in the page store. Compare the original document identities here.
  if (source.source_sha256 != null || evidence.source_sha256 != null) {
    const fingerprint = evidence.source_sha256;
    if (typeof fingerprint !== "string" || !SHA256_HEX.test(fingerprint) ||
        typeof source.source_sha256 !== "string" || fingerprint.toLowerCase() !== source.source_sha256.toLowerCase()) {
      throw new Error("证据与任务的原件校验值不一致，请检查来源版本。");
    }
  }
  if (!SHA256_HEX.test(requiredText(evidence, "page_sha256", "证据缺少页面校验值，无法确认原文版本。"))) throw new Error("页面校验值格式不正确，无法确认原文版本。");
  const pageNumber = evidence.page_number;
  if (typeof pageNumber !== "number" || !Number.isSafeInteger(pageNumber) || pageNumber < 1) throw new Error("证据页码无效，无法定位原文。");
  if (page.page_number !== pageNumber) throw new Error("证据页码与原文页面不一致。");
  if (!Number.isSafeInteger(source.physical_pages) || pageNumber > source.physical_pages) throw new Error("证据页码超出该来源的总页数。");
  const ranges = source.page_ranges;
  if (ranges != null) {
    const inside = Array.isArray(ranges) && ranges.some((range) => Number.isSafeInteger(range.start_page) && Number.isSafeInteger(range.end_page) && pageNumber >= range.start_page && pageNumber <= range.end_page);
    if (!inside) throw new Error("证据页码不在该来源的选定页范围内。");
  }
  if (page.source_id != null && page.source_id !== sourceId) throw new Error("证据页面与来源文件不一致。");
  if (typeof page.text !== "string") throw new Error("原文内容缺失，无法读取引文。");
  const quote = evidence.quote;
  if (typeof quote !== "string" || quote === "") throw new Error("引文内容缺失，无法定位原文。");
  const bytes = new TextEncoder().encode(page.text);
  const start = readOffset(evidence.start_byte);
  const end = readOffset(evidence.end_byte);
  if (start > bytes.length || end > bytes.length) throw new Error("引文位置超出原文范围。");
  if (end <= start) throw new Error("引文位置为空或起止顺序有误，无法定位原文。");
  if (decodeStrict(bytes.subarray(start, end)) !== quote) throw new Error("引文与原文内容不一致，无法定位原文。");
  return {
    before: decodeStrict(bytes.subarray(0, start)),
    quote,
    after: decodeStrict(bytes.subarray(end)),
    page: pageNumber,
    name: source.display_name,
    start,
    end,
  };
}
