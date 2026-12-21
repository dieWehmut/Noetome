import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { DraftAudit, ReadingPair, StudyDraftState } from "./StudyDraftState";

const stages = { review: "逐批核对", coordinate: "协调重叠知识", plan: "主题编排", ready: "编排完成" };
const outcomes: Record<string, string> = {
  accepted: "已通过", unsealed: "无正式回执，预留仍占额", transport_failed: "传输失败或超时",
  credential_echo: "安全检查拦截了响应", invalid_metadata_or_usage: "响应元数据或计量无效",
  invalid_service_response: "服务响应或模型身份不符", invalid_choice_or_content: "内容不完整或格式错误",
  ticket_mismatch: "回执票据不符", projection_rejected: "主张、证据或编排未通过校验", usage_overrun: "请求用量超限",
};
const operations = {
  init: "正在只读核验来源并创建工作目录…", open: "正在核验来源和已有草稿…", status: "正在查看正式状态…",
  recheck: "正在复核检查点…", run: "正在核对", resume: "正在恢复核对", settling: "正在核实回执和余额…",
  export: "正在生成并校验新目录…", verify: "正在复验导出…", read: "正在复验并打开阅读…", local_pairs: "正在查看同段对读…",
};
const count = (value: number) => value.toLocaleString("zh-CN");
type Props = { draft: StudyDraftState };

export function DraftPause({ draft }: Props) {
  return <button className="button button-secondary" disabled={draft.pauseState !== "idle"} onClick={draft.pause}>
    {draft.pauseState === "pending" ? "正在提交暂停…" : draft.pauseState === "paused" ? "暂停已提交，等待结算" : "暂停核对"}
  </button>;
}

function DraftBudget({ audit }: { audit: DraftAudit }) {
  const { attempts, budget, runs } = audit;
  const sent = attempts.filter(item => item.sent).length;
  const last = attempts.at(-1);
  const limited = typeof budget.remaining_calls === "number";
  return <>
    <div className="draft-metrics">
      <div><span>本作业有回执的实发</span><strong>{sent} 次</strong>已预留 {attempts.length} 次</div>
      <div><span>本轮已知实耗 Token</span><strong>{count(budget.known_tokens)}</strong>累计预留 {count(budget.reserved_tokens)}</div>
      {limited ? <>
        <div><span>本轮预留次数</span><strong>{budget.calls} / 48</strong>剩余 {budget.remaining_calls} 次</div>
        <div><span>本轮剩余 Token</span><strong>{count(budget.remaining_tokens)}</strong>上限 500,000</div>
      </> : <div><span>本轮已预留</span><strong>{budget.calls} 次</strong>{budget.metered ? "按实际用量记账，不设上限" : "沿用原账本余额，无额外总量上限"}</div>}
    </div>
    <p>本轮有回执的实发 {budget.known_calls + budget.unknown_calls} 次 · 未知用量占额 {count(budget.unknown_tokens)} · 未结算 {budget.pending_calls} 次，占额 {count(budget.pending_tokens)} Token</p>
    {!budget.metered && <p>原累计余额 {count(budget.cumulative_remaining_tokens)} · 实际可用 {count(budget.available_tokens)} Token</p>}
    {last && <p className={last.result === "accepted" ? "" : "draft-warning"}>
      最近一次{stages[last.stage]} · {outcomes[last.result] ?? "结果未确认"}{last.isolated_invalid ? `，隔离 ${last.isolated_invalid} 条` : ""}
    </p>}
    <details>
      <summary>来源与尝试记录 · 作业 {audit.job}</summary>
      {runs.map((run, index) => <p key={index}>{index ? "同章重叠" : "主项目"} · 入库 {run.stored} · 未入库 {run.not_stored} · 历史失败 {run.failed} · 缺回执 {run.missing_receipts}</p>)}
      <ol>{attempts.map((item, index) => <li key={index}>
        {stages[item.stage]} · {item.sent ? "实发" : item.state === "sent" ? "已获发送许可" : "预留"} · {outcomes[item.result] ?? "结果未确认"}
      </li>)}</ol>
    </details>
  </>;
}

function PathField({ draft, name, label, hint }: Props & { name: keyof StudyDraftState["paths"]; label: string; hint: string }) {
  const [picking, setPicking] = useState(false);
  const [pickError, setPickError] = useState("");
  const inputId = `draft-path-${name}`;
  const disabled = !!draft.busy || picking;
  const browse = async () => {
    if (disabled) return;
    setPicking(true);
    setPickError("");
    try {
      const path = await invoke<string | null>("pick_directory");
      if (path) draft.changePath(name, path);
    } catch {
      setPickError("选择目录失败，请手动填写。");
    } finally {
      setPicking(false);
    }
  };
  return <div className="draft-field">
    <label htmlFor={inputId}>{label}</label>
    <div className="draft-path-row">
      <input id={inputId} type="text" value={draft.paths[name]} disabled={disabled} placeholder={hint} autoComplete="off" spellCheck={false}
        onChange={event => { setPickError(""); draft.changePath(name, event.currentTarget.value); }} />
      <button type="button" className="button button-secondary" aria-label={`浏览：${label}`} aria-busy={picking || undefined}
        disabled={disabled} onClick={() => void browse()}>{picking ? "浏览中…" : "浏览"}</button>
    </div>
    {pickError && <p role="alert" className="draft-field-error">{pickError}</p>}
  </div>;
}

function Review({ draft }: Props) {
  const { audit, progress, busy, running, stale, reason, limit, maxLimit } = draft;
  if (!audit || !progress) return null;
  const supplement = progress.supplement === true;
  const support = progress.support_review;
  const sections = progress.sections;
  const checking = support && support.completed < support.total;
  const button = audit.resume_required ? "恢复核对" : audit.trial_required ? "开始核对" : "继续核对";
  return <section className="draft-box" aria-labelledby="draft-review-title">
    <div className="draft-row">
      <h2 id="draft-review-title">{checking ? "解释与原文复核" : stages[supplement ? "review" : progress.stage]} · {supplement && "技术性证据补核 · "}已核对 {progress.reviewed_batches} / {progress.forecast.review_batches} 批</h2>
      <span>{stale ? "上次快照" : audit.paused && !running ? "已暂停" : running ? "执行中" : "正式来源已核验"} · 检查点 {progress.revision}</span>
    </div>
    {checking ? <>
      <progress aria-label="解释与原文复核批次" value={support.completed} max={support.total} />
      <p>已复核 {support.completed} / {support.total} 批解释。缺少支持的解释会移入风险清单，复核完成后需点击继续才能归并主题。</p>
    </> : sections ? <>
      <progress aria-label="协调或编排批次" value={sections.completed} max={sections.total} />
      <p>{stages[progress.stage]}已完成 {sections.completed} / {sections.total} 批。每批保存进度，阶段结束后暂停。</p>
    </> : <progress aria-label="已核对批次" value={progress.reviewed_batches} max={progress.forecast.review_batches} />}
    <p>主张 {progress.claims} · 风险隔离 {progress.isolated} · 规范概念 {progress.concepts} · 主题 {progress.topics}</p>
    {supplement && <p className="draft-warning">部分正式记录中的证据需要再次核对。不会自动外发，点击“{button}”才会补核，
      {audit.budget.metered ? "按实际用量记账，可随时暂停。" : typeof audit.budget.remaining_calls === "number" ? "仍共用本轮 48 次预留窗口。" : "每次最多 48 批，不设额外总次数或 Token 上限。"}</p>}
    <div className="draft-row">
      <strong>DeepSeek-Flash · 云端 · {audit.reasoning_effort === "max" ? "已请求最高思考强度" : "关闭思考"}</strong>
      <span>{running ? "额度为执行前快照" : `暂停版本 ${audit.pause_revision}`}</span>
    </div>
    <DraftBudget audit={audit} />
    {running ? <p>暂停会阻止后续请求，已在途的一次将继续结算。</p> :
      reason ? <p className={draft.ready ? "" : "draft-warning"}>{reason}</p> : <>
        <p>点击“{button}”会将本批候选和证据发送到 ai-ext.diesw.tech，可能计费。{audit.budget.metered ? "输出长度由服务决定，失败后停止。" : `每次限时 ${audit.request_timeout_seconds ?? 60} 秒，失败即停。`}</p>
        <p>{audit.trial_required ? "首发仅限 1 次。" : "批数为本次最多尝试次数。"}下一次预留 {count(audit.next_reservation ?? 0)} Token。
          {audit.resume_required && "恢复会发起新尝试，可能再次计费。"}</p>
      </>}
    <div className="draft-actions">
      {running ? <DraftPause draft={draft} /> : !draft.ready && <>
        <label>本次批数 {audit.budget.metered ?
          <input type="number" min={1} step={1} value={limit || ""} disabled={!!busy || !!reason}
            onChange={event => draft.setLimit(Number(event.currentTarget.value))} /> :
          <select value={limit} onChange={event => draft.setLimit(Number(event.currentTarget.value))}
          disabled={!!busy || !!reason || maxLimit <= 1}>
          {Array.from({ length: Math.max(1, maxLimit) }, (_, index) => <option key={index} value={index + 1}>{index + 1}</option>)}
        </select>}</label>
        <button className="button button-primary" disabled={!!busy || !!reason || !Number.isInteger(limit) || limit < 1 || limit > maxLimit} onClick={() => void draft.start()}>{button}</button>
      </>}
      <button className="button button-secondary" disabled={!!busy} onClick={() => void draft.inspect("status")}>查看状态</button>
      <button className="button button-secondary" disabled={!!busy || stale} onClick={() => void draft.inspect("recheck")}>复核检查点</button>
    </div>
  </section>;
}

function PairSide({ role, side }: { role: string; side: ReadingPair["root"] }) {
  const measure = typeof side.measure === "string" ? side.measure : JSON.stringify(side.measure);
  return <div className="draft-side" role="group" aria-label={`${role} · 第 ${side.id} 条`}>
    <span>{role} · 第 {side.id} 条</span>
    <strong><bdi>{side.name}</bdi></strong>
    <p><bdi>{side.detail}</bdi></p>
    {!!side.conditions.length && <div className="draft-limits">
      <strong>限定</strong>
      <ul>{side.conditions.map((condition, index) => <li key={index}><bdi>{condition}</bdi></li>)}</ul>
    </div>}
    {side.measure !== null && <div className="draft-limits"><strong>量值</strong><code>{measure}</code></div>}
  </div>;
}

function DraftPairs({ draft }: Props) {
  const { pairs, parallel, busy } = draft;
  return <section className="draft-box" aria-labelledby="draft-pairs-title">
    <div className="draft-row">
      <h2 id="draft-pairs-title">同段对读</h2>
      {pairs === null
        ? <button type="button" className="button button-secondary" disabled={!!busy} onClick={() => void draft.inspectPairs()}>查看同段对读</button>
        : <button type="button" className="button button-secondary" disabled={!!busy} onClick={draft.closePairs}>清空选择并关闭</button>}
    </div>
    {pairs?.length === 0 ? <p>这份草稿没有可新增的同段对读。</p> : <>
      <p>对照同一页的两种解释，留意各自的限定。勾选后，解释移到来源索引，正文保留限定和引文。</p>
      {pairs && <ul className="draft-pairs">
        {pairs.map(pair => <li className="draft-pair" key={pair.member.id}>
          <div className="draft-pair-meta">
            <strong>物理页 {pair.page} · {pair.kind}</strong>
            <span>共同引文</span>
          </div>
          <blockquote className="draft-quote" aria-label="共同引文"><bdi>{pair.quote}</bdi></blockquote>
          <div className="draft-sides">
            <PairSide role="保留在正文" side={pair.root} />
            <PairSide role="可收起" side={pair.member} />
          </div>
          <label>
            <input type="checkbox" aria-label={`收起第 ${pair.member.id} 条解释`}
              checked={parallel.includes(pair.member.id)} disabled={!!busy}
              onChange={() => draft.togglePair(pair.member.id)} />
            <span>收起第 {pair.member.id} 条解释</span>
          </label>
        </li>)}
      </ul>}
    </>}
  </section>;
}

function exportHint({ audit, stale, ready, localReady }: StudyDraftState) {
  if (stale) return "状态未确认，旧校验结果已失效。请先点击“查看状态”重新核实。";
  if (ready || localReady || audit?.unsealed_response || audit?.recheck_required) return "";
  if (!audit?.budget.request_overrun) return "完成正式核对、协调与编排后才能导出。";
  if (audit.budget.pending_calls > 0) return "仍有未结算的预留，暂不能导出。请保留工作目录并核查记录。";
  const support = audit.support_review;
  if (audit.stage !== "coordinate" || !support?.total || support.completed !== support.total || audit.trial_required) {
    return "云端已停机，当前检查点不满足本地编排的导出条件。";
  }
  if (audit.local_outline_invalid || audit.local_outline) return "本地提纲无法通过核验。请确认版本、来源和编排内容，再查看状态。";
  return "云端已停机。请将与此检查点匹配的 local-outline.v1.json 放入草稿工作目录，再点击“查看状态”。";
}

export default function StudyDraft({ draft }: Props) {
  const { audit, busy, notice, error, selected, publication, paths, ready, localReady } = draft;
  const canPublish = (ready || localReady) && !busy && !!paths.output.trim();
  const outline = localReady ? audit?.local_outline : null;
  return <div className="study-draft">
    <header className="draft-row"><h1>主题草稿</h1><strong>待人工复核</strong></header>
    <section className="draft-box" aria-labelledby="draft-source-title">
      <h2 id="draft-source-title">Berg 同章来源 · 只读</h2>
      <p>粘贴本机完整路径。不必打开旧项目，不重跑旧抽取。新目录的父目录须已存在。</p>
      <div className="draft-sources">
        <PathField draft={draft} name="main" label="主项目目录" hint="已授权项目 · 物理页 34–56" />
        <PathField draft={draft} name="overlap" label="同章重叠项目目录" hint="已授权重叠项目 · 物理页 34–38" />
      </div>
      <PathField draft={draft} name="work" label="私有草稿工作目录" hint="项目、仓库和 Vault 外的新目录，续作请填原目录" />
      <div className="draft-actions">
        <button className="button button-primary" disabled={!!busy || !selected} onClick={() => void draft.inspect("init")}>初始化草稿</button>
        <button className="button button-secondary" disabled={!!busy || !selected} onClick={() => void draft.inspect("open")}>打开已有草稿</button>
        <span>两项均不调用模型</span>
      </div>
    </section>
    {(busy || notice) && <p role="status">{busy ? operations[busy] : notice}</p>}
    {error && <p role="alert" className="draft-warning">{error}</p>}
    <Review draft={draft} />
    {outline && <section className="draft-box" aria-labelledby="draft-local-outline-title">
      <h2 id="draft-local-outline-title">云端已停机 · 本地编排草稿</h2>
      <p className="draft-warning">本轮请求用量已超限。导出不会恢复云端发送或解除停机。草稿仍需人工复核。</p>
      <p>云端已协调 {outline.confirmed_packets} / {outline.total_packets} 批。本地编排 {outline.topics} 个主题、{outline.concepts} 个概念，隔离 {outline.isolated} 条主张。</p>
    </section>}
    {localReady && <DraftPairs draft={draft} />}
    <section className="draft-box" aria-labelledby="draft-export-title">
      <h2 id="draft-export-title">导出隔离 Vault</h2>
      <PathField draft={draft} name="output" label="导出目录" hint="复验选已有目录，新建写新子目录名" />
      <div className="draft-actions">
        <button className="button button-primary" disabled={!canPublish} onClick={() => void draft.publish("export")}>{localReady ? "导出本地编排草稿" : "导出主题草稿"}</button>
        <button className="button button-secondary" disabled={!canPublish} onClick={() => void draft.publish("verify")}>复验导出</button>
        {localReady && <button className="button button-primary" disabled={!canPublish} onClick={() => void draft.openReader()}>复验并阅读</button>}
      </div>
      <p>{exportHint(draft)}仅新建私有目录，请在使用 Obsidian 打开前复验。</p>
      {localReady && draft.pairs && <p aria-live="polite" className="draft-choice">
        {draft.parallel.length
          ? `本次收起第 ${draft.parallel.join("、")} 条解释。复验时请选择相同编号。`
          : "本次沿用原提纲，不额外收起解释。"}
      </p>}
      {publication && <output>校验通过 · {publication.output} · 文件 {publication.check.files} · 链接 {publication.check.links} · 证据 {publication.check.evidence} · 待人工复核</output>}
    </section>
  </div>;
}
