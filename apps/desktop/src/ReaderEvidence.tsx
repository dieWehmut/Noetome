import { useEffect, useRef } from "react";
import type { ReaderBlock, ReaderProof, ReaderSource } from "./ReaderModel.ts";
import "./ReaderEvidence.css";

const kindLabels: Readonly<Record<string, string>> = {
  duplicate: "重复来源",
  complement: "互补",
  condition: "条件差异",
  history: "历史变化",
  conflict: "冲突",
  insufficient: "缺证",
};
const roleLabels: Readonly<Record<string, string>> = { supports: "支持", qualifies: "补充限定" };
const kindLabel = (kind: ReaderBlock["kind"]) => (kind ? kindLabels[String(kind)] ?? String(kind) : "");
const roleLabel = (role: ReaderProof["role"]) => roleLabels[String(role)] ?? String(role);
function roleClass(role: ReaderProof["role"]): string {
  if (role === "supports") return "rd-evidence__role--supports";
  if (role === "qualifies") return "rd-evidence__role--qualifies";
  return "rd-evidence__role--other";
}

export default function ReaderEvidence({
  block,
  sources,
  onClose,
}: {
  block: ReaderBlock;
  sources: ReaderSource[];
  onClose: () => void;
}) {
  const panelRef = useRef<HTMLElement>(null);
  const sourceIndex = sources.findIndex((item) => item.run === block.run);
  const source = sourceIndex >= 0 ? sources[sourceIndex] : undefined;
  const sourceSha = source?.sha256;
  const sourcePosition = sourceIndex >= 0 ? `${sourceIndex + 1}/${sources.length}` : "—";
  const roles = Array.from(new Set(block.proofs.map((proof) => proof.role)));
  const otherRuns = sourceSha ? sources.filter((item) => item.sha256 === sourceSha && item.run !== block.run) : [];
  const kind = kindLabel(block.kind);
  const facts: Array<{ label: string; values: string[] }> = [
    { label: "来源文件", values: [source?.name ?? "来源列表中未找到此运行"] },
    { label: "运行", values: [block.run] },
    ...(otherRuns.length > 0 ? [{ label: "同书其他运行", values: otherRuns.map((item) => item.run) }] : []),
    ...(block.proofs.length > 0 ? [{ label: "证据 ID", values: block.proofs.map((proof) => proof.id) }] : []),
    ...(sourceSha ? [{ label: "来源指纹", values: [sourceSha] }] : []),
    ...(block.page_sha256 ? [{ label: "原页指纹", values: [block.page_sha256] }] : []),
  ];

  useEffect(() => {
    if (panelRef.current) panelRef.current.scrollTop = 0;
  }, [block]);

  return (
    <aside ref={panelRef} className="rd-evidence" aria-label="原文对照">
      <header className="rd-evidence__header">
        <div className="rd-evidence__heading">
          <h2 className="rd-evidence__title"><bdi>{block.name}</bdi></h2>
          <div className="rd-evidence__meta">
            <span>物理页 {block.page} · 来源 {sourcePosition}</span>
            {roles.map((role) => (
              <span key={String(role)} className={`rd-evidence__role ${roleClass(role)}`}>
                <bdi>{roleLabel(role)}</bdi>
              </span>
            ))}
          </div>
        </div>
        <button type="button" className="rd-evidence__close" onClick={onClose} aria-label="关闭原文对照">
          关闭
        </button>
      </header>

      <section className="rd-evidence__evidence" aria-label="原文证据">
        {block.proofs.length === 0 ? (
          <p className="rd-evidence__note">暂无可核对的原文证据。</p>
        ) : (
          <ol className="rd-evidence__proofs">
            {block.proofs.map((proof) => (
              <li className="rd-evidence__proof" key={proof.id}>
                <div className="rd-evidence__proof-head">
                  <span className={`rd-evidence__role ${roleClass(proof.role)}`}><bdi>{roleLabel(proof.role)}</bdi></span>
                  <span className="rd-evidence__range" title="页内 UTF-8 字节半开区间，左闭右开">字节 [{proof.start}, {proof.end}) · 半开</span>
                </div>
                <p className="rd-evidence__context"><bdi>{proof.before}</bdi><mark className="rd-evidence__mark"><bdi>{proof.quote}</bdi></mark><bdi>{proof.after}</bdi></p>
              </li>
            ))}
          </ol>
        )}
      </section>

      {(block.conditions.length > 0 || block.quantity) && (
        <section className="rd-evidence__section" aria-label="条件与量值">
          {block.conditions.length > 0 && (
            <div className="rd-evidence__block">
              <h3 className="rd-evidence__subtitle">条件</h3>
              <ul className="rd-evidence__conditions">
                {block.conditions.map((condition, index) => (
                  <li key={`${index}-${condition}`}><bdi>{condition}</bdi></li>
                ))}
              </ul>
            </div>
          )}
          {block.quantity && (
            <div className="rd-evidence__block">
              <h3 className="rd-evidence__subtitle">量值</h3>
              <p className="rd-evidence__quantity"><bdi>{block.quantity}</bdi></p>
            </div>
          )}
        </section>
      )}

      <details className="rd-evidence__fold">
        <summary className="rd-evidence__summary">
          {block.parallel ? "成员解释（已收起）" : "条目解释"}
          {kind && <span className="rd-evidence__kind"> · {kind}</span>}
        </summary>
        {block.detail ? (
          <p className="rd-evidence__detail"><bdi>{block.detail}</bdi></p>
        ) : (
          <p className="rd-evidence__note">{block.kind === "duplicate" ? "重复来源，正文不重复展示解释。" : "此处没有可展示的解释。"}</p>
        )}
      </details>

      <details className="rd-evidence__candidate">
        <summary className="rd-evidence__summary">原候选（非原文）</summary>
        <p className="rd-evidence__note">候选文本仅用于对照，不是原页逐字摘录；原文以高亮证据为准。</p>
        <p className="rd-evidence__candidate-text"><bdi>{block.original}</bdi></p>
      </details>

      <details className="rd-evidence__technical">
        <summary className="rd-evidence__summary">来源与校验</summary>
        <div className="rd-evidence__facts">
          {facts.map((fact) => (
            <div className="rd-evidence__fact" key={fact.label}>
              <span className="rd-evidence__fact-label">{fact.label}</span>
              <span className="rd-evidence__fact-value">
                {fact.values.map((value, index) => (
                  <code className="rd-evidence__code" key={`${fact.label}-${index}`} dir="ltr">{value}</code>
                ))}
              </span>
            </div>
          ))}
        </div>
      </details>
    </aside>
  );
}
