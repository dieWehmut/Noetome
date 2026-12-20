import AppIcon from "./AppIcon";
import { pdfName } from "./guideFilename";
import { corpusPageStatusLabel } from "./corpusTypes";
import type { CorpusPreflight } from "./corpusTypes";
type GuideFileProps = { path: string; info: CorpusPreflight; onPick: () => void; busy: boolean };
const fileSize = (bytes: number): string =>
  bytes < 1024 ? `${bytes} B` : bytes < 1024 ** 2 ? `${(bytes / 1024).toFixed(1)} KB` : bytes < 1024 ** 3 ? `${(bytes / 1024 ** 2).toFixed(1)} MB` : `${(bytes / 1024 ** 3).toFixed(2)} GB`;
export default function GuideFile({ path, info, onPick, busy }: GuideFileProps) {
  const needPassword = info.password_required || info.status === "password_required";
  const failed = info.status === "failed" && !needPassword;
  const samples = info.text_sample.slice(0, 4);
  const emptyCount = samples.filter((page) => page.text_characters === 0).length;
  const outline = info.outline.slice(0, 5);
  const ocrReady = info.ocr ? info.ocr.available && !info.ocr.error : info.limits.ocr_available;
  const sizeRule = info.limits.max_file_bytes == null ? "未设单文件大小上限" : `单文件上限 ${fileSize(info.limits.max_file_bytes)}`;
  const pageRule = info.limits.max_pages == null ? "未设页数上限" : `单文件最多 ${info.limits.max_pages} 页`;
  return (
    <section className="g-panel">
      <div className="g-between">
        <h2><AppIcon name="book" /> 本地文件预览</h2>
        <button type="button" className="g-button" onClick={onPick} disabled={busy}>换一份</button>
      </div>
      <div className="g-row">
        <span className="g-fill"><AppIcon name="folder" /> {pdfName(path)}</span>
        <span className="g-tag">{info.page_count == null ? "页数待确认" : `共 ${info.page_count} 页`}</span>
        <span className="g-tag">{fileSize(info.byte_length)}</span>
        {info.encrypted && !needPassword ? <span className="g-tag">已加密，无需密码</span> : null}
      </div>
      {needPassword ? <p className="g-warn"><AppIcon name="info" /> 这份文件需要打开密码，暂时无法读取；请在原阅读器中去掉密码并另存副本，再重新选择。</p> : null}
      {failed ? <p role="alert" className="g-error"><AppIcon name="info" /> 读取未完成，文件可能损坏或格式不受支持；请另存副本后重试，仍失败可换一份文件。</p> : null}
      {!needPassword && !failed && emptyCount > 0 ? (
        <p className="g-warn"><AppIcon name="info" /> 抽样 {samples.length} 页中{emptyCount === samples.length ? "均" : `有 ${emptyCount} 页`}没有提取到文字，可能是扫描件；{ocrReady ? "本机可尝试文字识别，是否成功以导入后实际结果为准。" : "本机未启用文字识别，相关页可能需要人工核对或另备文字版。"}</p>
      ) : null}
      <details>
        <summary className="g-label"><AppIcon name="search" /> 完整路径、目录摘录与样本页</summary>
        <div className="g-stack">
          <p className="g-path">{path}</p>
          {outline.length === 0 && samples.length === 0 ? <p className="g-muted">这份文件没有可展示的目录或样本页。</p> : null}
          <ul className="g-list">
            {outline.map((item, index) => (
              <li className="g-item" key={`outline-${index}`}><span className="g-tag">目录</span><span className="g-fill">{item.title}</span><span className="g-muted">{item.page_number == null ? "未标页码" : `第 ${item.page_number} 页`}</span></li>
            ))}
            {samples.map((page) => (
              <li className="g-item" key={`sample-${page.page_number}`}><span className="g-tag">样本</span><span className="g-fill">第 {page.page_number} 页 · {page.text_characters} 字</span><span className="g-muted">{corpusPageStatusLabel[page.status] ?? "状态未知"}</span></li>
            ))}
          </ul>
          <h3>检查提示</h3>
          <p className="g-muted">文件仅在本机读取，不会上传网络。{sizeRule}，{pageRule}。</p>
          <p className="g-muted">{info.encrypted ? "文件带有加密或权限标记；加密不等于一定要密码，能否读取以上方结果为准。" : "文件未加密。"}</p>
          {info.issues.length > 0 ? <p className="g-muted">检查发现 {info.issues.length} 项提示，导入后请留意复核。</p> : null}
        </div>
      </details>
    </section>
  );
}
