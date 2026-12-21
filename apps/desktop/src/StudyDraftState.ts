import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { localError } from "./workbenchTypes";
import { readDocument, type ReaderDoc } from "./ReaderModel.ts";

type Stage = "review" | "coordinate" | "plan" | "ready";
type Paths = { main: string; overlap: string; work: string; output: string };
type Operation = "init" | "open" | "status" | "recheck" | "run" | "resume" | "export" | "verify" | "local_pairs" | "read";
type Action =
  | { study_draft: "init" | "open"; work: string; overlap: string }
  | { study_draft: "progress" | "pause" | "status" | "recheck" | "local_pairs" }
  | { study_draft: "run"; limit: number }
  | { study_draft: "resume"; limit: number; pause_revision: string }
  | { study_draft: "read_check"; manifest: string }
  | { study_draft: "export" | "verify" | "read"; output: string; parallel?: number[] };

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
  request_timeout_seconds?: number | null;
  runs: { stored: number; not_stored: number; failed: number; missing_receipts: number }[];
  attempts: { stage: Stage; sent: boolean; result: string; state: string; isolated_invalid: number | null }[];
  budget: {
    metered?: boolean;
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

export type ReadingMeasure = null | boolean | number | string | ReadingMeasure[] | { [key: string]: ReadingMeasure };

export interface ReadingSide {
  id: number;
  name: string;
  detail: string;
  conditions: string[];
  measure: ReadingMeasure;
}

export interface ReadingPair {
  page: number;
  kind: "互补" | "条件差异";
  quote: string;
  root: ReadingSide;
  member: ReadingSide;
}

interface PairReport {
  job: string;
  digest: string;
  pairs: ReadingPair[];
}

interface ReadingChoice {
  audit: DraftAudit;
  pairs: ReadingPair[];
  parallel: number[];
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

function readingMeasure(value: unknown, depth = 0): value is ReadingMeasure {
  if (value === null || typeof value === "string" || typeof value === "boolean") return true;
  if (typeof value === "number") return Number.isFinite(value);
  if (depth >= 16 || typeof value !== "object") return false;
  if (Array.isArray(value)) return value.every(item => readingMeasure(item, depth + 1));
  const prototype = Object.getPrototypeOf(value);
  return (prototype === Object.prototype || prototype === null)
    && Object.values(value as Record<string, unknown>).every(item => readingMeasure(item, depth + 1));
}

function readingSide(value: unknown): value is ReadingSide {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return false;
  const side = value as Record<string, unknown>;
  return Number.isSafeInteger(side.id) && (side.id as number) > 0
    && typeof side.name === "string"
    && typeof side.detail === "string"
    && Array.isArray(side.conditions) && side.conditions.every(condition => typeof condition === "string")
    && Object.hasOwn(side, "measure") && readingMeasure(side.measure);
}

function readReadingPairs(value: unknown): ReadingPair[] {
  if (!Array.isArray(value)) throw new Error("同段对读结果结构不符，请重新查看状态。");
  const members = new Set<number>();
  return value.map(item => {
    if (typeof item !== "object" || item === null || Array.isArray(item)) {
      throw new Error("同段对读结果结构不符，请重新查看状态。");
    }
    const pair = item as Record<string, unknown>;
    if (!Number.isSafeInteger(pair.page) || (pair.page as number) < 1
      || (pair.kind !== "互补" && pair.kind !== "条件差异")
      || typeof pair.quote !== "string" || pair.quote.length === 0
      || !readingSide(pair.root) || !readingSide(pair.member)
      || pair.root.id === pair.member.id || members.has(pair.member.id)) {
      throw new Error("同段对读结果结构不符，请重新查看状态。");
    }
    members.add(pair.member.id);
    return pair as unknown as ReadingPair;
  });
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
  if (!audit.budget.metered && audit.next_reservation > audit.budget.available_tokens) return "本轮或累计余额不足以预留下一次请求。";
  return audit.blocked ? "当前作业受限，请重新查看状态。" : "";
}

export function useStudyDraft(active = true) {
  const [reader, setReader] = useState<ReaderDoc | null>(null);
  const [concealed, setConcealed] = useState(false);
  const readGeneration = useRef(0);
  const openDoc = useRef<ReaderDoc | null>(null);
  const refreshing = useRef<Promise<boolean> | null>(null);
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
  const [choice, setChoice] = useState<ReadingChoice | null>(null);
  const latestChoice = useRef<ReadingChoice | null>(null);
  const lock = useRef(false);
  const worker = useRef<Worker | null>(null);
  const observed = useRef<DraftAudit | null>(null);
  const pairs = choice?.pairs ?? null;
  const parallel = choice?.parallel ?? [];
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
  const maxLimit = audit?.budget.metered ? 0xffffffff : audit && !audit.trial_required
    ? typeof audit.budget.remaining_calls === "number" ? Math.min(48, audit.budget.remaining_calls) : 48
    : 1;

  // The next action may arrive before React has rendered the last click.
  function saveChoice(value: ReadingChoice | null) {
    closeReader();
    latestChoice.current = value;
    setChoice(value);
    setPublication(null);
    setNotice("");
  }

  function clearPairs() {
    saveChoice(null);
  }

  function changePath(key: keyof Paths, value: string) {
    if (lock.current) return;
    closeReader();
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
      clearPairs();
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
    clearPairs();
  }

  function begin(action: Operation) {
    if (lock.current || observed.current !== audit) return false;
    closeReader();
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
    clearPairs();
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

  async function inspectPairs() {
    const digest = audit?.local_outline?.digest;
    if (!localReady || !audit || !digest || !begin("local_pairs")) return;
    clearPairs();
    try {
      const result = await request<PairReport>(project, audit.session, { study_draft: "local_pairs" });
      if (observed.current !== audit) return;
      if (!result || result.job !== audit.job || result.digest !== digest) {
        throw new Error("同段对读结果与当前作业或提纲不符，请重新查看状态。");
      }
      saveChoice({ audit, pairs: readReadingPairs(result.pairs), parallel: [] });
    } catch (cause) {
      if (observed.current !== audit) return;
      setStale(true);
      setError(localError(cause));
    } finally {
      finish();
    }
  }

  function closePairs() {
    if (!lock.current && observed.current === audit) clearPairs();
  }

  function togglePair(id: number) {
    const current = latestChoice.current;
    if (!localReady || lock.current || !current || current.audit !== audit || current.pairs !== pairs) return;
    if (!current.pairs.some(pair => pair.member.id === id)) return;
    const next = current.parallel.includes(id)
      ? current.parallel.filter(item => item !== id)
      : [...current.parallel, id].sort((left, right) => left - right);
    saveChoice({ ...current, parallel: next });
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
      clearPairs();
      failure += ` 结束后核验失败。${localError(cause)}`;
    } finally {
      if (failure) setError(failure);
      worker.current = null;
      setPauseState("idle");
      finish();
    }
  }

  function closeReader() {
    readGeneration.current++;
    openDoc.current = null;
    refreshing.current = null;
    setReader(null);
    setConcealed(false);
  }

  useEffect(() => {
    if (!active) closeReader();
    return () => { readGeneration.current++; openDoc.current = null; };
  }, [active]);

  function expireReader() {
    closeReader();
    setPublication(null);
    clearPairs();
    setStale(true);
    setError("来源、草稿或导出已变化，需重建映射。请查看状态，确认同段选择和目录后重新复验。");
  }

  async function openReader() {
    const output = cleanPath(paths.output);
    const digest = audit?.local_outline?.digest;
    if (!active || !localReady || !output || !audit || !digest || !begin("read")) return;
    const generation = readGeneration.current;
    try {
      const choice = latestChoice.current;
      if (choice && choice.audit !== audit) throw new Error();
      const parallel = choice?.parallel ?? [];
      const result = await request<unknown>(project, audit.session, {study_draft: "read", output, parallel});
      if (generation !== readGeneration.current || observed.current !== audit) return;
      const doc = readDocument(result, { session: audit.session, job: audit.job,
        revision: audit.revision, digest, parallel, output });
      openDoc.current = doc;
      setConcealed(typeof document !== "undefined" && document.hidden);
      setReader(doc);
    } catch {
      if (generation === readGeneration.current) expireReader();
    } finally {
      finish();
    }
  }

  function confirmReader(): Promise<boolean> {
    if (!reader || openDoc.current !== reader || !audit || observed.current !== audit || !active) {
      return Promise.resolve(false);
    }
    if (refreshing.current) return refreshing.current;
    const generation = readGeneration.current;
    const manifest = reader.manifest;
    const check = async () => {
      try {
        const result = await request<{session: string; manifest: string}>(project, audit.session,
          { study_draft: "read_check", manifest });
        if (generation !== readGeneration.current || openDoc.current !== reader) return false;
        if (result.session !== audit.session || result.manifest !== manifest) throw new Error();
        return true;
      } catch {
        if (generation === readGeneration.current) expireReader();
        return false;
      } finally {
        if (generation === readGeneration.current) refreshing.current = null;
      }
    };
    refreshing.current = check();
    return refreshing.current;
  }

  useEffect(() => {
    if (!reader || !active) return;
    const visibility = () => {
      if (document.hidden) setConcealed(true);
      else void confirmReader().then(ok => {
        if (ok && !document.hidden && openDoc.current === reader) setConcealed(false);
      });
    };
    const tick = () => { if (!document.hidden) void confirmReader(); };
    const timer = window.setInterval(tick, 5000);
    document.addEventListener("visibilitychange", visibility);
    window.addEventListener("focus", tick);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", visibility);
      window.removeEventListener("focus", tick);
    };
  }, [reader, active, project, audit]);

  async function publish(action: "export" | "verify") {
    const output = cleanPath(paths.output);
    if ((!ready && !localReady) || !audit || !output || !begin(action)) return;
    try {
      const current = latestChoice.current;
      if (current && (current.audit !== audit || !localReady)) {
        throw new Error("同段对读选择已失效，请重新查看状态。");
      }
      const chosen = current?.parallel ?? [];
      const payload: Action = chosen.length > 0
        ? { study_draft: action, output, parallel: chosen }
        : { study_draft: action, output };
      const result = await request<Publication>(project, audit.session, payload);
      if (result.job !== audit.job || result.check.revision !== audit.revision) throw new Error("导出检查点不符。");
      setPublication(result);
      setNotice(action === "export" ? "新目录已导出，暂存校验通过。" : "导出复验通过。");
    } catch (cause) {
      setPublication(null);
      setStale(true);
      clearPairs();
      setError(localError(cause));
    } finally {
      finish();
    }
  }

  return { paths, changePath, selected, busy, running, pause, pauseState, audit, progress: progress ?? audit,
    reason, ready, localReady, stale, inspect, inspectPairs, closePairs, pairs, parallel, togglePair,
    reader: active && !concealed ? reader : null, openReader, closeReader, confirmReader,
    start, publish, publication, error, notice, limit, setLimit, maxLimit };
}

export type StudyDraftState = ReturnType<typeof useStudyDraft>;
