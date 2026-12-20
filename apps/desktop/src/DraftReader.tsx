import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { ReaderBlock, ReaderDoc, ReaderTopic } from "./ReaderModel.ts";
import ReaderEvidence from "./ReaderEvidence";
import ReaderPages from "./ReaderPages";
import "./DraftReader.css";

const relation = { duplicate: "重复出处", complement: "补充", condition: "条件差异", history: "历史变化" };
const indexText = (n: number) => String(n + 1).padStart(2, "0");

function searchable(t: ReaderTopic) {
  return [t.title, ...t.groups.flatMap(g => [g.title, ...g.blocks.flatMap(b =>
    [b.name, b.detail, b.quantity, ...b.conditions])])].join("\n").toLocaleLowerCase();
}

type PassageProps = {
  block: ReaderBlock;
  active: boolean;
  checking: boolean;
  onSelect: () => void;
};

function Passage({block: b, active, checking, onSelect}: PassageProps) {
  const folded = b.kind === "duplicate" || b.parallel;
  const kind = b.kind && relation[b.kind];
  const caption = folded ? (b.parallel ? "同段对读" : "重复出处") + " · " : "";
  return <article id={b.id} tabIndex={-1} aria-label={b.name + "，物理页 " + b.page}
    className={["rd-block", folded && "rd-block--collapsed", active && "rd-block--active"].filter(Boolean).join(" ")}
    onClick={event => {
      // A text selection is a normal reading gesture. Only an intentional
      // click, or keyboard activation of the button, opens a passage.
      if (!(event.target as HTMLElement).closest("button") && !window.getSelection()?.toString()) onSelect();
    }}>
    {!folded && <p className="rd-block__detail">
      {kind && <span className="rd-kind">{kind} · <bdi>{b.name}</bdi> </span>}
      <bdi>{b.detail}</bdi>
    </p>}
    {(b.conditions.length > 0 || b.quantity !== null) && <div className="rd-conditions">
      {b.conditions.length > 0 && <>限定　{b.conditions.map((s, i) =>
        <span key={i}>{i > 0 && "、"}<bdi className="rd-condition">{s}</bdi></span>)}</>}
      {b.quantity !== null && <>　量值　<bdi className="rd-quantity">{b.quantity}</bdi></>}
    </div>}
    <button type="button" className="rd-block__action" aria-expanded={active} aria-busy={checking}
      aria-label={caption + b.name + "，第 " + b.page + " 页，" + (active ? "收起原文" : "查看原文")}
      onClick={onSelect}>
      {caption}第 {b.page} 页 · {active ? "收起原文" : checking ? "核对中…" : "原文"}
    </button>
  </article>;
}

type Props = {doc: ReaderDoc; onClose: () => void; confirm: () => Promise<boolean>};
export default function DraftReader({doc, onClose, confirm}: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const scroll = useRef<HTMLDivElement>(null);
  const sequence = useRef(0);
  const [query, setQuery] = useState("");
  const [position, setPosition] = useState(0);
  const [pages, setPages] = useState(false);
  const [focused, setFocused] = useState<string | null>(null);
  const [waiting, setWaiting] = useState<string | null>(null);
  const [evidence, setEvidence] = useState<ReaderBlock | null>(null);
  const current = doc.topics[position];
  const terms = useMemo(() => doc.topics.map(searchable), [doc]);
  const term = query.trim().toLocaleLowerCase();
  const matches = doc.topics.map((_, i) => i).filter(i => !term || terms[i].includes(term));

  useLayoutEffect(() => {
    const node = dialog.current!;
    const previous = document.activeElement;
    node.showModal();
    node.focus({preventScroll: true});
    return () => {
      sequence.current++;
      node.close();
      if (previous instanceof HTMLElement && previous.isConnected) previous.focus({preventScroll:true});
    };
  }, []);

  useLayoutEffect(() => {
    if (focused && !pages) {
      const target = document.getElementById(focused);
      if (target && scroll.current?.contains(target)) {
        target.focus({preventScroll:true});
        target.scrollIntoView({block:"center"});
      }
    } else scroll.current?.scrollTo(0, 0);
  }, [position, pages, focused]);

  useEffect(() => {
    if (!evidence) return;
    const dock = dialog.current?.querySelector<HTMLElement>(".rd-evidence-dock");
    dock?.focus({preventScroll:true});
    document.getElementById(evidence.id)?.scrollIntoView({block:"nearest"});
  }, [evidence]);

  function dismiss(returnFocus = true) {
    sequence.current++;
    if (returnFocus && evidence) document.getElementById(evidence.id)?.querySelector("button")?.focus();
    setEvidence(null);
    setWaiting(null);
  }

  function visit(index: number, block?: string) {
    if (!doc.topics[index]) return;
    dismiss(false);
    setPosition(index);
    setPages(false);
    setFocused(block ?? null);
    if (!block) scroll.current?.scrollTo(0, 0);
  }

  async function select(block: ReaderBlock) {
    if (evidence?.id === block.id) return dismiss();
    if (waiting === block.id) return;
    const token = ++sequence.current;
    setWaiting(block.id);
    // Only the current choice may resolve. A tab change, a different
    // paragraph or closing the window invalidates an outstanding promise.
    const ok = await confirm();
    if (token !== sequence.current) return;
    setWaiting(null);
    setEvidence(ok ? block : null);
  }

  function selectPages(show: boolean) {
    dismiss(false);
    setFocused(null);
    setPages(show);
  }

  const back = position > 0, next = position + 1 < doc.topics.length;
  return <dialog className="rd-dialog" ref={dialog} tabIndex={-1} aria-labelledby="reader-title"
    onCancel={event => {
      event.preventDefault();
      if (evidence || waiting) dismiss(); else onClose();
    }}>
    <div className="rd-shell">
      <header className="rd-bar">
        <div className="rd-bar__main">
          <p className="rd-bar__eyebrow">Noetome</p>
          <h2 id="reader-title" className="rd-bar__title">章节阅读</h2>
        </div>
        <div className="rd-bar__status">
          <span className="rd-pill rd-pill--pending">草稿 · 待人工复核</span>
          <button type="button" className="rd-button rd-button--quiet rd-bar__close" onClick={onClose} aria-label="关闭阅读器">关闭</button>
        </div>
      </header>
      <div className="rd-layout">
        <aside className="rd-sidebar" aria-label="主题目录与搜索">
          <div className="rd-sidebar__head">
            <h3 className="rd-sidebar__title">主题目录</h3>
            <span className="rd-sidebar__count" role="status">{term ? matches.length + "/" : ""}{doc.topics.length}</span>
          </div>
          <label className="rd-search">
            <input type="search" className="rd-search__input" value={query} placeholder="搜索主题或正文"
              aria-label="搜索主题、正文或限定" onChange={e => setQuery(e.target.value)}
              onKeyDown={e => {
                if (e.nativeEvent.isComposing) return;
                if (e.key === "Enter" && matches.length) visit(matches[0]);
                if (e.key === "Escape" && query) { e.preventDefault(); setQuery(""); }
              }} />
          </label>
          {!matches.length && <p className="rd-sidebar__empty">没有匹配的主题</p>}
          <nav className="rd-topics" aria-label="主题列表">
            {matches.map(i => <button type="button" key={doc.topics[i].id}
              className={"rd-topic" + (position === i ? " rd-topic--active" : "")}
              aria-current={position === i && !pages ? "page" : undefined} onClick={() => visit(i)}>
              <span className="rd-topic__index" aria-hidden="true">{indexText(i)}</span>
              <span className="rd-topic__text"><span className="rd-topic__title"><bdi>{doc.topics[i].title}</bdi></span></span>
            </button>)}
          </nav>
        </aside>
        <section className="rd-main" aria-label="学习草稿">
          <div className="rd-tabs" role="tablist" aria-label="阅读视图">
            {["正文", "页与缺口"].map((label, i) => <button key={label} id={"reader-tab-" + i}
              type="button" role="tab" className="rd-tab" aria-selected={Number(pages) === i}
              tabIndex={Number(pages) === i ? 0 : -1} aria-controls="reader-panel" onClick={() => selectPages(!!i)}
              onKeyDown={e => {
                if (!["ArrowLeft","ArrowRight","Home","End"].includes(e.key)) return;
                e.preventDefault();
                const show = e.key === "End" || (e.key !== "Home" && !pages);
                selectPages(show);
                document.getElementById("reader-tab-" + Number(show))?.focus();
              }}>{label}</button>)}
          </div>
          <div className={"rd-stage" + (evidence ? " rd-stage--evidence" : "")}>
            <div className="rd-scroll" ref={scroll} id="reader-panel" role="tabpanel" aria-labelledby={"reader-tab-" + Number(pages)}>
              {pages ? <div className="rd-panel rd-panel--pages">
                <ReaderPages doc={doc} onPick={(topic, block) => visit(doc.topics.findIndex(t => t.id === topic), block)} />
              </div> : <div className="rd-panel">
                <article className="rd-article" aria-labelledby="reader-topic">
                  <header className="rd-topic-head">
                    <div className="rd-topic-head__top">
                      <p className="rd-topic-eyebrow">主题 {indexText(position)} / {doc.topics.length}</p>
                      <div className="rd-topic-pager" aria-label="前后主题">
                        <button className="rd-button rd-button--quiet" disabled={!back} onClick={() => visit(position - 1)}>← 上一主题</button>
                        <button className="rd-button rd-button--quiet" disabled={!next} onClick={() => visit(position + 1)}>下一主题 →</button>
                      </div>
                    </div>
                    <h2 id="reader-topic" className="rd-topic-title"><bdi>{current.title}</bdi></h2>
                    {current.after.length > 0 && <div className="rd-prereqs">
                      <span className="rd-prereqs__label">先读</span>
                      {current.after.map(id => {
                        const i = doc.topics.findIndex(t => t.id === id);
                        return <button key={id} className="rd-prereq" onClick={() => visit(i)}><bdi>{doc.topics[i].title}</bdi></button>;
                      })}
                    </div>}
                  </header>
                  {current.groups.map(g => <section key={g.blocks[0].id} className="rd-group">
                    <header className="rd-group__head"><h3 className="rd-group__title"><bdi>{g.title}</bdi></h3></header>
                    <div className="rd-group__blocks">{g.blocks.map(b =>
                      <Passage key={b.id} block={b} active={evidence?.id === b.id} checking={waiting === b.id}
                        onSelect={() => void select(b)} />)}</div>
                  </section>)}
                  {next && <footer className="rd-topic-footer">
                    <button className="rd-topic-footer__link" onClick={() => visit(position + 1)}>
                      <span className="rd-topic-footer__dir">下一主题 → </span>
                      <span className="rd-topic-footer__name"><bdi>{doc.topics[position + 1].title}</bdi></span>
                    </button>
                  </footer>}
                </article>
              </div>}
            </div>
            {evidence && <>
              <div className="rd-evidence-scrim" aria-hidden="true" onClick={() => dismiss()} />
              <div className="rd-evidence-dock" key={evidence.id} tabIndex={-1}>
                <ReaderEvidence block={evidence} sources={doc.sources} onClose={() => dismiss()} />
              </div>
            </>}
          </div>
        </section>
      </div>
    </div>
  </dialog>;
}
