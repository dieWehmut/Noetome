import { useState } from "react";
import type { ReaderBlock, ReaderDoc, ReaderPage, ReaderSource, ReaderTopic } from "./ReaderModel.ts";
import "./ReaderPages.css";

const kindLabels: Record<string, string> = {
  duplicate: "重复来源", complement: "互补", condition: "条件差异",
  history: "历史变化", conflict: "冲突", insufficient: "缺证",
};
const kindLabel = (kind: ReaderBlock["kind"]) => (kind ? kindLabels[String(kind)] ?? String(kind) : "");

type PageClaim = { groupTitle: string; block: ReaderBlock };
type PageTopic = { topic: ReaderTopic; claims: PageClaim[] };

function collectPageTopics(doc: ReaderDoc, pageNumber: number): PageTopic[] {
  const topics: PageTopic[] = [], byTopic = new Map<string, PageTopic>();
  for (const topic of doc.topics) for (const group of topic.groups) for (const block of group.blocks) {
    if (block.page !== pageNumber) continue;
    let entry = byTopic.get(topic.id);
    if (!entry) {
      entry = { topic, claims: [] };
      byTopic.set(topic.id, entry);
      topics.push(entry);
    }
    entry.claims.push({ groupTitle: group.title, block });
  }
  return topics;
}

type RiskReason = { reason: string; names: string[] };
type RiskSource = { run: string; name: string; reasons: RiskReason[] };

function groupRisks(risks: ReaderPage["counts"]["risks"], sources: ReaderSource[]): RiskSource[] {
  const sourceNames = new Map(sources.map((source) => [source.run, source.name] as const));
  const grouped = new Map<string, { run: string; name: string; reasons: Map<string, string[]> }>();
  for (const risk of risks) {
    const source = grouped.get(risk.run) ?? {
      run: risk.run, name: sourceNames.get(risk.run) ?? risk.run, reasons: new Map<string, string[]>(),
    };
    grouped.set(risk.run, source);
    const names = source.reasons.get(risk.reason);
    if (names) names.push(risk.name);
    else source.reasons.set(risk.reason, [risk.name]);
  }
  return [...grouped.values()].map(({ run, name, reasons }) => ({
    run, name, reasons: [...reasons].map(([reason, names]) => ({ reason, names })),
  }));
}

export default function ReaderPages({ doc, onPick }: { doc: ReaderDoc; onPick: (topicId: string, blockId: string) => void }) {
  const [selectedPage, setSelectedPage] = useState<number | null>(() => doc.pages[0]?.page ?? null);
  const activePage: ReaderPage | undefined = doc.pages.find((page) => page.page === selectedPage) ?? doc.pages[0];
  const emptyCount = doc.pages.filter((page) => page.counts.body === 0).length;
  const pageTopics = activePage ? collectPageTopics(doc, activePage.page) : [];
  const riskGroups = activePage ? groupRisks(activePage.counts.risks, doc.sources) : [];
  const gaps = activePage ? [
    { label: "历史失败请求", count: activePage.counts.failed, desc: "历史抽取中记录为失败的请求次数；只反映过去尝试，不等于正文结论有误。" },
    { label: "未入库候选", count: activePage.counts.rejected, desc: "抽取后未进入候选库的记录数；与正文、风险分开统计。" },
    { label: "缺回执请求", count: activePage.counts.missing_receipts, desc: "历史请求缺少正式回执的次数；不能据此补算用量或确认成功。" },
  ] : [];

  return (
    <section className="rd-pages" aria-label="页与缺口">
      {doc.pages.length === 0 ? (
        <p className="rd-pages__empty">当前阅读快照没有物理页记录。</p>
      ) : (
        <div className="rd-pages__layout">
          <aside className="rd-pages__index" aria-label="物理页选择">
            <header className="rd-pages__index-head">
              <h2>物理页</h2>
              <p>共 {doc.pages.length} 页{emptyCount > 0 && <> · <strong>{emptyCount} 页无正文</strong></>}</p>
            </header>
            <ul className="rd-pages__page-list">
              {doc.pages.map((page) => {
                const selected = activePage?.page === page.page;
                const noBody = page.counts.body === 0;
                const hasHistory = page.counts.failed > 0 || page.counts.rejected > 0 || page.counts.missing_receipts > 0;
                const classes = ["rd-pages__page", selected && "rd-pages__page--active", noBody && "rd-pages__page--empty"].filter(Boolean).join(" ");
                return (
                  <li key={page.page}>
                    <button type="button" className={classes} aria-current={selected ? "page" : undefined} onClick={() => setSelectedPage(page.page)}>
                      <span className="rd-pages__page-number">第 {page.page} 页</span>
                      <span className={`rd-pages__tag${noBody ? " rd-pages__tag--empty" : ""}`}>{noBody ? "无正文" : `正文 ${page.counts.body}`}</span>
                      {page.counts.risks.length > 0 && <span className="rd-pages__tag rd-pages__tag--risk">风险 {page.counts.risks.length}</span>}
                      {hasHistory && <span className="rd-pages__tag">有历史记录</span>}
                    </button>
                  </li>
                );
              })}
            </ul>
            <p className="rd-pages__index-note">同一物理页跨来源只列一次。</p>
          </aside>

          <div className="rd-pages__detail">
            {activePage && (
              <>
                <h2 className="rd-pages__title">第 {activePage.page} 页</h2>
                <section className="rd-pages__section" aria-label="本页正文">
                  <header className="rd-pages__section-head"><h3 className="rd-pages__section-title">本页正文</h3></header>
                  {pageTopics.length === 0 ? (
                    <p className="rd-pages__note">没有主张通过核对并编入主题；这不代表该页没有资料，风险与历史记录见下方。</p>
                  ) : (
                    <div className="rd-pages__topics">
                      {pageTopics.map(({ topic, claims }) => (
                        <div className="rd-pages__topic" key={topic.id}>
                          <header className="rd-pages__topic-head">
                            <h4 className="rd-pages__topic-title"><bdi>{topic.title}</bdi></h4>
                            <span className="rd-pages__topic-count">{claims.length} 条主张</span>
                          </header>
                          <ul className="rd-pages__claims">
                            {claims.map(({ groupTitle, block }) => {
                              const kind = kindLabel(block.kind);
                              const showGroup = Boolean(groupTitle) && groupTitle !== block.name;
                              return (
                                <li className="rd-pages__claim" key={`${topic.id}:${block.id}`}>
                                  <button type="button" className="rd-pages__jump" onClick={() => onPick(topic.id, block.id)} aria-label={`在主题「${topic.title}」中定位：${block.name}`}>
                                    <span className="rd-pages__claim-name"><bdi>{block.name}</bdi></span>
                                    <span className="rd-pages__jump-go" aria-hidden="true">定位 →</span>
                                  </button>
                                  {(kind || block.parallel || showGroup) && (
                                    <div className="rd-pages__claim-meta">
                                      {kind && <span className="rd-pages__kind"><bdi>{kind}</bdi></span>}
                                      {block.parallel && <span className="rd-pages__kind rd-pages__kind--accent">同段对读</span>}
                                      {showGroup && <span className="rd-pages__group">同组：<bdi>{groupTitle}</bdi></span>}
                                    </div>
                                  )}
                                  {(block.quantity || block.conditions.length > 0) && (
                                    <dl className="rd-pages__limits">
                                      {block.quantity && <div className="rd-pages__limit"><dt>量值</dt><dd><bdi>{block.quantity}</bdi></dd></div>}
                                      {block.conditions.length > 0 && <div className="rd-pages__limit"><dt>条件</dt><dd><bdi>{block.conditions.join("；")}</bdi></dd></div>}
                                    </dl>
                                  )}
                                </li>
                              );
                            })}
                          </ul>
                        </div>
                      ))}
                    </div>
                  )}
                </section>
                <section className="rd-pages__section" aria-label="本页风险">
                  <header className="rd-pages__section-head">
                    <h3 className="rd-pages__section-title">本页风险</h3>
                    <span className="rd-pages__section-meta">{riskGroups.length > 0 ? `${activePage.counts.risks.length} 条 · 按来源与原因列出` : "无记录"}</span>
                  </header>
                  {riskGroups.length === 0 ? (
                    <p className="rd-pages__note">本页没有待核风险记录。</p>
                  ) : (
                    <div className="rd-pages__risk-groups">
                      {riskGroups.map((source) => (
                        <div className="rd-pages__risk-group" key={source.run}>
                          <header className="rd-pages__risk-source">
                            <h4 className="rd-pages__risk-source-name"><bdi>{source.name}</bdi></h4>
                            {source.name !== source.run && (
                              <details className="rd-pages__run"><summary>运行 ID</summary><code dir="ltr">{source.run}</code></details>
                            )}
                          </header>
                          <ul className="rd-pages__risk-list">
                            {source.reasons.map((entry) => (
                              <li className="rd-pages__risk-item" key={entry.reason}>
                                <p className="rd-pages__risk-reason"><bdi>{entry.reason}</bdi></p>
                                <ul className="rd-pages__risk-names">
                                  {entry.names.map((name, index) => <li key={`${index}:${name}`}><bdi>{name}</bdi></li>)}
                                </ul>
                              </li>
                            ))}
                          </ul>
                        </div>
                      ))}
                    </div>
                  )}
                </section>
                <section className="rd-pages__section" aria-label="历史记录与缺口">
                  <header className="rd-pages__section-head">
                    <h3 className="rd-pages__section-title">历史记录与缺口</h3>
                    <span className="rd-pages__section-meta">与风险分开统计</span>
                  </header>
                  <div className="rd-pages__gaps">
                    {gaps.map((gap) => (
                      <div className={`rd-pages__gap${gap.count > 0 ? " rd-pages__gap--active" : ""}`} key={gap.label}>
                        <div className="rd-pages__gap-head">
                          <h4 className="rd-pages__gap-label">{gap.label}</h4>
                          <strong className="rd-pages__gap-count">{gap.count}</strong>
                        </div>
                        <p className="rd-pages__gap-desc">{gap.desc}</p>
                      </div>
                    ))}
                  </div>
                  <p className="rd-pages__gap-note">三项统计口径不同，可能重合，不能相加，也不代表本页正文有同等数量的错误。</p>
                </section>
              </>
            )}
          </div>
        </div>
      )}
    </section>
  );
}
