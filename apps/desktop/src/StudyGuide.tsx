import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Page } from "./appTypes";
import type { Workbench } from "./useWorkbench";
import type { CorpusWorkbench } from "./useCorpus";
import type { CompileWorkbench } from "./useCompile";
import type { CorpusPreflight } from "./corpusTypes";
import type { CompileScope } from "./compileTypes";
import { localError, type ProjectSummary } from "./workbenchTypes";
import { isCompileActive, stoppedWithDraft } from "./compileTypes";
import { projectSuggestion } from "./guideFilename";
import GuidePick from "./GuidePick";
import GuideFile from "./GuideFile";
import GuideProject from "./GuideProject";
import GuideHistory from "./GuideHistory";
import GuidePrimer from "./GuidePrimer";
import GuideSteps from "./GuideSteps";
import GuideSource from "./GuideSource";
import GuideRun from "./GuideRun";
import { copyRunScope } from "./guideRange";
import GuideReader from "./GuideReader";
import GuideExport from "./GuideExport";
import ChapterReader from "./ChapterReader";
import {chapter,validateBook,type Book} from "./chapterModel";

type FileChoice = { path: string; info: CorpusPreflight };
type View = { step: "home" } | { step: "import"; file: FileChoice } |
  { step: "scope"; owner: string; sourceId: string } |
  { step: "run" | "read" | "export"; owner: string; runId: string };
export type GuideTarget = { project: ProjectSummary; runId: string };
type Props = { target: GuideTarget | null; visible: boolean; workbench: Workbench; corpus: CorpusWorkbench;
  compile: CompileWorkbench; navigate: (page: Page) => void; };
const home = { step: "home" } as const;

function projectKey(project: ProjectSummary | null) {
  return project ? JSON.stringify([project.path, project.project_id]) : "";
}

export default function StudyGuide({ target, visible, workbench: w, corpus, compile: c, navigate }: Props) {
  const consumed = useRef<GuideTarget | null>(null);
  const [reading,setReading]=useState<{book:Book;owner:string;runId?:string}|null>(null);
  const startup=useRef(false);
  const [view, setView] = useState<View>(home);
  const [error, setError] = useState("");
  const [action, setAction] = useState("");
  const [pending, setPending] = useState<{owner: string; file: FileChoice} | null>(null);
  const pendingRef = useRef<typeof pending>(null);
  const lock = useRef(false);
  const header = useRef<HTMLDivElement>(null);
  const owner = projectKey(w.project);
  const activeView = "owner" in view && view.owner !== owner ? home : view;
  const source = activeView.step === "scope" && activeView.sourceId === corpus.selected?.source_id ? corpus.selected : null;
  const run = "runId" in activeView && activeView.runId === c.selected?.run_id ? c.selected : null;
  const busy = !!action || !!pending || w.projectBusy || !!corpus.inputBusy || !!c.busy;
  const form = w.projectForm;
  const ready = !!w.project || (form.mode === "open" ? !!form.path.trim() : !!form.parent.trim() && !!form.name.trim());

  useEffect(() => {
    if (activeView !== view) setView(home);
  }, [activeView, view]);
  useEffect(() => {
    if (!target || consumed.current === target || !visible) return;
    consumed.current = target;
    if (projectKey(target.project) !== owner || c.selected?.run_id !== target.runId) return;
    setView({step:"run", owner, runId:target.runId});
    setError("");
  }, [visible, target, owner, c.selected?.run_id]);
  useEffect(() => {
    if (!visible || activeView.step === "home") return;
    header.current?.focus({preventScroll: true});
    header.current?.closest("main")?.scrollTo({top: 0});
  }, [visible, activeView.step]);

  // A quick project open can render before operate() releases its lock.
  // Consume exactly one click after both the operation and the corpus reset finish.
  useEffect(() => {
    if (!pending || pending !== pendingRef.current || action || !corpus.projectReady) return;
    pendingRef.current = null;
    setPending(null);
    if (pending.owner !== owner) {
      setError("项目已切换，请确认当前项目后再导入。");
      return;
    }
    void operate("正在本机保存 PDF…", async () => {
      const input = await corpus.importPdf(pending.file);
      if (input) setView({step:"scope", sourceId:input.source_id, owner});
    });
  }, [pending, owner, action, corpus.projectReady]);

  async function operate(label: string, work: () => Promise<void>) {
    if (lock.current) return;
    lock.current = true;
    setError(""); setAction(label);
    try { await work(); }
    catch (cause) { setError(localError(cause)); }
    finally { lock.current = false; setAction(""); }
  }
  function openChapter(kind:"pick"|"launch"|"offline"){
    const expected=kind==="offline"?run:null;
    if(kind==="offline"&&!expected)return;
    void operate("正在从原项目核对学习笔记和引文…",async()=>{
      const result=await chapter<Book|null>(expected?
        {kind,project:w.project!.path,run_id:expected.run_id,revision:expected.ir_revision}:{kind});
      if(result){
        const book=validateBook(result);
        if(expected&&(book.run.run_id!==expected.run_id||book.run.ir_revision!==expected.ir_revision))throw Error("项目或版本已变更。");
        setReading({book,owner,runId:expected?.run_id});
      }
    });
  }
  useEffect(()=>{
    if(!startup.current&&"__NOETOME_CHAPTER__" in window){
      startup.current=true;openChapter("launch");
    }
  },[]);
  const validBook=reading&&reading.owner===owner&&(!reading.runId||
    (reading.runId===run?.run_id&&reading.book.run.ir_revision===run.ir_revision&&!isCompileActive(run)));
  useEffect(()=>{
    if(reading&&!validBook){
      void chapter({kind:"close",token:reading.book.token}).catch(()=>{});
      setReading(null);
    }
  },[reading,validBook]);
  function closeChapter(){
    if(reading)void chapter({kind:"close",token:reading.book.token}).catch(()=>{});
    setReading(null);
  }
  function pick(path?: string) {
    void operate("正在检查本地 PDF…", async () => {
      const selection = path ?? await invoke<string | null>("corpus_pick");
      if (!selection) return;
      const info = await invoke<CorpusPreflight>("corpus_preflight", {path:selection});
      if (!w.project) w.setProjectForm(previous => ({
        ...previous, mode:"create", name:projectSuggestion(selection), error:"", notice:"",
      }));
      setView({step:"import", file:{path:selection, info}});
    });
  }
  function approveImport(file: FileChoice) {
    if (file.info.status !== "ready" || file.info.password_required || !ready) return;
    void operate("正在打开学习项目…", async () => {
      const next = w.project ?? await w.openProject();
      if (next) {
        pendingRef.current = {owner:projectKey(next), file};
        setPending(pendingRef.current);
      }
    });
  }
  function create(scope: CompileScope) {
    if (!source || scope.sources.length !== 1 || scope.sources[0].source_id !== source.source_id) return;
    void operate("正在保存选页范围…", async () => {
      const saved = await c.create([source.source_id], scope);
      if (saved) setView({step:"run", owner, runId:saved.run_id});
    });
  }
  function recreate() {
    if (!run || run.bound_provider?.metered || busy || !corpus.projectReady) return;
    const scope = copyRunScope(run, corpus.sources);
    if (!scope) {
      setError("原资料或页码范围已变化，未建立任务。请到「资料」重新选择。");
      return;
    }
    void operate("正在核对原件和页码…", async () => {
      const saved = await c.create(scope.sources.map(s => s.source_id), scope);
      if (saved) selectRun(saved.run_id);
    });
  }
  function selectRun(runId: string) {
    c.select(runId); setView({step:"run", owner, runId}); setError("");
  }
  function onRead() {
    if (!run) return;
    c.changeQuery("atoms", ""); setView({step:"read", owner, runId:run.run_id});
  }
  function onExport() {
    if (run) setView({step:"export",owner,runId:run.run_id});
  }
  function goHome() {
    setView(home); setError(""); header.current?.closest("main")?.scrollTo({top:0});
  }
  if(reading&&validBook)return <div className="guide g-wide" hidden={!visible} data-view="chapter">
    <ChapterReader book={reading.book} key={reading.book.token} visible={visible} back={closeChapter}/>
  </div>;
  const atHome = activeView.step === "home";
  const file = activeView.step === "import" ? activeView.file : null;
  const messages = new Set([error, ...(!run ? [corpus.error, corpus.listError, c.error, form.error] : [])].filter(Boolean));
  const runBusy = run && (isCompileActive(run) || c.runningIds.includes(run.run_id));
  return <div className={`guide${activeView.step === "read" ? " g-wide" : ""}`} hidden={!visible} data-view={activeView.step}>
    <div ref={header} tabIndex={-1} className="g-head">
      {activeView.step !== "home" && <>
        <button className="g-link" aria-label="返回工作台" disabled={busy} onClick={goHome}>返回工作台</button>
        <GuideSteps step={activeView.step === "run" && run && !runBusy && run.atoms > 0 && (stoppedWithDraft(run) || run.status === "needs_review" || run.status === "completed") ? "read" : activeView.step}/>
      </>}
    </div>
    {action && <p className="g-muted" role="status">{action}</p>}
    {[...messages].map(message => <p role="alert" className="g-error" key={message}>{message}</p>)}
    {atHome && <>
      <div className="g-between ch-open">
        <button type="button" className="g-button g-primary" disabled={busy} onClick={()=>openChapter("pick")}>打开学习笔记</button>
        <span className="g-muted">选择可信的本地阅读入口，直接阅读已编排的主题。</span>
      </div>
      <GuidePick onPick={pick} busy={busy} />
      <GuideHistory runs={c.runs} sources={corpus.sources} disabled={busy} onRun={selectRun}
        onSource={sourceId => { corpus.selectSource(sourceId); setView({step:"scope", sourceId, owner}); setError(""); }}
        onAll={() => navigate("tasks")} />
      {c.runs.length + corpus.sources.length === 0 && <GuidePrimer/>}
      <div className="g-row g-shortcuts">
        <button className="g-link" disabled={busy} onClick={() => navigate("project")}>{w.project ? "切换项目" : "打开已有项目"}</button>
        <button className="g-link" onClick={() => navigate("model")}>模型与预算</button>
        <button className="g-link" onClick={() => navigate("runtime")}>离线自检</button>
      </div>
    </>}
    {file && <>
      <GuideFile path={file.path} info={file.info} onPick={() => pick()} busy={busy}/>
      {file.info.status === "ready" && !file.info.password_required && <>
        <GuideProject workbench={w} disabled={busy} />
        <div className="g-actions">
          <button className="g-button g-primary" disabled={busy || !ready} onClick={() => approveImport(file)}>
            {w.project ? "导入并解析" : form.mode === "create" ? "创建并导入" : "打开并导入"}
          </button>
          {w.project && <button className="g-link" disabled={busy} onClick={() => navigate("project")}>切换项目</button>}
          <span className="g-muted">只在本机保存和解析，下一步选择页码。</span>
        </div>
      </>}
    </>}
    {source && <GuideSource key={owner + source.source_id} c={corpus} source={source} busy={busy}
      onCreate={create} onInspect={() => navigate("sources")} />}
    {!atHome && !file && !run && !source && <p role="status" className="g-warn">当前选择已变更或尚未载入，请回工作台重新选择。</p>}
    {run && (activeView.step === "run" || runBusy) && <GuideRun key={owner + run.run_id} run={run} c={c}
      visible={visible} project={w.project!.path} onChapter={()=>openChapter("offline")} onRead={onRead} onExport={onExport}
      onDetails={() => navigate("tasks")} onModel={() => navigate("model")} />}
    {run && !runBusy && activeView.step === "run" && !run.bound_provider?.metered && run.status !== "cancelled" &&
      <details className="g-panel" key={run.run_id}>
        <summary className="g-link">用原页码新建任务</summary>
        <p className="g-muted">保留这份旧记录。新任务按当前服务和最新资料版本建立，不设用量上限。确认发送后会重新整理所选的 {run.selected_pages} 页，已处理过的页面也会重新计费。</p>
        <button className="g-button" disabled={busy || !corpus.projectReady} onClick={recreate}>仅建立任务，暂不发送</button>
      </details>}
    {run && !runBusy && activeView.step === "read" && <GuideReader key={owner + run.run_id + run.ir_revision}
      c={c} run={run} onExport={onExport} onBack={() => selectRun(run.run_id)} />}
    {run && !runBusy && activeView.step === "export" && <GuideExport key={owner + run.run_id + run.ir_revision}
      project={w.project!.path} run={run} onBack={onRead} />}
  </div>;
}
