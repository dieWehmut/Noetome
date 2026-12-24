import { useState } from "react";
import AppIcon from "./AppIcon";

type CopyState = "idle" | "copied" | "failed";

export default function GuideReceipt({ path, busy, onOpen, chapter=false }: { chapter?: boolean; path: string; busy: boolean; onOpen: (action: "folder" | "choose" | "obsidian") => void }) {
  const [copyState, setCopyState] = useState<CopyState>("idle");

  async function copyPath() {
    try {
      if (!navigator.clipboard || typeof navigator.clipboard.writeText !== "function") {
        throw new Error("clipboard unavailable");
      }
      await navigator.clipboard.writeText(path);
      setCopyState("copied");
    } catch {
      setCopyState("failed");
    }
  }

  return (
    <section className="g-panel" aria-labelledby="guide-receipt-title" aria-busy={busy}>
      <div className="g-between">
        <h2 id="guide-receipt-title">学习笔记已生成</h2>
        <span className="g-tag">全新目录</span>
      </div>
      <div className="g-stack">
        <p className="g-muted">打开仓库后，从「{chapter?"章节导读.md":"学习笔记.md"}」开始阅读。</p>
        <div className="g-fill">
          <label className="g-label" htmlFor="guide-receipt-path">完整目录路径</label>
          <div className="g-row">
            <input
              id="guide-receipt-path"
              className="g-path g-fill"
              type="text"
              readOnly
              value={path}
              onFocus={(event) => event.currentTarget.select()}
            />
            <button type="button" className="g-button" onClick={() => void copyPath()}>
              <AppIcon name="compose" />
              复制路径
            </button>
          </div>
        </div>
        {copyState === "copied" && <p className="g-muted" role="status">路径已复制，可粘贴到 Obsidian。</p>}
        {copyState === "failed" && <p className="g-error" role="alert">复制失败，请在上方路径框中手动选中并复制。</p>}
        <h3>在 Obsidian 中打开</h3>
        <p className="g-muted">首次打开请先复制路径，再点「选择本地仓库」。在 Obsidian 选「打开本地仓库」，粘贴路径并打开「{chapter?"章节导读.md":"学习笔记.md"}」。</p>
        <p className="g-muted">如果没弹出选择窗口，点 Obsidian 左下角的仓库名 → 管理仓库（Manage vaults）→ 打开本地仓库。</p>
        <p className="g-muted">
          此前已打开过此仓库？可直接{" "}
          <button type="button" className="g-link" disabled={busy} onClick={() => onOpen("obsidian")}>
            <AppIcon name="arrow" />
            跳转到笔记
          </button>
        </p>
        <div className="g-actions">
          <button type="button" className="g-button g-primary" disabled={busy} onClick={() => onOpen("folder")}>
            <AppIcon name="folder" />
            打开文件夹
          </button>
          <button type="button" className="g-button" disabled={busy} onClick={() => onOpen("choose")}>
            <AppIcon name="book" />
            选择本地仓库
          </button>
        </div>
      </div>
    </section>
  );
}
