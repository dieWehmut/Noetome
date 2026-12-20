import { pdfName } from "./guideFilename";
import type { Workbench } from "./useWorkbench";

export default function GuideProject({ workbench, disabled }: { workbench: Workbench; disabled: boolean }) {
  const { project, projectForm: form, setProjectForm, projectBusy } = workbench;
  const creating = form.mode === "create";
  const locked = disabled || projectBusy;
  const directory = creating ? form.parent : form.path;
  const update = (patch: Partial<typeof form>) =>
    setProjectForm((previous) => ({ ...previous, ...patch, error: "", notice: "" }));

  return (
    <section className="g-panel" aria-labelledby="guide-project-title">
      <div className="g-stack">
        <div>
          <h2 id="guide-project-title">{project ? "当前项目" : "选择项目"}</h2>
          {!project && <p className="g-muted">导入前新建项目，或选择已有项目。</p>}
        </div>
        {project ? (
          <div className="g-stack">
            <h3>{pdfName(project.path)}</h3>
            <details>
              <summary>查看完整路径</summary>
              <p className="g-path">{project.path}</p>
            </details>
          </div>
        ) : (
          <div className="g-stack">
            <div className="g-row" role="group" aria-label="项目方式">
              <button type="button" className={creating ? "g-button g-primary" : "g-button"} disabled={locked} aria-pressed={creating} onClick={() => update({ mode: "create" })}>新建项目</button>
              <button type="button" className={!creating ? "g-button g-primary" : "g-button"} disabled={locked} aria-pressed={!creating} onClick={() => update({ mode: "open" })}>打开已有项目</button>
            </div>
            <div className="g-stack">
              <label className="g-label" htmlFor="guide-project-directory">{creating ? "项目保存位置" : "项目目录"}</label>
              <div className="g-row">
                <input
                  id="guide-project-directory"
                  className="g-fill"
                  type="text"
                  spellCheck={false}
                  disabled={locked}
                  value={directory}
                  placeholder={creating ? "选择保存项目的文件夹" : "选择或填写项目目录"}
                  onChange={(event) => update(creating ? { parent: event.target.value } : { path: event.target.value })}
                />
                <button type="button" className="g-button" disabled={locked} onClick={() => void workbench.pickProjectDirectory()}>
                  {creating ? "选择文件夹" : "选择项目目录"}
                </button>
              </div>
            </div>
            {creating && (
              <div className="g-stack">
                <label className="g-label" htmlFor="guide-project-name">项目名称</label>
                <input id="guide-project-name" type="text" disabled={locked} value={form.name} onChange={(event) => update({ name: event.target.value })} />
              </div>
            )}
            <p className="g-muted">{creating ? "原件副本和整理进度都会保存在这个新项目里。" : "将打开该目录中已有的项目。"}</p>
          </div>
        )}
      </div>
    </section>
  );
}
