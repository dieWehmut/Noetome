import { useState } from "react";
import AppIcon from "./AppIcon";
import GuideMeter from "./GuideMeter";
import GuideScope from "./GuideScope";
import { parseProgress } from "./guideProgress";
import { defaultRange } from "./guideRange";
import type { CompileScope } from "./compileTypes";
import { corpusStatusLabel } from "./corpusTypes";
import type { CorpusSource } from "./corpusTypes";
import type { CorpusWorkbench } from "./useCorpus";

export default function GuideSource({ c, source, busy, onCreate, onInspect }: { c: CorpusWorkbench; source: CorpusSource; busy: boolean; onCreate: (scope: CompileScope) => void; onInspect: () => void }) {
  const [range, setRange] = useState<string | null>(null);
  const id = source.source_id;
  const pages = typeof source.page_count === "number" && Number.isSafeInteger(source.page_count) && source.page_count >= 1 && source.page_count <= 0xffffffff ? source.page_count : 0;
  const inFlight = c.runningIds.includes(id);
  const pausing = c.pauseIds.includes(id);
  const running = inFlight || source.status === "running";
  const retryable = source.status === "failed" || source.status === "interrupted";
  const value = range ?? (pages > 0 ? defaultRange(pages) : "");
  const canScope = (source.status === "ready" || source.status === "needs_review") && pages > 0 && !running;

  return (
    <section className="g-panel">
      <div className="g-stack">
        <div className="g-between">
          <h2 className="g-row g-fill"><AppIcon name="book" /><span>{source.display_name}</span></h2>
          <span className="g-tag">{corpusStatusLabel[source.status]}</span>
        </div>
        <GuideMeter progress={parseProgress(source)} active={running} />
        {running && source.needs_ocr_pages > 0 && <p className="g-muted" role="status">正在识别图片和扫描页，识别完成后可选择整理范围。</p>}
        {!running && source.failed_pages > 0 && <p className="g-warn">有 {source.failed_pages} 页未能解析，请在「资料」查看失败页。这些内容暂时无法整理。</p>}
        {source.error && <p role="alert" className="g-error">{source.error.code}：{source.error.message}</p>}
        <div className="g-actions">
          <button type="button" className="g-button" onClick={onInspect}>查看原文页</button>
          {running && (
            <button type="button" className="g-button" disabled={pausing} onClick={() => void c.pauseSource(id)}>{pausing ? "正在暂停…" : "暂停解析"}</button>
          )}
          {(source.status === "paused" || (source.status === "queued" && !inFlight)) && (
            <button type="button" className="g-button g-primary" disabled={inFlight} onClick={() => void c.processSource(id)}>继续解析</button>
          )}
          {retryable && (
            <button type="button" className="g-button g-primary" disabled={inFlight} onClick={() => void c.processSource(id, true)}>重试解析</button>
          )}
        </div>
        {canScope && <GuideScope source={source} value={value} onChange={(next) => setRange(next)} onCreate={onCreate} busy={busy} />}
      </div>
    </section>
  );
}
