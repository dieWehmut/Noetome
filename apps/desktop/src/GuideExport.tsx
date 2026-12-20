import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import AppIcon from "./AppIcon";
import GuideReceipt from "./GuideReceipt";
import { exportSuggestion } from "./guideFilename";
import type { CompileRun } from "./compileTypes";
import { localError } from "./workbenchTypes";

type Receipt = { run_id: string; revision: number; path: string; receipt: string };
const HEX64 = /^[0-9a-f]{64}$/i;

function validReceipt(value: unknown, run: CompileRun): value is Receipt {
  if (!value || typeof value !== "object") return false;
  const item = value as Record<string, unknown>;
  return item.run_id === run.run_id && item.revision === run.ir_revision
    && typeof item.path === "string" && item.path.trim().length > 0
    && typeof item.receipt === "string" && HEX64.test(item.receipt);
}

export default function GuideExport({ run, project, onBack }: { run: CompileRun; project: string; onBack: () => void }) {
  const [parent, setParent] = useState("");
  const [name, setName] = useState(() => exportSuggestion(run.sources[0]?.display_name ?? "", run.run_id));
  const [done, setDone] = useState<Receipt | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const lock = useRef(false);
  const session = useRef(0);

  useEffect(() => {
    session.current += 1; lock.current = false;
    setBusy(false); setError(""); setDone(null);
    return () => { session.current += 1; lock.current = false; };
  }, [project, run.run_id, run.ir_revision]);

  async function exclusive(task: (current: number) => Promise<void>) {
    if (lock.current) return;
    lock.current = true;
    const current = session.current;
    setBusy(true); setError("");
    try { await task(current); } catch (cause) {
      if (session.current === current) setError(localError(cause));
    } finally {
      if (session.current === current) { lock.current = false; setBusy(false); }
    }
  }

  function chooseFolder() {
    void exclusive(async (current) => {
      const picked = await invoke<string | null>("pick_directory");
      if (session.current === current && typeof picked === "string" && picked.trim().length > 0) setParent(picked);
    });
  }

  function generate() {
    if (lock.current) return;
    const parentPath = parent.trim(), folderName = name.trim();
    if (!parentPath || !folderName) { setError("请填写保存位置和新文件夹名称。"); return; }
    void exclusive(async (current) => {
      const receipt = await invoke<Receipt>("compile_read_export", {
        project, runId: run.run_id, revision: run.ir_revision, parent: parentPath, name: folderName,
      });
      if (session.current !== current) return;
      if (!validReceipt(receipt, run)) { setError("生成结果与当前任务不一致，请重试。"); return; }
      setDone(receipt);
    });
  }

  function openExport(action: "folder" | "choose" | "obsidian") {
    const receipt = done;
    if (!receipt || receipt.run_id !== run.run_id || receipt.revision !== run.ir_revision) return;
    const ticket = receipt.receipt;
    void exclusive(async () => { await invoke<void>("open_study_export", { project, runId: run.run_id, receipt: ticket, action }); });
  }

  if (done) return (
    <div className="g-stack">
      <GuideReceipt path={done.path} busy={busy} onOpen={openExport} />
      {error && <p className="g-error" role="alert">{error}</p>}
      <div className="g-actions">
        <button type="button" className="g-button" disabled={busy} onClick={() => { setDone(null); setError(""); }}><AppIcon name="folder" />选择另一目录</button>
        <button type="button" className="g-button" disabled={busy} onClick={onBack}><AppIcon name="arrow" />返回草稿</button>
      </div>
    </div>
  );

  return (
    <section className="g-panel" aria-labelledby="guide-export-title" aria-busy={busy}>
      <div className="g-between"><h2 id="guide-export-title">生成学习笔记仓库</h2><span className="g-tag">全新目录</span></div>
      <div className="g-stack">
        <p className="g-muted">将在保存位置下新建文件夹，点击“生成新仓库”后才会写入。</p>
        <p className="g-warn">新文件夹必须在当前项目和已有仓库之外；若同名文件夹已存在会拒绝生成，不会覆盖任何内容。</p>
        <div><label className="g-label" htmlFor="guide-export-parent">保存位置</label>
          <div className="g-row">
            <input id="guide-export-parent" className="g-path g-fill" type="text" value={parent} placeholder="选择或填写现有文件夹的完整路径" autoComplete="off" spellCheck={false} disabled={busy} onChange={(event) => setParent(event.target.value)} />
            <button type="button" className="g-button" disabled={busy} onClick={chooseFolder}><AppIcon name="folder" />选择文件夹</button>
          </div>
        </div>
        <div><label className="g-label" htmlFor="guide-export-name">新文件夹名称</label>
          <div className="g-row"><input id="guide-export-name" className="g-fill" type="text" value={name} autoComplete="off" disabled={busy} onChange={(event) => setName(event.target.value)} /></div>
        </div>
        {error && <p className="g-error" role="alert">{error}</p>}
        <div className="g-actions">
          <button type="button" className="g-button g-primary" disabled={busy} onClick={generate}><AppIcon name="book" />生成新仓库</button>
          <button type="button" className="g-button" disabled={busy} onClick={onBack}><AppIcon name="arrow" />返回草稿</button>
        </div>
      </div>
    </section>
  );
}
