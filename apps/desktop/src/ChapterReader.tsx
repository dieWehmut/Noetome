import { useEffect, useMemo, useRef, useState } from "react";
import AppIcon from "./AppIcon";
import { chapter, contents, matches, positionKey, savedPosition, type Book, type Citation } from "./chapterModel";
import { passageFor, type Passage } from "./guideEvidence";
import type { CompileEvidence } from "./compileTypes";
import { localError } from "./workbenchTypes";
import GuidePassage from "./GuidePassage";
import ChapterExport from "./ChapterExport";
import "./ChapterReader.css";

function highlight(text: string, query: string) {
  const term = query.trim();
  if (!term) return text;
  const regex = new RegExp(term.replace(/[.*+?^$(){}|[\]\\]/g, "\\$&"), "giu");
  const parts = [];
  let start = 0;
  for (const m of text.matchAll(regex)) {
    parts.push(text.slice(start, m.index), <mark key={m.index}>{m[0]}</mark>);
    start = m.index + m[0].length;
  }
  return (
    <>
      {parts}
      {text.slice(start)}
    </>
  );
}

export default function ChapterReader({
  book,
  back,
  visible,
}: {
  book: Book;
  back: () => void;
  visible: boolean;
}) {
  const [mode, setMode] = useState<"read" | "issues" | "export">("read");
  const [query, setQuery] = useState("");
  const [issueQuery, setIssueQuery] = useState("");
  const [active, setActive] = useState(() => savedPosition(book.pin, book.paragraphs.length));
  const [inspect, setInspect] = useState<number | null>(null);
  const [items, setItems] = useState<Citation[]>([]);
  const [selected, setSelected] = useState(0);
  const [passage, setPassage] = useState<Passage | null>(null);
  const [busy, setBusy] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [indexOpen, setIndexOpen] = useState(true);
  const sequence = useRef(0);
  const scroll = useRef<HTMLDivElement>(null);
  const nav = useRef<HTMLDivElement>(null);
  const topics = useMemo(() => contents(book.paragraphs), [book]);
  const search = useMemo(
    () =>
      book.paragraphs
        .map((p, i) => ({ ...p, i }))
        .filter((p) => matches(p.text, query) || matches(p.heading, query)),
    [book, query],
  );
  const focus = book.paragraphs[active]?.heading;
  const pos = topics.findIndex((t) => t.heading === focus);
  const pageName = (id: string) => book.run.sources.find((s) => s.source_id === id)?.display_name ?? "来源";
  const current = items[selected];
  function jump(i: number, save = true) {
    const el = scroll.current?.querySelector<HTMLElement>('[data-line="' + i + '"]');
    if (!el) return;
    const target = el.previousElementSibling?.tagName === "H2" ? el.previousElementSibling : el;
    const scroller = scroll.current!;
    scroller.scrollTop += (target ?? el).getBoundingClientRect().top - scroller.getBoundingClientRect().top - 28;
    setActive(i);
    if (save) remember(i);
  }
  function remember(i: number) {
    try {
      localStorage.setItem(positionKey(book.pin), String(i));
    } catch {
      /* private mode */
    }
  }
  function moved() {
    const panel = scroll.current;
    if (!panel) return;
    const y = panel.getBoundingClientRect().top + 75;
    let i = 0;
    for (const el of panel.querySelectorAll<HTMLElement>("[data-line]")) {
      if (el.getBoundingClientRect().top > y) break;
      i = Number(el.dataset.line);
    }
    setActive(i);
    remember(i);
  }
  function dismiss() {
    sequence.current++;
    setItems([]);
    setPassage(null);
    setInspect(null);
    setBusy(false);
    setError("");
    setNotice("");
  }
  useEffect(() => {
    if (!visible) {
      dismiss();
      return;
    }
    if (mode === "read") {
      const frame = requestAnimationFrame(() => jump(active, false));
      return () => cancelAnimationFrame(frame);
    }
  }, [mode, visible]);
  useEffect(() => {
    if (!indexOpen || query || inspect !== null) return;
    const item = nav.current?.querySelector<HTMLElement>('[aria-current="location"]');
    if (item && nav.current) {
      const r = item.getBoundingClientRect(),
        bounds = nav.current.getBoundingClientRect();
      if (r.top < bounds.top || r.bottom > bounds.bottom) nav.current.scrollTop += r.top - bounds.top - 40;
    }
  }, [focus, indexOpen, query, inspect]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && inspect !== null && visible) {
        e.preventDefault();
        dismiss();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [inspect, visible]);
  useEffect(
    () => () => {
      sequence.current++;
    },
    [],
  );
  function failure(request: number, e: unknown) {
    if (request !== sequence.current) return;
    setPassage(null);
    setItems([]);
    setError(localError(e));
    setBusy(false);
  }
  async function readPassage(line: number, ordinal: number, list: Citation[], request: number) {
    const c = list[ordinal];
    if (!c) throw Error("本段没有可核对引文。");
    const response = await chapter<CompileEvidence>({
      kind: "passage",
      token: book.token,
      issue: mode === "issues",
      paragraph: line,
      ordinal,
    });
    if (request !== sequence.current) return;
    const result = passageFor(response, book.run, c.evidence.evidence_id);
    if (
      result.quote !== c.evidence.quote ||
      result.start !== c.evidence.start_byte ||
      result.end !== c.evidence.end_byte ||
      response.evidence.page_sha256 !== c.evidence.page_sha256
    )
      throw Error("原文与本段绑定的版本不同。");
    setPassage(result);
    setBusy(false);
  }
  async function inspectLine(line: number) {
    if (busy) return;
    const request = ++sequence.current;
    setInspect(line);
    setBusy(true);
    setItems([]);
    setPassage(null);
    setSelected(0);
    setError("");
    setNotice("");
    if (mode === "read") remember(line);
    try {
      const list = await chapter<Citation[]>({
        kind: "sources",
        token: book.token,
        issue: mode === "issues",
        paragraph: line,
      });
      if (request !== sequence.current) return;
      setItems(list);
      await readPassage(line, 0, list, request);
    } catch (e) {
      failure(request, e);
    }
  }
  function choose(ordinal: number) {
    if (busy || inspect === null) return;
    const request = ++sequence.current;
    setSelected(ordinal);
    setBusy(true);
    setPassage(null);
    void readPassage(inspect, ordinal, items, request).catch((e) => failure(request, e));
  }
  async function recheck() {
    dismiss();
    const request = ++sequence.current;
    setBusy(true);
    try {
      const result = await chapter<{ verified: boolean; token: string }>({ kind: "check", token: book.token });
      if (request !== sequence.current) return;
      if (result.token !== book.token || !result.verified) throw Error("阅读版本不匹配。");
      setNotice("已从项目重新核对正文、来源和去向。");
      setBusy(false);
    } catch (e) {
      failure(request, e);
    }
  }
  function switchTo(next: typeof mode) {
    dismiss();
    setMode(next);
  }
  const issueList = book.issues.filter((x) =>
    matches([x.reason, x.content, pageName(x.source), x.page].join(" "), issueQuery),
  );
  const titleCount = topics.length;
  const checking = inspect !== null;
  const proof = checking && (
    <aside className="ch-proof" aria-label="段落查证">
      <div className="g-between">
        <h2>段落查证</h2>
        <button className="g-link" onClick={dismiss}>
          关闭查证
        </button>
      </div>
      {items.length > 0 && (
        <>
          <label htmlFor="ch-evidence">本段有 {items.length} 处引文</label>
          <select
            id="ch-evidence"
            disabled={busy}
            value={selected}
            onChange={(e) => choose(Number(e.target.value))}
          >
            {items.map((x, i) => (
              <option key={i} value={i}>
                {i + 1} · {x.role === "supports" ? "支持" : x.role === "qualifies" ? "限定" : "反证"} · 第{" "}
                {x.evidence.page_number} 页 · {x.evidence.quote.replace(/\s/g, "").slice(0, 32)}
              </option>
            ))}
          </select>
        </>
      )}
      {current && (
        <>
          <blockquote>{current.phrase}</blockquote>
          {current.note && <p>{current.note}</p>}
          {current.caveat && <p className="g-warn">{current.caveat}</p>}
        </>
      )}
      {busy && <p role="status">正在核对原文…</p>}
      {current && passage && (
        <>
          <GuidePassage passage={passage} embedded onClose={dismiss} />
          <details>
            <summary>来源版本</summary>
            <p>原件 SHA-256</p>
            <code>{current.evidence.source_sha256}</code>
            <p>保存页 SHA-256</p>
            <code>{current.evidence.page_sha256}</code>
          </details>
        </>
      )}
    </aside>
  );
  return (
    <section className="chapter" aria-label="主题阅读">
      <div className="ch-bar">
        <button className="g-link ch-back" disabled={busy || exporting} onClick={back}>
          ‹ 返回
        </button>
        <strong>{book.title}</strong>
        <span className="ch-draft">AI 学习草稿，待核对</span>
        <div className="ch-tools">
          <button
            className="g-link"
            disabled={busy || exporting}
            onClick={() => switchTo(mode === "read" ? "issues" : "read")}
          >
            {mode === "read" ? "待核对 " + book.pending : "阅读正文"}
          </button>
          <button className="g-link" disabled={busy || mode === "export"} onClick={recheck}>
            复验
          </button>
          <button
            className="g-button g-primary"
            disabled={busy || mode === "export"}
            onClick={() => switchTo("export")}
          >
            <AppIcon name="arrow" />
            导出主题笔记
          </button>
        </div>
      </div>
      {error && (
        <p className="g-error" role="alert">
          {error} 请保留手改文件，重新打开后再查证。
        </p>
      )}
      {notice && (
        <p className="g-muted" role="status">
          {notice}
        </p>
      )}
      {busy && !checking && (
        <p className="g-muted" role="status">
          正在从本机项目复验，不会发送模型请求…
        </p>
      )}
      {mode === "export" ? (
        <ChapterExport book={book} onBusy={setExporting} back={() => switchTo("read")} />
      ) : mode === "issues" ? (
        <div className={"ch-issue-frame" + (checking ? " verifying" : "")}>
          <div className="ch-issues">
            <h2>待核对项与未形成要点的页面</h2>
            <p className="g-muted">
              包括未采用的候选、正文中保留的疑点和未形成要点的页面。仅供核对的页面只显示位置。
            </p>
            <input
              value={issueQuery}
              type="search"
              aria-label="搜索待核对项"
              placeholder="搜索内容、原因或物理页"
              onChange={(e) => {
                dismiss();
                setIssueQuery(e.target.value);
              }}
            />
            {issueList.length === 0 ? (
              <p>没有匹配项。</p>
            ) : (
              issueList.map((item, i) => (
                <section key={i}>
                  <small>
                    {pageName(item.source)} · 物理页 {item.page}
                  </small>
                  {item.content && <p>{highlight(item.content, issueQuery)}</p>}
                  <p className="g-muted">{item.reason}</p>
                  {item.content && item.position != null && (
                    <button
                      className="g-link"
                      disabled={busy}
                      aria-pressed={inspect === item.position}
                      onClick={() => void inspectLine(item.position!)}
                    >
                      查证此项
                    </button>
                  )}
                </section>
              ))
            )}
          </div>
          {proof}
        </div>
      ) : (
        <div className={"ch-frame" + (checking ? " verifying" : indexOpen ? " with-index" : "")}>
          {indexOpen && !checking && (
            <aside className="ch-index" aria-label="主题目录">
              <div className="ch-search">
                <AppIcon name="search" />
                <input
                  type="search"
                  value={query}
                  placeholder="搜索主题和正文"
                  aria-label="搜索主题和正文"
                  onChange={(e) => setQuery(e.target.value)}
                />
              </div>
              <div className="ch-count">
                {query.trim() ? search.length + " 个匹配段落" : titleCount + " 个主题"}
              </div>
              <div ref={nav} className="ch-nav">
                {query.trim()
                  ? search.map((p) => (
                      <button key={p.i} onClick={() => jump(p.i)}>
                        <strong>{highlight(p.heading, query)}</strong>
                        <small>{highlight(p.text, query)}</small>
                      </button>
                    ))
                  : topics.map((t, i) => (
                      <button
                        key={t.start}
                        aria-current={focus === t.heading ? "location" : undefined}
                        onClick={() => jump(t.start)}
                      >
                        <span>{String(i + 1).padStart(2, "0")}</span>
                        {t.heading}
                      </button>
                    ))}
                {query.trim() && !search.length && <p className="g-muted">没有找到相关段落。</p>}
              </div>
            </aside>
          )}
          <section className="ch-pages">
            <div className="ch-progress">
              <button
                type="button"
                className="g-link"
                onClick={() => {
                  if (checking) {
                    dismiss();
                    setIndexOpen(true);
                  } else setIndexOpen(!indexOpen);
                }}
              >
                <AppIcon name="book" />
                {indexOpen && !checking ? "收起目录" : "展开目录"}
              </button>
              <span>
                {Math.max(pos + 1, 1)} / {titleCount}
              </span>
              <span>{book.saved ? "选中段落查证" : "本机摘编 · 选中段落查证"}</span>
            </div>
            <div className="ch-scroll" ref={scroll} onScroll={moved}>
              <article>
                {topics.map((topic) => (
                  <section key={topic.start}>
                    <h2>{highlight(topic.heading, query)}</h2>
                    {topic.lines.map((line, i) => {
                      const n = topic.start + i;
                      return (
                        <p
                          tabIndex={0}
                          role="button"
                          key={n}
                          data-line={n}
                          title="查证本段"
                          aria-pressed={n === inspect}
                          onKeyDown={(e) => {
                            if (e.key === "Enter" || e.key === " ") {
                              e.preventDefault();
                              void inspectLine(n);
                            }
                          }}
                          onClick={() => void inspectLine(n)}
                        >
                          {highlight(line.text, query)}
                        </p>
                      );
                    })}
                  </section>
                ))}
              </article>
            </div>
          </section>
          {proof}
        </div>
      )}
    </section>
  );
}
