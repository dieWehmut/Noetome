const DEFAULT_PROJECT = "我的学习项目";
const DEFAULT_TASK = "新任务";
const RESERVED_DEVICE = /^(?:con|prn|aux|nul|com[1-9¹²³]|lpt[1-9¹²³])(?:\.|$)/i;
const UUID_PATTERN = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

function trimNameEdges(value: string): string {
  return value.replace(/^[ .]+|[ .]+$/g, "");
}

export function pdfName(path: string): string {
  const parts = path.split(/[\\/]/).filter((part) => part.length > 0);
  return parts.pop() ?? "";
}

export function projectSuggestion(path: string): string {
  const cleaned = trimNameEdges(
    pdfName(path)
      .replace(/\.pdf$/i, "")
      .replace(/[<>:"/\\|?*\u0000-\u001f\u007f-\u009f]/g, "")
      .replace(/\s+/g, " ")
  );
  if (cleaned.length === 0 || /^[# ]+$/.test(cleaned) || RESERVED_DEVICE.test(cleaned)) {
    return DEFAULT_PROJECT;
  }
  const limited = trimNameEdges(Array.from(cleaned).slice(0, 40).join(""));
  return limited.length > 0 ? limited : DEFAULT_PROJECT;
}

export function exportSuggestion(path: string, runId: string): string {
  const taskId = UUID_PATTERN.test(runId) ? runId.slice(0, 8) : DEFAULT_TASK;
  const suffix = ` · 学习草稿-${taskId}`;
  const name = Array.from(projectSuggestion(path));
  const encoder = new TextEncoder();
  // The desktop path contract caps the full directory name at 180 UTF-8 bytes.
  while (encoder.encode(name.join("") + suffix).length > 180) name.pop();
  return name.join("") + suffix;
}
