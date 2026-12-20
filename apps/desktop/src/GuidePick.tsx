import { useEffect, useRef, useState, type FormEvent } from "react";
import AppIcon from "./AppIcon";
import GuideArt from "./GuideArt";

function cleanPath(raw: string): string {
  const trimmed = raw.trim();
  if (trimmed.length >= 2 && trimmed.startsWith('"') && trimmed.endsWith('"')) {
    return trimmed.slice(1, -1).trim();
  }
  return trimmed;
}

export default function GuidePick({
  busy,
  onPick,
}: {
  busy: boolean;
  onPick: (path?: string) => void;
}) {
  const [showPath, setShowPath] = useState(false);
  const [path, setPath] = useState("");
  const inputRef = useRef<HTMLInputElement>(null);
  const cleanedPath = cleanPath(path);

  useEffect(() => {
    if (showPath) inputRef.current?.focus();
  }, [showPath]);

  function closePath() {
    setShowPath(false);
    setPath("");
  }

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!busy && cleanedPath) onPick(cleanedPath);
  }

  return (
    <section className="g-welcome">
      <div className="g-intro">
        <p className="g-kicker">NOETOME</p>
        <h1>把 PDF 整理成学习笔记</h1>
        <p>选择页码，逐条对照原文，再导出到 Obsidian。</p>
        <div className="g-actions">
          <button
            type="button"
            className="g-button g-primary"
            onClick={() => onPick()}
            disabled={busy}
          >
            <AppIcon name="folder" />
            选择 PDF
          </button>
          <button
            type="button"
            className="g-button"
            onClick={showPath ? closePath : () => setShowPath(true)}
            aria-expanded={showPath}
            aria-controls="guide-path-form"
            disabled={busy}
          >
            粘贴路径
          </button>
        </div>
        <p className="g-muted">先在本机解析，确认后才发送所选内容。</p>
        {showPath && (
          <form id="guide-path-form" className="g-stack" onSubmit={handleSubmit}>
            <label className="g-label" htmlFor="guide-path-input">
              PDF 文件路径
            </label>
            <input
              ref={inputRef}
              id="guide-path-input"
              type="text"
              value={path}
              onChange={(event) => setPath(event.target.value)}
              autoComplete="off"
              spellCheck={false}
              disabled={busy}
            />
            <div className="g-row">
              <button
                type="submit"
                className="g-button"
                disabled={busy || !cleanedPath}
              >
                检查
              </button>
              <button
                type="button"
                className="g-link"
                onClick={closePath}
                disabled={busy}
              >
                取消
              </button>
            </div>
          </form>
        )}
      </div>
      <GuideArt />
    </section>
  );
}
