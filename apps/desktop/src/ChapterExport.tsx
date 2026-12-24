import { useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { chapter, type Book } from "./chapterModel";
import { localError } from "./workbenchTypes";
import GuideReceipt from "./GuideReceipt";

type Receipt = {
  path: string;
  receipt: string;
  pin: string;
  revision: number;
  run_id: string;
  raw_pdf_included: boolean;
};

export default function ChapterExport({
  book,
  back,
  onBusy,
}: {
  book: Book;
  back: () => void;
  onBusy: (value: boolean) => void;
}) {
  const [parent, setParent] = useState("");
  const [name, setName] = useState(book.title.replace(/[\\/:*?"<>|]/g, "-").slice(0, 48) + "学习库");
  const [original, setOriginal] = useState(false);
  const [receipt, setReceipt] = useState<Receipt | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const lock = useRef(false);
  async function run(work: () => Promise<void>) {
    if (lock.current) return;
    lock.current = true;
    setBusy(true);
    onBusy(true);
    setError("");
    try {
      await work();
    } catch (e) {
      setError(localError(e));
    } finally {
      lock.current = false;
      setBusy(false);
      onBusy(false);
    }
  }
  const choose = () =>
    run(async () => {
      const picked = await invoke<string | null>("pick_directory");
      if (picked) setParent(picked);
    });
  const save = () =>
    run(async () => {
      const value = await chapter<Receipt>({
        kind: "export",
        token: book.token,
        parent: parent.trim(),
        name,
        include_original: original,
      });
      if (
        !value?.path ||
        value.pin !== book.pin ||
        value.revision !== book.run.ir_revision ||
        value.run_id !== book.run.run_id ||
        value.raw_pdf_included !== original ||
        !/^[a-f0-9]{64}$/i.test(value.receipt)
      ) {
        throw Error("导出回执与当前学习笔记不符，请检查输出目录。");
      }
      setReceipt(value);
    });
  const open = (action: string) =>
    run(async () => {
      if (receipt)
        await invoke("open_study_export", {
          project: book.project,
          runId: book.run.run_id,
          receipt: receipt.receipt,
          action,
        });
    });
  return (
    <section className="ch-export g-stack">
      <div className="g-between">
        <h2>导出主题笔记</h2>
        <button className="g-link" disabled={busy} onClick={back}>
          返回阅读
        </button>
      </div>
      {receipt ? (
        <GuideReceipt chapter path={receipt.path} busy={busy} onOpen={open} />
      ) : (
        <div className="g-panel g-stack">
          <h3>{book.title}</h3>
          <p className="g-muted">在新的文件夹中生成导读、主题笔记、来源索引、待核对项和对账。既有文件保持原样。</p>
          <label htmlFor="ch-parent">保存位置</label>
          <div className="g-row">
            <input
              id="ch-parent"
              className="g-fill"
              value={parent}
              disabled={busy}
              onChange={(e) => setParent(e.target.value)}
              placeholder="选择已有文件夹"
            />
            <button className="g-button" disabled={busy} onClick={choose}>
              选择文件夹
            </button>
          </div>
          <label htmlFor="ch-name">新文件夹名称</label>
          <input id="ch-name" value={name} disabled={busy} onChange={(e) => setName(e.target.value)} />
          {book.can_attach ? (
            <label className="ch-choice">
              <input
                type="checkbox"
                checked={original}
                disabled={busy}
                onChange={(e) => setOriginal(e.target.checked)}
              />
              附带完整原件（{book.run.physical_pages} 页）
            </label>
          ) : (
            <p className="g-muted">只有完整选取单份 PDF 时才能附带原件。可在来源索引查看原件版本与定位方式。</p>
          )}
          {original && (
            <p className="g-warn" role="status">
              会复制整份 PDF，包括仅供核对的页面。分享或同步此文件夹也会分享原件。逐页链接放在来源索引中。
            </p>
          )}
          <div>
            <button
              className="g-button g-primary"
              disabled={busy || !parent.trim() || !name.trim()}
              onClick={save}
            >
              生成新仓库
            </button>
          </div>
        </div>
      )}
      {busy && <p role="status">正在核对本地文件，请稍候…</p>}
      {error && (
        <p className="g-error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}
