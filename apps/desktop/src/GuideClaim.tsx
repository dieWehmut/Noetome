import AppIcon from "./AppIcon";

type Relation = "supports" | "qualifies" | "refutes";
type Status = "known" | "unknown" | "not_applicable";
const relationText: Record<Relation, string> = { supports: "查看原文", qualifies: "限定依据", refutes: "反证原文" };
const statusText: Record<Status, string> = { known: "已知", unknown: "未知", not_applicable: "不适用" };
const isRelation = (value: unknown): value is Relation => value === "supports" || value === "qualifies" || value === "refutes";
const isStatus = (value: unknown): value is Status => value === "known" || value === "unknown" || value === "not_applicable";
const cleanText = (value: unknown) => typeof value === "string" ? value.trim() : "";

function readTextList(value: unknown): { items: string[]; invalid: boolean } {
  if (!Array.isArray(value)) return { items: [], invalid: value != null };
  const texts = (value as unknown[]).map(cleanText);
  return { items: texts.filter((text) => text.length > 0), invalid: texts.some((text) => text.length === 0) };
}

const TextItems = ({ title, items }: { title: string; items: string[] }) => (
  <div className="g-stack"><h3>{title}</h3><ul className="g-list">{items.map((item, i) => <li className="g-item" key={`${i}-${item}`}><span className="g-fill">{item}</span></li>)}</ul></div>
);

export default function GuideClaim({ atom, index, activeId, onEvidence }: { atom: Record<string, unknown>; index: number; activeId: string; onEvidence: (evidenceId: string) => void }) {
  const content = cleanText(atom.content), qualifiers = readTextList(atom.qualifiers);
  const rawMeasurement = atom.measurement, measurement = rawMeasurement !== null && typeof rawMeasurement === "object" && !Array.isArray(rawMeasurement) ? rawMeasurement as Record<string, unknown> : null;
  const rawStatus = measurement?.value_status, rawStatusText = cleanText(rawStatus), status = isStatus(rawStatus) ? rawStatus : null;
  const rawValue = measurement?.value, value = cleanText(rawValue), rawUnit = measurement?.unit, unit = cleanText(rawUnit);
  const conditions = readTextList(measurement?.conditions), missingValue = measurement !== null && status === "known" && !value;
  const badDetail = measurement !== null && ((rawValue != null && !value && !missingValue) || (rawUnit != null && !unit) || conditions.invalid);
  const showMeasurement = rawMeasurement != null && (status !== "not_applicable" || !!value || !!unit || !!conditions.items.length || badDetail);
  const rawLinks = atom.evidence_links, linksValid = Array.isArray(rawLinks);
  const links = Array.isArray(rawLinks) ? (rawLinks as unknown[]).map((raw, i) => {
    const link = raw !== null && typeof raw === "object" && !Array.isArray(raw) ? raw as Record<string, unknown> : null;
    const evidenceId = link && typeof link.evidence_id === "string" && link.evidence_id.trim() ? link.evidence_id : "";
    return { number: i + 1, relation: link && isRelation(link.relation) ? link.relation : null, evidenceId, rawRelation: link ? cleanText(link.relation) : "" };
  }) : [];
  const hasSupports = links.some((link) => link.relation === "supports"), hasRefutes = links.some((link) => link.relation === "refutes");
  const badRefs = links.filter((link) => !link.evidenceId), unknownLinks = links.filter((link) => link.evidenceId && !link.relation);
  const unknownTypes = Array.from(new Set(unknownLinks.flatMap((link) => (link.rawRelation ? [link.rawRelation] : []))));
  const buttons = links.flatMap((link) => (link.relation && link.evidenceId ? [{ ...link, relation: link.relation }] : []));
  return (
    <section className="g-panel">
      <div className="g-stack">
        <div className="g-row"><span aria-hidden="true"><AppIcon name="book" /></span><h2>主张详情</h2></div>
        <p className="g-muted">请对照原文核实表述、条件与单位。</p>
        <article className="g-claim">
          <div className="g-stack">
            <h3>第 {index} 条主张</h3>
            {content ? <p className="g-body">{content}</p> : <p className="g-warn">缺少主张正文，暂时无法阅读。</p>}
            {hasRefutes && <p className="g-warn">含反证原文，存在相反依据，不代表已核验。</p>}
            {!hasSupports && <p className="g-warn">暂无支持原文，不代表已核验。</p>}
            {!linksValid && <p className="g-warn">原文依据列表缺失或无法识别，暂时无法查看。</p>}
            {badRefs.length > 0 && <p className="g-warn">有 {badRefs.length} 条原文引用无效，暂时无法查看。</p>}
            {unknownLinks.length > 0 && <p className="g-warn">有 {unknownLinks.length} 条依据类型{unknownTypes.length > 0 ? `（${unknownTypes.join("、")}）` : ""}暂不支持，未生成查看按钮。</p>}
            {qualifiers.items.length > 0 && <TextItems title="限定语" items={qualifiers.items} />}
            {qualifiers.invalid && <p className="g-warn">限定语内容不完整或无法识别，未能全部展示。</p>}
            {showMeasurement && (
              <div className="g-stack">
                <h3>测量信息</h3>
                {measurement ? (
                  <>
                    <div className="g-row">
                      <span className="g-muted">测量状态</span><span className="g-tag">{status ? statusText[status] : "暂不支持"}</span>
                      {value && <span>数值：{value}</span>}{unit && <span>单位：{unit}</span>}
                    </div>
                    {!status && <p className="g-warn">{rawStatusText ? `测量状态“${rawStatusText}”暂不支持，暂不能完整说明。` : "测量状态缺失或无法识别。"}</p>}
                    {missingValue && <p className="g-warn">测量状态为已知，但缺少可读数值。</p>}
                    {badDetail && <p className="g-warn">部分测量信息缺失或无法识别，未能完整展示。</p>}
                    {conditions.items.length > 0 && <TextItems title="测量条件" items={conditions.items} />}
                  </>
                ) : <p className="g-warn">测量信息无法识别，暂时无法展示。</p>}
              </div>
            )}
            {buttons.length > 0 && (
              <div className="g-stack">
                <h3>原文依据</h3>
                <div className="g-actions">
                  {buttons.map((link) => (
                    <button key={link.number} type="button" className={activeId === link.evidenceId ? "g-button g-primary" : "g-button"} aria-pressed={activeId === link.evidenceId} onClick={() => onEvidence(link.evidenceId)}><span aria-hidden="true"><AppIcon name="book" /></span> {relationText[link.relation]} {link.number}</button>
                  ))}
                </div>
              </div>
            )}
          </div>
        </article>
      </div>
    </section>
  );
}
