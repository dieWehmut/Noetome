import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { localError } from "./workbenchTypes";

type Stage = "review" | "coordinate" | "plan" | "ready";
type Paths = { main: string; overlap: string; work: string; output: string };
type Operation = "init" | "open" | "status" | "recheck" | "run" | "resume" | "export" | "verify";
type Action =
  | { study_draft: "init" | "open"; work: string; overlap: string }
  | { study_draft: "progress" | "pause" | "status" | "recheck" }
  | { study_draft: "run"; limit: number }
  | { study_draft: "resume"; limit: number; pause_revision: string }
  | { study_draft: "export" | "verify"; output: string };

interface Progress {
  job: string;
  stage: Stage;
  supplement?: boolean;
  sections?: { completed: number; total: number } | null;
  support_review?: { completed: number; total: number };
  revision: number;
  reviewed_batches: number;
  forecast: { review_batches: number };
  isolated: number;
  concepts: number;
  claims: number;
  topics: number;
}

export interface DraftAudit extends Progress {
  session: string;
  mode: "live_audit";
  reasoning_effort?: "max";
  request_timeout_seconds?: number;
  runs: { stored: number; not_stored: number; failed: number; missing_receipts: number }[];
  attempts: { stage: Stage; sent: boolean; result: string; state: string; isolated_invalid: number | null }[];
  budget: {
    calls: number; remaining_calls: number | null; known_calls: number; unknown_calls: number; pending_calls: number;
    reserved_tokens: number; known_tokens: number;
    pending_tokens: number; unknown_tokens: number; remaining_tokens: number;
    available_tokens: number; cumulative_remaining_tokens: number; request_overrun: boolean;
  };
  next_reservation: number | null;
  blocked: boolean;
  paused: boolean;
  pause_revision: string;
  resume_required: boolean;
  trial_required: boolean;
  recheck_required: boolean;
  local_outline_invalid?: boolean;
  unsealed_response?: boolean;
  local_outline?: {
    digest: string;
    topics: number;
    concepts: number;
    isolated: number;
    confirmed_packets: number;
    total_packets: number;
  } | null;
}

interface Publication {
  job: string;
  output: string;
  check: { files: number; links: number; evidence: number; revision: number };
}

interface Worker {
  finished: boolean;
  pause?: Promise<void>;
}

function request<Result>(project: string, runId: string, action: Action) {
  return invoke<Result>("compile_control", { project, runId, action });
}

function cleanPath(text: string) {
  return text.trim().replace(/^"(.*)"$/, "$1");
}

export function draftBlockReason(audit: DraftAudit) {
  if (audit.mode !== "live_audit") return "尚未通过正式来源和回执核验。";
  if (audit.unsealed_response) return "本轮有已获发送许可的请求尚未结算，预留仍占额度。已停止发送和导出。如果仍在执行，请等待结束后刷新。即使没有响应文件，也请保留工作目录并核查原始记录。";
  if (audit.recheck_required) return "正式回执已结算，需复核检查点才能继续。补写不会重复扣费。";
  if (audit.budget.request_overrun) return "本轮用量超限，已停止所有作业的新请求。";
  if (audit.stage === "ready" && !audit.supplement) return "已完成核对、协调与编排，可导出待审草稿。";
  if (typeof audit.budget.remaining_calls === "number" && audit.budget.remaining_calls <= 0) return "本轮预留次数已用尽。";
  if (audit.budget.remaining_calls === null && audit.reasoning_effort !== "max") return "未确认最高思考配置，请重新查看状态。";
  if (!audit.next_reservation) return "没有可用的下一批，需检查隔离风险或请求大小。";
  if (audit.next_reservation > audit.budget.available_tokens) return "本轮或累计余额不足以预留下一次请求。";
  return audit.blocked ? "当前作业受限，请重新查看状态。" : "";
}

export function useStudyDraft() {
  const [paths, setPaths] = useState<Paths>({ main: "", overlap: "", work: "", output: "" });
  const [audit, setAudit] = useState<DraftAudit | null>(null);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [publication, setPublication] = useState<Publication | null>(null);
  const [busy, setBusy] = useState<Operation | "settling" | null>(null);
  const [pauseState, setPauseState] = useState<"idle" | "pending" | "paused">("idle");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [limit, setLimit] = useState(1);
  const [stale, setStale] = useState(false);
  const lock = useRef(false);
  const worker = useRef<Worker | null>(null);
  const observed = useRef<DraftAudit | null>(null);
  const project = cleanPath(paths.main);
  const running = busy === "run" || busy === "resume";
  const selected = !!(project && cleanPath(paths.work) && cleanPath(paths.overlap));
  const reason = stale ? "状态未确认，请重新查看状态。" : audit ? draftBlockReason(audit) : "请先初始化或打开草稿。";
  const ready = !!audit && !stale && audit.stage === "ready" && !audit.supplement
    && !audit.blocked && !audit.budget.request_overrun && !audit.recheck_required
    && !audit.trial_required && audit.unsealed_response !== true;
  const outline = audit?.local_outline;
  const localReady = !!audit && !stale && audit.mode === "live_audit" && audit.blocked
    && audit.budget.request_overrun && !audit.trial_required && !audit.recheck_required
    && audit.unsealed_response !== true && audit.budget.pending_calls === 0
    && audit.stage === "coordinate" && !!audit.support_review && audit.support_review.total > 0
    && audit.support_review.completed === audit.support_review.total && !!outline && !audit.local_outline_invalid
    && /^[0-9a-f]{64}$/.test(outline.digest) && outline.topics > 0 && outline.concepts > 0;
  const maxLimit = audit && !audit.trial_required
    ? typeof audit.budget.remaining_calls === "number" ? Math.min(48, audit.budget.remaining_calls) : 48
    : 1;

  function changePath(key: keyof Paths, value: string) {
    if (lock.current) return;
    setPaths(previous => ({ ...previous, [key]: value }));
    setPublication(null);
    setNotice("");
    setError("");
    if (key !== "output") {
      observed.current = null;
      setAudit(null);
      setProgress(null);
      setStale(false);
      setLimit(1);
    }
  }

  function accept(result: DraftAudit, expectedJob?: string) {
    if (result.mode !== "live_audit" || !result.job || !result.session || typeof result.pause_revision !== "string" || !/^\d+$/.test(result.pause_revision)
        || (expectedJob && result.job !== expectedJob)) {
      throw new Error("草稿身份或状态不符，请重新打开已有草稿。");
    }
    observed.current = result;
    setAudit(result);
    setStale(false);
    setProgress(null);
    setLimit(1);
  }

  function begin(action: Operation) {
    if (lock.current || observed.current !== audit) return false;
    lock.current = true;
    setBusy(action);
    setNotice("");
    setError("");
    setPublication(null);
    return true;
  }

  function finish() {
    lock.current = false;
    setBusy(null);
  }

  async function inspect(action: "init" | "open" | "status" | "recheck") {
    const opening = action === "init" || action === "open";
    if (!selected || (!opening && !audit) || !begin(action)) return;
    try {
      if (opening) {
        observed.current = null;
        setAudit(null);
        setProgress(null);
        setStale(false);
        accept(await request<DraftAudit>(project, "B20-R02", {
          study_draft: action, overlap: cleanPath(paths.overlap), work: cleanPath(paths.work),
        }));
      } else if (audit) {
        accept(await request<DraftAudit>(project, audit.session, { study_draft: action }), audit.job);
      }
      setNotice(observed.current?.unsealed_response ? "仅查看状态，未补写检查点或发送请求。"
        : action === "recheck" ? "检查点复核完成，未发送请求。" : "双项目来源和正式记录已核验，未发送请求。");
    } catch (cause) {
      setStale(!opening);
      setError(localError(cause));
    } finally {
      finish();
    }
  }

  useEffect(() => {
    const active = worker.current;
    if (!running || !active || !audit) return;
    let reading = false;
    const timer = window.setInterval(async () => {
      if (reading || active.finished) return;
      reading = true;
      try {
        const next = await request<Progress>(project, audit.session, { study_draft: "progress" });
        if (worker.current === active && !active.finished && next.job === audit.job && next.revision >= audit.revision) {
          setProgress(next);
        }
      } catch {
        if (!active.finished) setNotice("暂时无法读取进度，执行结束后会核验检查点。");
      } finally {
        reading = false;
      }
    }, 8000);
    return () => window.clearInterval(timer);
  }, [audit, project, running]);

  function pause() {
    const active = worker.current;
    if (!active || active.pause || active.finished || !audit || observed.current !== audit) return;
    setPauseState("pending");
    active.pause = request<{ job: string; pause_requested: boolean }>(project, audit.session, { study_draft: "pause" })
      .then(result => {
        if (result.job !== audit.job || !result.pause_requested) throw new Error("暂停没有得到确认。");
        setPauseState("paused");
      }).catch(cause => {
        active.pause = undefined;
        setPauseState("idle");
        setError(`暂停失败，请重新暂停。${localError(cause)}`);
      });
  }

  async function start() {
    if (!audit || reason || !Number.isInteger(limit) || limit < 1 || limit > maxLimit) return;
    const action: Action = audit.resume_required
      ? { study_draft: "resume", limit, pause_revision: audit.pause_revision }
      : { study_draft: "run", limit };
    if (!begin(action.study_draft)) return;
    const active: Worker = { finished: false };
    worker.current = active;
    setPauseState("idle");
    let failure = "";
    try {
      const result = await request<{ job: string }>(project, audit.session, action);
      if (result.job !== audit.job) throw new Error("核对返回了其他作业，已停止。");
    } catch (cause) {
      failure = localError(cause);
    }
    active.finished = true;
    setBusy("settling");
    await active.pause;
    try {
      const final = await request<DraftAudit>(project, audit.session, { study_draft: "status" });
      accept(final, audit.job);
      setNotice(final.unsealed_response ? "本次执行已停止，结算未完成。"
        : final.paused ? "已暂停，已确认的进度保留。" : "本次执行已停止，已重新核验来源、回执和额度。");
    } catch (cause) {
      setStale(true);
      setNotice("");
      failure += ` 结束后核验失败。${localError(cause)}`;
    } finally {
      if (failure) setError(failure);
      worker.current = null;
      setPauseState("idle");
      finish();
    }
  }

  async function publish(action: "export" | "verify") {
    const output = cleanPath(paths.output);
    if ((!ready && !localReady) || !audit || !output || !begin(action)) return;
    try {
      const result = await request<Publication>(project, audit.session, { study_draft: action, output });
      if (result.job !== audit.job || result.check.revision !== audit.revision) throw new Error("导出检查点不符。");
      setPublication(result);
      setNotice(action === "export" ? "新目录已导出，暂存校验通过。" : "导出复验通过。");
    } catch (cause) {
      setPublication(null);
      setStale(true);
      setError(localError(cause));
    } finally {
      finish();
    }
  }

  return { paths, changePath, selected, busy, running, pause, pauseState, audit, progress: progress ?? audit,
    reason, ready, localReady, stale, inspect, start, publish, publication, error, notice, limit, setLimit, maxLimit };
}

export type StudyDraftState = ReturnType<typeof useStudyDraft>;
