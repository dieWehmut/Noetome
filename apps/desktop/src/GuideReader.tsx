import { useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import AppIcon from "./AppIcon";
import GuideClaim from "./GuideClaim";
import GuidePassage from "./GuidePassage";
import { passageFor } from "./guideEvidence";
import type { Passage } from "./guideEvidence";
import { evidenceIds, isCompileActive } from "./compileTypes";
import type { CompileRun } from "./compileTypes";
import type { CompileWorkbench } from "./useCompile";
import { localError } from "./workbenchTypes";

export default function GuideReader({ c, run, onExport, onBack }: { c: CompileWorkbench; run: CompileRun; onExport: () => void; onBack: () => void }) {
  const [activeId, setActiveId] = useState("");
  const triggerRef = useRef<HTMLElement | null>(null);
  const searchId = useId();
  const q = c.query?.kind === "atoms" && c.query.run_id === run.run_id ? c.query : null;
  const items = q?.items ?? [];
  const offset = q?.offset ?? 0;
  const limit = q?.limit ?? c.pageSize;
  const total = q?.total ?? 0;
  const page = q ? Math.floor(offset / Math.max(1, limit)) + 1 : 0;
  const pageCount = q ? Math.max(1, Math.ceil(total / Math.max(1, limit))) : 0;
  const canPrev = !!q && !c.queryBusy && offset > 0;
  const canNext = !!q && !c.queryBusy && offset + limit < total;
  const canExport = run.request_strategy_version >= 2 && run.request_strategy_version <= 6 && run.evidence > 0 && !isCompileActive(run);
  const allowed = useMemo(() => new Set((q?.items ?? []).flatMap(evidenceIds)), [q]);
  const { passage, passageError } = useMemo((): { passage: Passage | null; passageError: string } => {
    if (!activeId || !allowed.has(activeId)) return { passage: null, passageError: "" };
    if (c.evidenceError) return { passage: null, passageError: c.evidenceError };
    if (!c.evidence) return { passage: null, passageError: "" };
    try { return { passage: passageFor(c.evidence, run, activeId), passageError: "" }; }
    catch (cause) { return { passage: null, passageError: localError(cause) }; }
  }, [activeId, allowed, c.evidence, c.evidenceError, run]);
  const hasActive = activeId !== "" && allowed.has(activeId);
  const clearSelection = useCallback(() => { setActiveId(""); triggerRef.current = null; }, []);
  const closePassage = useCallback(() => {
    const trigger = triggerRef.current;
    triggerRef.current = null;
    setActiveId("");
    if (trigger?.isConnected) trigger.focus();
  }, []);
  useEffect(() => { clearSelection(); }, [c.kind, c.offset, c.search, clearSelection]);
  useEffect(() => {
    if (!activeId) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || triggerRef.current?.closest("[hidden]")) return;
      event.preventDefault();
      event.stopPropagation();
      closePassage();
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [activeId, closePassage]);
  function changeSearch(value: string) { clearSelection(); c.changeQuery("atoms", value); }
  function goTo(next: number) { clearSelection(); c.setOffset(Math.max(0, next)); }
  function selectEvidence(evidenceId: string) {
    if (!allowed.has(evidenceId)) return;
    const trigger = document.activeElement;
    triggerRef.current = trigger instanceof HTMLElement ? trigger : null;
    setActiveId(evidenceId);
    c.showEvidence(evidenceId);
  }

  return (
    <section className="g-panel">
      <div className="g-stack">
        <header className="g-between">
          <div className="g-row">
            <span aria-hidden="true"><AppIcon name="book" /></span>
            <h2>{run.sources[0]?.display_name ?? "知识阅读"}</h2>
            <span className="g-tag">AI 草稿 · 语义未核验</span>
          </div>
          <div className="g-actions">
            <button type="button" className="g-button" onClick={onBack}>返回任务</button>
            <button type="button" className="g-button g-primary" onClick={onExport} disabled={!canExport} title={canExport ? undefined : "有证据且任务未运行时才能导出。"}>导出到 Obsidian</button>
          </div>
        </header>
        <p className="g-muted">点「查看原文」对照出处。引文位置一致，仍需判断是否支持这条主张。</p>
        <div className={activeId ? "g-reader has-passage" : "g-reader"}>
          <div className="g-claims">
            <div className="g-stack">
              <div className="g-row">
                <label className="g-label" htmlFor={searchId}>搜索已保存字段</label>
                <input id={searchId} className="g-fill" type="search" value={c.search} onChange={(event) => changeSearch(event.target.value)} placeholder="输入关键词" autoComplete="off" />
                <button type="button" className="g-link" disabled={!c.search} onClick={() => changeSearch("")}>清除</button>
              </div>
              {c.queryError ? (
                <p className="g-error" role="alert">{c.queryError}</p>
              ) : c.queryBusy || !q ? (
                <div className="g-stack" role="status">
                  <progress className="g-progress" aria-label="正在加载主张" />
                  <p className="g-muted">正在加载主张…</p>
                </div>
              ) : (
                <>
                  <div className="g-between">
                    <p className="g-muted" aria-live="polite">第 {page} / {pageCount} 页 · 共 {total} 条</p>
                    <div className="g-actions">
                      <button type="button" className="g-button" disabled={!canPrev} onClick={() => goTo(offset - limit)}>上一页</button>
                      <button type="button" className="g-button" disabled={!canNext} onClick={() => goTo(offset + limit)}>下一页</button>
                    </div>
                  </div>
                  {items.length === 0 ? (
                    <p className="g-muted">{c.search.trim() ? "没有找到匹配的主张，换个关键词试试。" : "还没有可阅读的主张。"}</p>
                  ) : (
                    <div className="g-list">
                      {items.map((atom, index) => (
                        <div key={offset + index}>
                          <GuideClaim atom={atom} index={offset + index + 1} activeId={activeId} onEvidence={selectEvidence} />
                        </div>
                      ))}
                    </div>
                  )}
                </>
              )}
            </div>
          </div>
          <div className="g-reading-side">
            {hasActive && (passage ? <GuidePassage passage={passage} onClose={closePassage} /> : (
              <div className="g-stack">
                <div className="g-between">
                  <h3>原文对照</h3>
                  <button type="button" className="g-button" onClick={closePassage}>关闭</button>
                </div>
                {passageError ? <p className="g-error" role="alert">{passageError}</p> : (
                  <>
                    <progress className="g-progress" aria-label="正在读取原文" />
                    <p className="g-muted" role="status">正在读取原文…</p>
                  </>
                )}
              </div>
            ))}
          </div>
        </div>
      </div>
    </section>
  );
}
