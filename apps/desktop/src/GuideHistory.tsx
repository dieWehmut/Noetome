import AppIcon from "./AppIcon";
import { compileStatusLabel, type CompileRun } from "./compileTypes";
import type { CorpusSource } from "./corpusTypes";
import { runRange } from "./guideRange";
import { parseProgress } from "./guideProgress";

type Entry = {
  key: string; at: number; icon: "compose" | "book"; title: string; detail: string; extra: string; status: string;
  progress: { done: number; total: number } | null; select: () => void;
};
const timeOf = (value: string) => { const time = Date.parse(value); return Number.isFinite(time) ? time : 0; };
function runTitle(run: CompileRun): string {
  const [first, ...rest] = run.sources.map((source) => source.display_name).filter(Boolean);
  if (!first) return "未命名资料";
  return rest.length === 0 ? first : `${first} 等 ${rest.length + 1} 份资料`;
}
function runDetail(run: CompileRun): string {
  const range = runRange(run);
  if (!range) return "页范围待确认";
  return /^[\d–—、\s-]+$/.test(range) ? `第 ${range} 页` : range;
}
function runCounts(run: CompileRun): string {
  const counts: [number, string][] = [[run.concepts, "概念"], [run.atoms, "要点"], [run.evidence, "依据"]];
  return counts.filter(([count]) => count > 0).map(([count, label]) => `${label} ${count} 条`).join(" · ");
}

export default function GuideHistory({ runs, sources, onRun, onSource, onAll, disabled }: { runs: CompileRun[]; sources: CorpusSource[]; onRun: (id: string) => void; onSource: (id: string) => void; onAll: () => void; disabled: boolean }) {
  const used = new Set<string>();
  runs.forEach((run) => run.sources.forEach((source) => used.add(source.source_id)));
  const entries: Entry[] = [
    ...runs.map((run): Entry => ({
      key: `run-${run.run_id}`, at: timeOf(run.created_at), icon: "compose", title: runTitle(run), detail: runDetail(run),
      extra: runCounts(run), status: compileStatusLabel[run.status] || "状态待确认", progress: null, select: () => onRun(run.run_id),
    })),
    ...sources.filter((source) => !used.has(source.source_id)).map((source): Entry => {
      const { done, total, message } = parseProgress(source);
      return {
        key: `source-${source.source_id}`, at: timeOf(source.created_at), icon: "book", title: source.display_name || "未命名资料",
        detail: total > 0 ? `共 ${total} 页` : "页数待确认", extra: "", status: message, select: () => onSource(source.source_id),
        progress: total > 0 ? { done, total } : null,
      };
    }),
  ].sort((a, b) => b.at - a.at).slice(0, 4);
  if (entries.length === 0) return null;
  return (
    <section className="g-panel">
      <div className="g-between">
        <h2>继续学习</h2>
        <button type="button" className="g-link" onClick={onAll} disabled={disabled}>全部任务</button>
      </div>
      <div className="g-list">
        {entries.map((entry) => (
          <button key={entry.key} type="button" className="g-item" onClick={entry.select} disabled={disabled}><AppIcon name={entry.icon} />
            <span className="g-fill">
              <span className="g-label">{entry.title}</span>
              <span className="g-row">
                <span className="g-muted">{entry.detail}</span>
                {entry.extra ? <span className="g-muted">{entry.extra}</span> : null}
                <span className="g-tag">{entry.status}</span>
                {entry.progress ? <progress className="g-progress" value={entry.progress.done} max={entry.progress.total} aria-label="本地解析进度" /> : null}
              </span>
            </span>
          </button>
        ))}
      </div>
    </section>
  );
}
