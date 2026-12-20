import { useEffect, useRef, useState } from "react";
import AppIcon from "./AppIcon";
import type { Page, Theme } from "./appTypes";
import type { ProjectSummary } from "./workbenchTypes";
import { pdfName } from "./guideFilename";

const pageLabels: Record<Page, string> = {
  workspace: "工作台", project: "项目", sources: "资料", tasks: "任务中心", model: "模型与预算",
  runtime: "运行检查", appearance: "外观设置", window: "窗口设置", about: "关于 Noetome",
};
const navGroups: { id: string; title: string; pages: readonly Page[] }[] = [
  { id: "study", title: "学习", pages: ["workspace", "project", "sources", "tasks"] },
  { id: "tools", title: "工具", pages: ["model", "runtime"] },
];
const railPages = navGroups.flatMap((group) => group.pages);
const pageIcons = {
  workspace: "home", project: "folder", sources: "book", tasks: "queue", model: "compose", runtime: "pulse",
  appearance: "settings", window: "settings", about: "more",
} as const;

interface AppSidebarProps {
  page: Page;
  visible: boolean;
  recentPages: Page[];
  theme: Theme;
  onNavigate: (page: Page) => void;
  onToggleTheme: () => void;
  project: ProjectSummary | null;
}

export default function AppSidebar({ page, visible, recentPages, theme, onNavigate, onToggleTheme, project }: AppSidebarProps) {
  const [searchVisible, setSearchVisible] = useState(false);
  const [query, setQuery] = useState("");
  const [recentOpen, setRecentOpen] = useState(false);
  const searchRef = useRef<HTMLInputElement>(null);
  const searchButtonRef = useRef<HTMLButtonElement>(null);
  const search = query.trim().toLocaleLowerCase();
  const matches = (target: Page) => pageLabels[target].toLocaleLowerCase().includes(search);
  const results = (Object.keys(pageLabels) as Page[]).filter(matches);
  const recent = recentPages.filter((target, index, list) => list.indexOf(target) === index && matches(target)).slice(0, 5);
  const inSettings = page === "appearance" || page === "window";
  const themeLabel = theme === "light" ? "切换到暗色" : "切换到亮色";
  const projectName = project ? pdfName(project.path) || "当前项目" : "";

  useEffect(() => {
    if (searchVisible && visible) searchRef.current?.focus();
  }, [searchVisible, visible]);

  function closeSearch() {
    setSearchVisible(false);
    setQuery("");
    searchButtonRef.current?.focus();
  }

  function navButton(target: Page) {
    const active = page === target;
    return <button key={target} type="button" className={`nav-item${active ? " is-active" : ""}`} aria-current={active ? "page" : undefined} onClick={() => onNavigate(target)}><AppIcon name={pageIcons[target]} filled={active} /><span>{pageLabels[target]}</span></button>;
  }

  function railButton(target: Page, label = pageLabels[target], active = page === target, icon = pageIcons[target]) {
    return <button key={target} type="button" className={`rail-button${active ? " is-active" : ""}`} aria-label={label} title={label} aria-current={active ? "page" : undefined} onClick={() => onNavigate(target)}><AppIcon name={icon} filled={active} /></button>;
  }

  return (
    <>
      {!visible && (
        <nav className="activity-rail" aria-label="快捷导航">
          <div className="rail-top">{railPages.map((target) => railButton(target))}</div>
          <div className="rail-bottom">
            {railButton("about")}
            <button type="button" className="rail-button theme-toggle" aria-label={themeLabel} title={themeLabel} onClick={onToggleTheme}><AppIcon name={theme === "light" ? "moon" : "sun"} /></button>
            {railButton("appearance", "设置", inSettings, "settings")}
          </div>
        </nav>
      )}
      <aside id="app-sidebar" className="sidebar" aria-label="应用导航" hidden={!visible}>
        <header className="sidebar-heading">
          <a className="brand" href="#workspace" aria-label="Noetome 工作台" onClick={(event) => { event.preventDefault(); onNavigate("workspace"); }}><span className="g-brand-mark"><AppIcon name="book" /></span><span>Noetome</span></a>
          <button type="button" className={`sidebar-tool${searchVisible ? " is-active" : ""}`} aria-label="搜索导航" title="搜索导航" aria-expanded={searchVisible} aria-controls="navigation-search" ref={searchButtonRef} onClick={() => searchVisible ? closeSearch() : setSearchVisible(true)}><AppIcon name="search" /></button>
        </header>
        {searchVisible && <div className="sidebar-search"><input id="navigation-search" type="search" aria-label="搜索导航页面" placeholder="搜索导航…" ref={searchRef} value={query} onChange={(event) => setQuery(event.target.value)} onKeyDown={(event) => { if (event.key === "Escape") { event.preventDefault(); closeSearch(); } }} /></div>}
        <div className="sidebar-scroll">
          {!search && project && <button type="button" className="g-project-chip" title={project.path} onClick={() => onNavigate("project")}><AppIcon name="folder" /><span className="g-fill">{projectName}</span></button>}
          {search ? (
            <section className="sidebar-section" aria-labelledby="search-results-heading">
              <h2 id="search-results-heading" className="nav-section-label">搜索结果</h2>
              {results.length > 0 ? <nav aria-label="搜索结果">{results.map((target) => navButton(target))}</nav> : <p role="status" className="g-muted">没有匹配的页面</p>}
            </section>
          ) : (
            <>
              {navGroups.map((group) => (
                <section key={group.id} className="sidebar-section" aria-labelledby={`${group.id}-heading`}>
                  <h2 id={`${group.id}-heading`} className="nav-section-label">{group.title}</h2>
                  <nav aria-label={`${group.title}导航`}>{group.pages.map((target) => navButton(target))}</nav>
                </section>
              ))}
              {recent.length > 0 && (
                <section className="sidebar-section g-recent" aria-labelledby="recent-heading">
                  <div className="g-between">
                    <h2 id="recent-heading" className="nav-section-label">最近访问</h2>
                    <button type="button" className="g-link" aria-label={recentOpen ? "收起最近访问" : "展开最近访问"} aria-expanded={recentOpen} aria-controls="recent-pages" onClick={() => setRecentOpen((open) => !open)}>{recentOpen ? "收起" : "展开"}</button>
                  </div>
                  <nav id="recent-pages" aria-label="最近访问" hidden={!recentOpen}>{recent.map((target) => navButton(target))}</nav>
                </section>
              )}
            </>
          )}
        </div>
        <footer className="g-nav-footer">
          {navButton("about")}
          <button type="button" className="nav-item" onClick={onToggleTheme}><AppIcon name={theme === "light" ? "moon" : "sun"} /><span>{themeLabel}</span></button>
          <button type="button" className={`nav-item${inSettings ? " is-active" : ""}`} aria-current={inSettings ? "page" : undefined} onClick={() => onNavigate("appearance")}><AppIcon name="settings" filled={inSettings} /><span>设置</span></button>
        </footer>
      </aside>
    </>
  );
}
