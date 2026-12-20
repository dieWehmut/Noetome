import { useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import AppMenuBar from "./AppMenuBar";
import type { AppMenu } from "./AppMenuBar";
import AppSidebar from "./AppSidebar";
import AppProject from "./AppProject";
import AppSources from "./AppSources";
import StudyGuide, { type GuideTarget } from "./StudyGuide";
import AppTasks from "./AppTasks";
import AppSettings from "./AppSettings";
import Icon from "./AppIcon";
import useThemePreference from "./useThemePreference";
import type { Page } from "./appTypes";
import useWorkbench from "./useWorkbench";
import useCorpus from "./useCorpus";
import useCompile from "./useCompile";
import AppCompile from "./AppCompile";
import StudyDraft, { DraftPause } from "./StudyDraft";
import { useStudyDraft } from "./StudyDraftState";
import "./StudyDraft.css";
import DraftReader from "./DraftReader";

type Phase = "idle" | "running" | "success" | "error";
type PreviewOption = "help" | "version";
const sidebarOverlayQuery = "(max-width: 850px)";

interface RuntimeInfo {
  app_version: string;
  cli_version: string;
  target: string;
  capabilities: string[];
  cli_help: string;
}

interface Preview {
  phase: Phase;
  option?: PreviewOption;
  output: string;
  error: string;
}

const pages: { id: Page; label: string; icon: "home" | "folder" | "queue" | "pulse" | "info" | "settings" }[] = [
  { id: "workspace", label: "工作台", icon: "home" },
  { id: "project", label: "项目", icon: "folder" },
  { id: "sources", label: "资料", icon: "folder" },
  { id: "tasks", label: "任务中心", icon: "queue" },
  { id: "runtime", label: "运行检查", icon: "pulse" },
  { id: "appearance", label: "设置", icon: "settings" },
  { id: "about", label: "关于", icon: "info" },
];

function errorText(error: unknown) {
  if (!isTauri()) return "DESKTOP_IPC_ERROR：当前预览没有桌面运行环境。请在已安装的 Noetome 中运行检查。";
  const detail = typeof error === "string" ? error : error instanceof Error ? error.message : "本地组件没有返回可用结果。";
  return `DESKTOP_IPC_ERROR：${detail} 请重新打开 Noetome 后重试。`;
}

function StateBadge({ phase }: { phase: Phase }) {
  const labels = { idle: "未运行", running: "检查中", success: "连接正常", error: "检查失败" };
  return <span className={`state-badge state-${phase}`}><span className="state-dot" />{labels[phase]}</span>;
}

export default function App() {
  const [history, setHistory] = useState<{ entries: Page[]; index: number }>({ entries: ["workspace"], index: 0 });
  const page = history.entries[history.index];
  const inSettings = page === "appearance" || page === "window" || page === "model" || page === "about";
  const workbench = useWorkbench();
  const corpus = useCorpus(workbench.project);
  const compile = useCompile(workbench.project);
  const [guideTarget, setGuideTarget] = useState<GuideTarget | null>(null);
  const [draftView, setDraftView] = useState(false);
  const draft = useStudyDraft(page === "tasks" && draftView);
  const [sourceView, setSourceView] = useState<"pdf" | "legacy">("pdf");
  const theme = useThemePreference();
  const recentPages = [...new Set(history.entries.slice(0, history.index + 1).reverse())].slice(0, 5);
  const [sidebarVisible, setSidebarVisible] = useState(() => !window.matchMedia(sidebarOverlayQuery).matches);
  const showSidebar = sidebarVisible && !inSettings;
  const [focusTarget, setFocusTarget] = useState<{ id: string; request: number } | null>(null);
  const mainRef = useRef<HTMLElement>(null);
  const [hasSelection, setHasSelection] = useState(false);
  const [editFeedback, setEditFeedback] = useState<{ message: string; error: boolean } | null>(null);
  const [runtimePhase, setRuntimePhase] = useState<Phase>("idle");
  const [runtimeInfo, setRuntimeInfo] = useState<RuntimeInfo | null>(null);
  const [runtimeError, setRuntimeError] = useState("");
  const [preview, setPreview] = useState<Preview>({ phase: "idle", output: "", error: "" });

  useEffect(() => {
    if (page === "model") void workbench.refreshModel();
  }, [page]);

  function requestFocus(id = "main-content") {
    if (window.matchMedia(sidebarOverlayQuery).matches) setSidebarVisible(false);
    setFocusTarget((previous) => ({ id, request: (previous?.request ?? 0) + 1 }));
  }

  function navigate(target: Page, focusId = "main-content") {
    setHistory((previous) => {
      if (previous.entries[previous.index] === target) return previous;
      const entries = [...previous.entries.slice(0, previous.index + 1), target].slice(-64);
      return { entries, index: entries.length - 1 };
    });
    setEditFeedback(null);
    requestFocus(focusId);
  }

  function moveHistory(direction: -1 | 1) {
    const next = history.index + direction;
    if (next < 0 || next >= history.entries.length) return;
    setHistory((previous) => ({ ...previous, index: previous.index + direction }));
    setEditFeedback(null);
    requestFocus();
  }

  useEffect(() => {
    if (!focusTarget) return;
    const target = document.getElementById(focusTarget.id) ?? mainRef.current;
    target?.focus({ preventScroll: true });
    if (target === mainRef.current) mainRef.current?.scrollTo({ top: 0 });
    else target?.scrollIntoView({ block: "start" });
  }, [page, focusTarget]);

  useEffect(() => {
    const media = window.matchMedia(sidebarOverlayQuery);
    function closeOverlay(event: MediaQueryListEvent) {
      if (!event.matches) return;
      if (document.getElementById("app-sidebar")?.contains(document.activeElement)) {
        mainRef.current?.focus({ preventScroll: true });
      }
      setSidebarVisible(false);
    }
    media.addEventListener("change", closeOverlay);
    return () => media.removeEventListener("change", closeOverlay);
  }, []);

  function toggleSidebar() {
    if (inSettings) return;
    if (sidebarVisible && document.getElementById("app-sidebar")?.contains(document.activeElement)) {
      mainRef.current?.focus({ preventScroll: true });
    }
    setSidebarVisible((visible) => !visible);
  }

  function selectedMainText() {
    const selection = window.getSelection();
    if (!selection || selection.isCollapsed || !mainRef.current || !selection.rangeCount) return "";
    const range = selection.getRangeAt(0);
    if (!mainRef.current.contains(range.startContainer) || !mainRef.current.contains(range.endContainer)) return "";
    return selection.toString();
  }

  useEffect(() => {
    function updateSelection() { setHasSelection(selectedMainText().length > 0); }
    document.addEventListener("selectionchange", updateSelection);
    return () => document.removeEventListener("selectionchange", updateSelection);
  }, []);

  function selectAllContent() {
    const main = mainRef.current;
    const selection = window.getSelection();
    if (!main || !selection) return;
    if (window.matchMedia(sidebarOverlayQuery).matches) setSidebarVisible(false);
    main.focus({ preventScroll: true });
    const range = document.createRange();
    range.selectNodeContents(main);
    selection.removeAllRanges();
    selection.addRange(range);
    setHasSelection(selectedMainText().length > 0);
  }

  async function copySelectedContent() {
    const text = selectedMainText();
    if (!text) {
      setEditFeedback({ message: "请先选中当前内容中需要复制的文字。", error: true });
      return;
    }
    try {
      if (!navigator.clipboard?.writeText) throw new Error("当前环境不支持剪贴板写入。请使用系统复制快捷键。");
      await navigator.clipboard.writeText(text);
      setEditFeedback({ message: "已复制选中的文字。", error: false });
    } catch (cause) {
      const detail = cause instanceof Error ? cause.message : String(cause);
      setEditFeedback({ message: `复制失败：${detail}`, error: true });
    }
  }

  async function checkRuntime() {
    setRuntimePhase("running");
    setRuntimeError("");
    setRuntimeInfo(null);
    try {
      const result = await invoke<RuntimeInfo>("runtime_info");
      setRuntimeInfo(result);
      setRuntimePhase("success");
    } catch (error) {
      setRuntimeError(errorText(error));
      setRuntimePhase("error");
    }
  }

  async function runPreview(option: PreviewOption) {
    if (preview.phase === "running") return;
    setPreview({ phase: "running", option, output: "", error: "" });
    try {
      const output = await invoke<string>("cli_preview", { option });
      setPreview({ phase: "success", option, output, error: "" });
    } catch (error) {
      setPreview({ phase: "error", option, output: "", error: errorText(error) });
    }
  }

  const menus: AppMenu[] = [
    { label: "File", actions: [
      { id: "workspace", label: "工作台", onSelect: () => navigate("workspace") },
      { id: "project", label: "项目", onSelect: () => navigate("project") },
      { id: "sources", label: "资料", onSelect: () => navigate("sources") },
      { id: "tasks", label: "任务中心", onSelect: () => navigate("tasks") },
      { id: "runtime", label: "运行检查", onSelect: () => navigate("runtime") },
      { id: "appearance", label: "设置", onSelect: () => navigate("appearance") },
      { id: "settings", label: "窗口设置", onSelect: () => navigate("window", "window-settings-title") },
      { id: "model", label: "模型与预算", onSelect: () => navigate("model", "model-settings-title") },
    ] },
    { label: "Edit", actions: [
      { id: "select-all", label: "全选", onSelect: selectAllContent },
      { id: "copy", label: "复制", disabled: !hasSelection, onSelect: () => void copySelectedContent() },
    ] },
    { label: "View", actions: [
      { id: "sidebar", label: "显示侧栏", checked: showSidebar, disabled: inSettings, onSelect: toggleSidebar },
      ...pages.map((item) => ({ id: item.id, label: item.label, onSelect: () => navigate(item.id) })),
    ] },
    { label: "Help", actions: [
      { id: "help", label: "查看帮助", disabled: preview.phase === "running", onSelect: () => { navigate("runtime", "command-title"); void runPreview("help"); } },
      { id: "version", label: "查看版本", disabled: preview.phase === "running", onSelect: () => { navigate("runtime", "command-title"); void runPreview("version"); } },
      { id: "about", label: "关于 Noetome", onSelect: () => navigate("about") },
    ] },
  ];

  return (
    <div className="app-layout" data-page={page}>
      <AppMenuBar canGoBack={history.index > 0} canGoForward={history.index < history.entries.length - 1} sidebarVisible={showSidebar} sidebarDisabled={inSettings} onBack={() => moveHistory(-1)} onForward={() => moveHistory(1)} onToggleSidebar={toggleSidebar} menus={menus} />
      <div className="app-body">
      <AppSidebar page={page} visible={showSidebar} recentPages={recentPages} theme={theme.theme} project={workbench.project} onNavigate={navigate} onToggleTheme={() => theme.setTheme(theme.theme === "light" ? "dark" : "light")} />

      <div className="main-layout">
        <main id="main-content" className="main-content" tabIndex={-1} ref={mainRef}>
          {draft.running && page !== "tasks" && <div className="draft-away">
            <button className="text-button" onClick={() => navigate("tasks")}>返回主题草稿</button>
            <DraftPause draft={draft} />
          </div>}
          {theme.error && <p className="error-message theme-feedback" role="alert">{theme.error}</p>}
          {editFeedback && <p className={editFeedback.error ? "error-message edit-feedback" : "edit-feedback"} role={editFeedback.error ? "alert" : "status"}>{editFeedback.message}</p>}
          <StudyGuide target={guideTarget} visible={page === "workspace"} workbench={workbench} corpus={corpus} compile={compile}
            navigate={(target) => {
              if (target === "tasks" && !draft.busy) setDraftView(false);
              if (target === "sources") setSourceView("pdf");
              navigate(target);
            }} />
          {page === "project" && <AppProject workbench={workbench} onSources={() => navigate("sources")} />}
          {page === "sources" && <AppSources workbench={workbench} corpus={corpus} view={sourceView} onView={setSourceView} onProject={() => navigate("project")} onModel={() => navigate("model", "model-settings-title")} onCompile={(ids) => {
            navigate("tasks");
            if (draft.busy) return;
            setDraftView(false);
            void compile.create(ids);
          }} />}

          {page === "tasks" && <>
            <div className="draft-tabs" role="group" aria-label="整理方式">
              <button aria-pressed={!draftView} disabled={!!draft.busy} onClick={() => setDraftView(false)}>整理资料与章节</button>
              <button aria-pressed={draftView} onClick={() => setDraftView(true)}>主题草稿</button>
            </div>
            {draftView && draft.reader && <DraftReader doc={draft.reader} onClose={draft.closeReader} confirm={draft.confirmReader} />}
            {draftView ? <StudyDraft draft={draft} /> : <>
              <AppCompile key={JSON.stringify([workbench.project?.project_id, workbench.project?.path])}
                onGuide={(runId) => {
                  if (!workbench.project || compile.selected?.run_id !== runId) return;
                  setGuideTarget({project:workbench.project, runId});
                  navigate("workspace");
                }}
                compile={compile} corpus={corpus} hasProject={!!workbench.project} model={workbench.model} onProject={() => navigate("project")} onSources={() => navigate("sources")} onModel={() => navigate("model", "model-settings-title")} />
              <details className="workflow-record"><summary>查看旧任务与本地自检记录</summary><AppTasks /></details>
            </>}
          </>}

          {page === "runtime" && (
            <>
              <div className="page-heading"><div><p className="eyebrow">LOCAL RUNTIME</p><h1>运行检查</h1><p className="page-description">先用随附样例验证离线环境，也可以查看组件版本。</p></div></div>

              <section className="command-card" aria-labelledby="selftest-title"><div className="command-heading"><div><h2 id="selftest-title">离线安装自检</h2><p>使用随应用提供的作者样例，零网络、零模型调用；与自己的资料整理分别保存。</p></div><button className="button button-secondary" disabled={workbench.sourceBusy !== null} onClick={() => void workbench.runSelfTest()}>{workbench.sourceBusy === "selftest" ? "正在自检…" : "运行离线样例"}</button></div>{workbench.selfTest && <div className="preview-result"><p role="status">{workbench.selfTest.failure ? "离线自检失败" : "离线作者样例自检完成"}</p><p className="workflow-path">{workbench.selfTest.output_root}</p>{workbench.selfTest.vault_path && <p className="workflow-path">样例 Vault：{workbench.selfTest.vault_path}</p>}<details className="workflow-record"><summary>完整离线记录</summary><pre>{JSON.stringify(workbench.selfTest.record, null, 2)}</pre></details></div>}{workbench.selfTestError && <p className="error-message" role="alert">{workbench.selfTestError}</p>}</section>
              <section className="runtime-card" aria-labelledby="runtime-title">
                <div className="runtime-card-heading"><div className="runtime-title"><div className="card-icon"><Icon name="pulse" /></div><div><h2 id="runtime-title">本地运行环境</h2><p>点击检查后读取实际版本和当前能力。</p></div></div><StateBadge phase={runtimePhase} /></div>
                <dl className="runtime-details">
                  <div><dt>桌面应用版本</dt><dd>{runtimeInfo?.app_version ?? "尚未读取"}</dd></div>
                  <div><dt>CLI 版本</dt><dd>{runtimeInfo?.cli_version ?? "尚未读取"}</dd></div>
                  <div><dt>构建目标</dt><dd>{runtimeInfo?.target ?? "尚未读取"}</dd></div>
                  <div><dt>已接入能力</dt><dd>{runtimeInfo ? runtimeInfo.capabilities.join(" · ") : "尚未读取"}</dd></div>
                </dl>
                <div className="runtime-actions"><button className="button button-primary" disabled={runtimePhase === "running"} onClick={checkRuntime}>{runtimePhase === "running" ? "正在检查…" : runtimePhase === "idle" ? "检查连接" : "重新检查"}<Icon name="arrow" /></button><span role="status" aria-live="polite">{runtimePhase === "success" ? "已收到本地 Rust 组件的实际返回结果。" : runtimePhase === "running" ? "正在读取本地运行信息。" : "检查只读取状态，不创建项目或资料。"}</span></div>
                {runtimeError && <p className="error-message" role="alert">{runtimeError}</p>}
              </section>

              <section className="command-card" aria-labelledby="command-title">
                <div className="command-heading"><div><h2 id="command-title" tabIndex={-1}>试运行 CLI</h2><p>显示帮助或版本，结果直接来自本地组件。</p></div><div className="command-actions"><button className="button button-secondary" disabled={preview.phase === "running"} onClick={() => runPreview("help")}>查看帮助</button><button className="button button-secondary" disabled={preview.phase === "running"} onClick={() => runPreview("version")}>查看版本</button></div></div>
                <div className="console-panel"><div className="console-heading"><span><Icon name="terminal" />{preview.option ? `noetome --${preview.option}` : "命令输出"}</span><span className={`console-status ${preview.phase}`} role="status" aria-live="polite">{{ idle: "未运行", running: "运行中", success: "执行成功", error: "执行失败" }[preview.phase]}</span></div><pre aria-label="CLI 运行结果" tabIndex={0}>{preview.phase === "idle" ? "选择上方命令，查看实际输出。" : preview.phase === "running" ? "等待本地组件返回…" : preview.phase === "error" ? preview.error : preview.output}</pre></div>
              </section>
              <section className="scope-note"><span className="scope-marker" aria-hidden="true" /><p>帮助和版本检查不执行资料解析、模型调用或 Vault 写入。</p></section>
            </>
          )}

          {inSettings && <AppSettings section={page as "appearance" | "window" | "model" | "about"} theme={theme.theme} themeSaved={theme.saved} version={runtimeInfo?.app_version} workbench={workbench} onThemeChange={theme.setTheme} onNavigate={navigate} />}

        </main>

        {page !== "workspace" && (compile.runningIds.length > 0 || corpus.runningIds.length > 0) && (
          <footer className="app-footer" aria-live="polite">
            <span>正在解析 {corpus.runningIds.length} 份资料 · 正在整理 {compile.runningIds.length} 个任务</span>
            <button className="text-button" onClick={() => navigate("workspace")}>返回工作台</button>
          </footer>
        )}
      </div>
      </div>
    </div>
  );
}
