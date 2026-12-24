import {useLayoutEffect, useRef} from "react";
import AppIcon from "./AppIcon";
import type {Passage} from "./guideEvidence";

export default function GuidePassage({passage, onClose, embedded=false}: {passage: Passage; embedded?:boolean; onClose: () => void}) {
  const scrollerRef = useRef<HTMLDivElement | null>(null);
  const markRef = useRef<HTMLElement | null>(null);

  useLayoutEffect(() => {
    const scroller = scrollerRef.current;
    const quote = markRef.current;
    if (!scroller || !quote) return;
    const offset = quote.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop;
    const max = Math.max(0, scroller.scrollHeight - scroller.clientHeight);
    scroller.scrollTop = Math.min(max, Math.max(0, offset - scroller.clientHeight / 3));
  }, [passage]);

  return (
    <aside className="g-passage" aria-label="原文对照">
      <header className="g-between">
        <div className="g-fill">
          <h2>
            <AppIcon name="book" /> {passage.name}
          </h2>
          <p className="g-muted">物理页 {passage.page}</p>
        </div>
        {!embedded&&<button type="button" className="g-button" onClick={onClose}>
          关闭
        </button>}
      </header>
      <div
        className="g-page-text"
        ref={scrollerRef}
        role="region"
        aria-label="页面原文"
        tabIndex={0}
      >
        {passage.before}<mark ref={markRef}>{passage.quote}</mark>{passage.after}
      </div>
      <footer className="g-stack">
        <p className="g-muted">UTF-8 字节范围：{passage.start}–{passage.end}</p>
        <p className="g-warn">位置已核对不代表语义支持。</p>
      </footer>
    </aside>
  );
}
