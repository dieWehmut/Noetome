import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { GuideBinding } from "./GuidePolicy";
import { localError } from "./workbenchTypes";
type State = { key: string; policy: GuideBinding | null; error: string; busy: boolean };
type Pending = { key: string; promise: Promise<GuideBinding> };
const EMPTY: State = { key: "", policy: null, error: "", busy: false };
const text = (value: unknown): value is string => typeof value === "string" && value.trim().length > 0;
function isGuideBinding(value: unknown): value is GuideBinding {
  if (!value || typeof value !== "object" || Array.isArray(value)) return false;
  const item = value as Record<string, unknown>;
  return text(item.run_id) && text(item.service) && text(item.mode) && text(item.model)
    && (item.blocked === null || text(item.blocked))
    && (item.reasoning_effort === null || typeof item.reasoning_effort === "string")
    && (item.metered === undefined || typeof item.metered === "boolean")
    && (item.metered === true
      ? item.timeout_ms === 0 && item.output_tokens === 0
      : typeof item.timeout_ms === "number" && Number.isSafeInteger(item.timeout_ms) && item.timeout_ms > 0
        && typeof item.output_tokens === "number" && Number.isSafeInteger(item.output_tokens) && item.output_tokens > 0);
}
export default function useGuidePolicy(project: string, runId: string, enabled: boolean) {
  const [attempt, setAttempt] = useState(0);
  const [state, setState] = useState<State>(EMPTY);
  const ticket = useRef(0);
  const current = useRef(0);
  const pending = useRef<Pending | null>(null);
  const active = enabled && project.trim().length > 0 && runId.trim().length > 0;
  const key = active ? JSON.stringify([attempt, project, runId]) : "";
  useEffect(() => {
    if (!key) {
      current.current = 0;
      pending.current = null;
      setState(EMPTY);
      return;
    }
    const id = ++ticket.current;
    current.current = id;
    setState({ key, policy: null, error: "", busy: true });
    let job = pending.current;
    if (!job || job.key !== key) {
      const promise = invoke<GuideBinding>("compile_policy", { project, runId });
      job = { key, promise };
      pending.current = job;
      const clear = () => { if (pending.current === job) pending.current = null; };
      void promise.then(clear, clear);
    }
    const settle = (next: State) => { if (current.current === id) setState(next); };
    void job.promise.then((value) => {
      if (!isGuideBinding(value) || value.run_id !== runId) settle({ key, policy: null, error: "返回的发送范围不完整，请重试。", busy: false });
      else settle({ key, policy: value, error: "", busy: false });
    }, (reason: unknown) => settle({ key, policy: null, error: localError(reason), busy: false }));
    return () => { if (current.current === id) current.current = 0; };
  }, [key, project, runId]);
  const reload = useCallback(() => {
    current.current = 0;
    pending.current = null;
    setAttempt((value) => value + 1);
  }, []);
  const matched = key !== "" && state.key === key;
  return { policy: matched ? state.policy : null, error: matched ? state.error : "", busy: key !== "" && (!matched || state.busy), reload };
}
