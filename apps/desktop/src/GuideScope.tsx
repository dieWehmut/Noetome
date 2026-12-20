import { useId } from "react";
import AppIcon from "./AppIcon";
import { defaultRange, guideScope } from "./guideRange";
import type { CompileScope } from "./compileTypes";
import { corpusStatusLabel } from "./corpusTypes";
import type { CorpusSource } from "./corpusTypes";

export default function GuideScope({ source, value, onChange, onCreate, busy }: { source: CorpusSource; value: string; onChange: (value: string) => void; onCreate: (scope: CompileScope) => void; busy: boolean }) {
  const inputId = useId();
  const hintId = `${inputId}-hint`;
  const pages = typeof source.page_count === "number" && Number.isSafeInteger(source.page_count) && source.page_count >= 1 && source.page_count <= 0xffffffff ? source.page_count : 0;
  let parsed: ReturnType<typeof guideScope> | null = null;
  let inputError = "";
  if (pages > 0) {
    try {
      parsed = guideScope(source.source_id, pages, value);
    } catch (cause) {
      inputError = cause instanceof Error ? cause.message : "页码格式有误，请检查后重试。";
    }
  }
  const statusError = source.status !== "ready" && source.status !== "needs_review"
    ? `当前资料状态为“${corpusStatusLabel[source.status]}”，还不能整理。`
    : pages === 0 ? "还没有读到有效的 PDF 页数，请重新核对资料。" : "";
  const error = statusError || inputError;
  const scope = statusError ? null : parsed?.scope ?? null;
  const pendingPages = source.needs_ocr_pages + source.failed_pages;
  const allRange = pages === 1 ? "1" : `1–${pages}`;

  return (
    <section className="g-panel">
      <h2>选择整理页码</h2>
      <div className="g-stack">
        <div>
          <label className="g-label" htmlFor={inputId}>需要整理的页码</label>
          <div className="g-row">
            <input id={inputId} className="g-fill" value={value} onChange={(event) => onChange(event.target.value)} placeholder="1-5, 8" aria-invalid={Boolean(inputError)} aria-describedby={hintId} disabled={busy} />
            <button type="button" className="g-link" onClick={() => onChange(defaultRange(pages))} disabled={busy || pages === 0}>前 5 页</button>
            <button type="button" className="g-link" onClick={() => onChange(allRange)} disabled={busy || pages === 0}>全部（{pages > 0 ? `${pages} 页` : "页数未知"}）</button>
          </div>
          <p id={hintId} className="g-muted">按 PDF 物理页填写，如 1-5, 8。</p>
        </div>
        {pendingPages > 0 && (
          <p className="g-warn"><AppIcon name="info" /> 全本提示：有 {pendingPages} 页扫描内容待识别或解析未完成，无法直接提取文字；仍可提交所选页码。</p>
        )}
        {error ? <p role="alert" className="g-error">{error}</p> : parsed && (
          <p className="g-muted">已选 {parsed.pages} 页（{parsed.label}），确认后将创建本地任务。</p>
        )}
        <div className="g-actions">
          <button type="button" className="g-button g-primary" disabled={busy || !scope} onClick={() => { if (scope) onCreate(scope); }}>核对发送内容</button>
        </div>
      </div>
    </section>
  );
}
