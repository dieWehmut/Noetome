import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import type { CompileRun } from "./compileTypes";

const size = 12;
type Row = { unit_id: string; source_id: string; page_number: number; codes: string[] };
type Batch = { schema_version: number; run_id: string; kind: string; limit: number; offset: number; total: number; items: Row[] };

function explain(code: string) {
  switch (code) {
    case "COMPILE_NO_ATOMS": return "模型未给出知识点，请对照原页检查遗漏";
    case "COMPILE_BUDGET_STOP": return "旧任务触发用量限制，未保存该次结果";
    case "COMPILE_NOT_SENT": return "未发送到模型";
    case "COMPILE_SERVICE_STOP": return "模型服务拒绝请求";
    case "COMPILE_EVIDENCE": return "引文与原文无法对应";
    case "EXTRACT_TIMEOUT": return "未及时收到完整回复";
    default: return code ? `未通过处理（${code}）` : "未生成可用内容";
  }
}

function checked(data: Batch, run: CompileRun, offset: number) {
  if (data.schema_version !== 1 || data.run_id !== run.run_id || data.kind !== "failed_units" ||
      data.offset !== offset || data.limit !== size || data.total !== run.units_failed ||
      !Array.isArray(data.items) || data.items.length !== Math.min(size, data.total - offset)) throw Error();
  return data.items.map(row => {
    const src = run.sources.find(s => s.source_id === row.source_id);
    const n = row.page_number;
    if (!src || !row.unit_id || !Array.isArray(row.codes) || !row.codes.every(code => typeof code === "string") ||
        !Number.isSafeInteger(n) || n < 1 || n > src.physical_pages ||
        (src.page_ranges && !src.page_ranges.some(r => n >= r.start_page && n <= r.end_page))) throw Error();
    return { id: row.unit_id, page: n, title: run.sources.length > 1 ? src.display_name : "",
      text: row.codes.length ? row.codes.map(explain).join("，") : explain("") };
  });
}

export default function GuideFailures({project, run, visible}: {project: string; run: CompileRun; visible: boolean}) {
  const [open, setOpen] = useState(false);
  const [start, setStart] = useState(0);
  const [reload, setReload] = useState(0);
  const offset = start < run.units_failed ? start : 0;
  const key = JSON.stringify([project,run.run_id,run.units_failed,run.attempts,offset,reload]);
  const [page, setPage] = useState<{key:string; rows:ReturnType<typeof checked> | null} | null>(null);
  useEffect(() => {
    if (!open || !visible) return;
    let keep = true;
    void invoke<Batch>("compile_query", {project,runId:run.run_id,kind:"failed_units",offset,limit:size,search:""})
      .then(data => { if (keep) setPage({key,rows:checked(data,run,offset)}); })
      .catch(() => { if (keep) setPage({key,rows:null}); });
    return () => { keep = false; };
  }, [key, open, visible]);
  return <details className="g-panel" onToggle={event => setOpen(event.currentTarget.open)}>
    <summary className="g-link">查看未生成内容的片段（{run.units_failed}）</summary>
    {open && <div className="g-stack">
      {page?.key !== key ? <p role="status">正在核对原页…</p> : page.rows === null ?
        <p role="alert">暂时无法核对任务记录。<button className="g-link" onClick={() => setReload(n => n+1)}>重新读取</button></p> :
        <ul>{page.rows.map(row => <li key={row.id}>{row.title} 第 {row.page} 页 · {row.text}</li>)}</ul>}
      {run.units_failed > size && <div className="g-actions">
        <button className="g-button" disabled={!offset} onClick={() => setStart(offset-size)}>上一组</button>
        <span>{offset+1}–{Math.min(offset+size,run.units_failed)} / {run.units_failed}</span>
        <button className="g-button" disabled={offset+size >= run.units_failed} onClick={() => setStart(offset+size)}>下一组</button>
      </div>}
      <p className="g-muted">此处只读取当前失败记录，不会再次调用模型。请按 PDF 物理页码核对。</p>
    </div>}
  </details>;
}
