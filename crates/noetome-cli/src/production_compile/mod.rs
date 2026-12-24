//! Durable compilation of fixed real-source pages. Historical fixture workflows
//! retain their original contracts; model output never grants scientific review.
pub mod command;
mod compact_evidence;
#[cfg(test)]
mod compact_tests;
mod export;
mod indexed_anchors;
#[cfg(test)]
mod indexed_tests;
mod model;
mod precise_evidence;
#[cfg(test)]
mod precise_tests;
#[cfg(test)]
mod preflight_tests;
mod provider;
#[cfg(test)]
mod r01_replay;
#[cfg(test)]
mod replay_tests;
#[cfg(test)]
mod scope_tests;
mod sentence_segments;
#[cfg(test)]
mod sentence_tests;
mod store;
pub use export::study::chapter::reader::ChapterReader;
pub use export::{
    export, export_reading, export_reading_at, export_reading_with_original, hold_reading_original,
};
pub use model::{CompileConfig, CompileScope, PageRange, RunSummary, SourceSelection};

use crate::{
    corpus,
    production_budget::{
        BudgetAttempt, BudgetAttemptKey, BudgetAttemptState, BudgetAuthority, BudgetRequest,
        BudgetSettlement,
    },
    project::{self, ProjectError},
    text::sha256,
};
use model::*;
use serde_json::{Value, json};
use std::{
    cell::Cell,
    fs,
    io::{Read, Write},
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use store::Store;

pub(super) fn error(code: &'static str, message: impl Into<String>) -> ProjectError {
    ProjectError::new(code, 3, message)
}
fn required(project: &Path) -> Result<Store, ProjectError> {
    Store::open(project)?.ok_or_else(|| error("COMPILE_NOT_FOUND", "项目没有持久编译记录。"))
}

pub fn create(
    project: &Path,
    source_ids: &[String],
    config: CompileConfig,
) -> Result<RunSummary, ProjectError> {
    create_scoped(project, source_ids, config, None)
}

pub fn create_scoped(
    project: &Path,
    source_ids: &[String],
    mut config: CompileConfig,
    scope: Option<CompileScope>,
) -> Result<RunSummary, ProjectError> {
    // Only new runs get the new default; saved configurations missing the field are v1.
    if config.request_strategy_version.is_none() {
        config.request_strategy_version = Some(ANCHOR_REQUEST_STRATEGY);
    }
    provider::validate_config(&config)?;
    // Apply policy only at creation. Saved requests (including partially
    // transmitted attempts) are always reconstructed from their own config.
    if matches!(config.transport_mode.as_str(), "live" | "local_openai") {
        config = config.with_metering();
    }
    if source_ids.is_empty()
        || source_ids
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != source_ids.len()
    {
        return Err(error("COMPILE_SELECTION", "请选择不重复的真实来源。"));
    }
    let mut selections = if let Some(scope) = scope {
        if scope.schema_version != 1 || scope.sources.len() != source_ids.len() {
            return Err(error(
                "COMPILE_SCOPE",
                "范围版本无效或来源集合不符合明确选择。",
            ));
        }
        let mut selections = std::collections::BTreeMap::new();
        for selection in scope.sources {
            if !source_ids.contains(&selection.source_id)
                || selections
                    .insert(selection.source_id, selection.page_ranges)
                    .is_some()
            {
                return Err(error("COMPILE_SCOPE", "范围来源重复或不属于本轮明确选择。"));
            }
        }
        Some(selections)
    } else {
        None
    };
    let mut sources = Vec::new();
    for id in source_ids {
        let source = corpus::verify_source(project, id)?;
        let physical_pages = source
            .page_count
            .ok_or_else(|| error("COMPILE_SOURCE", "来源物理页数未知。"))?;
        let mut page_ranges = if let Some(selections) = &mut selections {
            selections
                .remove(id)
                .ok_or_else(|| error("COMPILE_SCOPE", "范围来源集合不完整。"))?
        } else {
            vec![PageRange {
                start_page: 1,
                end_page: physical_pages,
            }]
        };
        page_ranges.sort_by_key(|range| (range.start_page, range.end_page));
        let selected = SourceScope {
            source_id: id.clone(),
            source_sha256: source
                .content_sha256
                .ok_or_else(|| error("COMPILE_SOURCE", "来源原件尚未确认。"))?,
            display_name: source.display_name,
            byte_length: source.byte_length,
            physical_pages,
            scope_schema_version: Some(1),
            page_ranges: Some(page_ranges),
        };
        selected.validate_ranges()?;
        sources.push(selected);
    }
    // All selected-source ranges are validated before any budget or compile writes.
    // This is an explicit migration of the existing authority, never a new cap.
    // Missing history, partial migration or modified ownership fails closed.
    let _budget = BudgetAuthority::from_existing_ledger(&config.usage_ledger)?;
    let store = Store::create(project)?;
    let id = store.create_run(&config, &sources)?;
    status(project, &id)
}

pub fn list(project: &Path) -> Result<Vec<RunSummary>, ProjectError> {
    match Store::open(project)? {
        Some(store) => store.list(),
        None => Ok(Vec::new()),
    }
}
pub fn status(project: &Path, run_id: &str) -> Result<RunSummary, ProjectError> {
    let store = required(project)?;
    let summary = store.summary(run_id)?;
    let config = store.config(run_id)?;
    status_with_budget(&store, summary, &config)
}

/// Preflight order is validate, then budget open, then bind. The pinned
/// configuration is loaded first, `provider::validate_config` rejects an
/// unusable provider configuration before any budget authority is opened, the
/// budget authority is opened next, and only then does `bind` run. A rejected
/// configuration or an unusable ledger therefore never leaves a launcher bound.
/// The launcher and the budget preflight use the same configuration snapshot.
pub fn preflight_run_launch<T>(
    project: &Path,
    run_id: &str,
    bind: impl FnOnce(&CompileConfig) -> Result<T, String>,
) -> Result<T, String> {
    let store = required(project).map_err(|error| error.to_string())?;
    let config = store.config(run_id).map_err(|error| error.to_string())?;
    provider::validate_config(&config).map_err(|error| error.to_string())?;
    let summary = store.summary(run_id).map_err(|error| error.to_string())?;
    status_with_budget(&store, summary, &config).map_err(|error| error.to_string())?;
    bind(&config)
}

fn status_with_budget(
    store: &Store,
    mut summary: RunSummary,
    config: &CompileConfig,
) -> Result<RunSummary, ProjectError> {
    let mut budget = BudgetAuthority::open(&config.usage_ledger)?;
    for attempt in store.attempts_needing_recovery(&summary.run_id)? {
        if recovery_record(&summary.run_id, &attempt, &mut budget)?.1 {
            summary.has_recoverable_attempt = true;
            break;
        }
    }
    summary.budget = Some(
        serde_json::to_value(budget.status()?)
            .map_err(|_| error("COMPILE_ENCODING", "预算状态编码失败。"))?,
    );
    Ok(summary)
}
pub fn control(project: &Path, run_id: &str, action: &str) -> Result<RunSummary, ProjectError> {
    let store = required(project)?;
    match action {
        "pause" => store.pause(run_id)?,
        "cancel" => store.cancel(run_id)?,
        "retry" => {
            let _lease = store.lease(run_id)?;
            store.retry_failed(run_id)?;
        }
        item if item.starts_with("retry:") => {
            let (unit, request) = item["retry:".len()..]
                .split_once(':')
                .ok_or_else(|| error("COMPILE_CONTROL", "请选择一个仍未成功的请求。"))?;
            let _lease = store.lease(run_id)?;
            store.retry_unit(run_id, unit, request)?;
        }
        _ => {
            return Err(error(
                "COMPILE_CONTROL",
                "支持暂停、取消和显式失败重试。继续请运行现有任务。",
            ));
        }
    }
    status(project, run_id)
}
pub fn query(
    project: &Path,
    run_id: &str,
    kind: &str,
    offset: u64,
    limit: u32,
    search: &str,
) -> Result<Value, ProjectError> {
    required(project)?.query(run_id, kind, offset, limit, search)
}
pub fn evidence(project: &Path, run_id: &str, id: &str) -> Result<Value, ProjectError> {
    let evidence = required(project)?.evidence(run_id, id)?;
    let source = evidence["source_id"]
        .as_str()
        .ok_or_else(|| error("COMPILE_EVIDENCE", "证据来源缺失。"))?;
    let number = evidence["page_number"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| error("COMPILE_EVIDENCE", "证据物理页号无效。"))?;
    let sha = evidence["page_sha256"]
        .as_str()
        .ok_or_else(|| error("COMPILE_EVIDENCE", "证据页版本缺失。"))?;
    let page = corpus::page_revision(project, source, number, sha)?;
    Ok(json!({"evidence":evidence,"page":page}))
}

fn key(run_id: &str, attempt: &Attempt) -> BudgetAttemptKey {
    BudgetAttemptKey {
        run_id: run_id.into(),
        unit_id: attempt.unit_id.clone(),
        attempt_no: attempt.attempt_no,
        request_id: attempt.request_id.clone(),
    }
}
fn recovery_record(
    run_id: &str,
    attempt: &Attempt,
    authority: &mut BudgetAuthority,
) -> Result<(Option<BudgetAttempt>, bool), ProjectError> {
    if matches!(attempt.state.as_str(), "accepted" | "failed" | "no_request") {
        return Ok((None, false));
    }
    let record = authority.attempt(&key(run_id, attempt))?;
    let matches = record
        .as_ref()
        .is_some_and(|entry| entry.request.request_sha256 == attempt.request_sha256);
    Ok((record, matches))
}
pub(super) fn read_artifact(path: &Path, limit: u64) -> Result<Vec<u8>, ProjectError> {
    project::check_components(path)?;
    project::checked_file(path)?;
    let identity = crate::compile_identity::identity(path)?;
    let mut guard = project::read_guard(path)?;
    crate::sidecar_workspace::check_links(&guard, "COMPILE_INTEGRITY")
        .map_err(|_| error("COMPILE_INTEGRITY", "原件拥有多个硬链接或不能核对链接数。"))?;
    let opened =
        same_file::Handle::from_file(guard.try_clone().map_err(|e| ProjectError::io(path, e))?)
            .map_err(|e| ProjectError::io(path, e))?;
    let before = guard.metadata().map_err(|e| ProjectError::io(path, e))?;
    if before.len() > limit {
        return Err(error(
            "COMPILE_ARTIFACT_LIMIT",
            "单次请求原件超过已声明限制。",
        ));
    }
    let mut bytes = Vec::new();
    (&mut guard)
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|e| ProjectError::io(path, e))?;
    let after = guard.metadata().map_err(|e| ProjectError::io(path, e))?;
    if bytes.len() as u64 != before.len()
        || before.len() != after.len()
        || before.modified().ok() != after.modified().ok()
        || identity != crate::compile_identity::identity(path)?
        || opened != same_file::Handle::from_path(path).map_err(|e| ProjectError::io(path, e))?
    {
        return Err(error(
            "COMPILE_ARTIFACT_CHANGED",
            "单次原件在读取期间变化或超限。",
        ));
    }
    Ok(bytes)
}
fn save_artifact(path: &Path, bytes: &[u8]) -> Result<(), ProjectError> {
    project::check_components(path)?;
    if path.exists() {
        if read_artifact(path, bytes.len() as u64)? == bytes {
            return Ok(());
        }
        return Err(error(
            "COMPILE_ARTIFACT_CHANGED",
            "已有请求原件不同，不覆盖历史。",
        ));
    }
    let mut file = store::guarded(path, true, false)?;
    file.write_all(bytes)
        .map_err(|e| ProjectError::io(path, e))?;
    file.sync_all().map_err(|e| ProjectError::io(path, e))?;
    let mut guard = crate::compile_identity::read_after_write(path, file)?;
    let mut saved = Vec::new();
    (&mut guard)
        .take(bytes.len() as u64 + 1)
        .read_to_end(&mut saved)
        .map_err(|e| ProjectError::io(path, e))?;
    if saved != bytes {
        return Err(error("COMPILE_ARTIFACT_CHANGED", "保存原件重读不一致。"));
    }
    Ok(())
}

fn chunks(
    source: &SourceScope,
    page: &Value,
    page_sha: &str,
    max: usize,
    strategy_version: u32,
) -> Result<(Vec<Unit>, Vec<Value>), ProjectError> {
    let text = page["text"].as_str().unwrap_or("");
    if text.trim().is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let page_number = page["page_number"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| error("COMPILE_PAGE", "来源页号未知。"))?;
    let width = page["width_pt"]
        .as_f64()
        .ok_or_else(|| error("COMPILE_PAGE", "来源页宽未知。"))?;
    let height = page["height_pt"]
        .as_f64()
        .ok_or_else(|| error("COMPILE_PAGE", "来源页高未知。"))?;
    let issues = page["issues"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|i| i["code"].as_str().map(str::to_owned))
        .collect::<Vec<_>>();
    let mut units = Vec::new();
    let mut boundary_issues = Vec::new();
    let mut start = 0;
    while start < text.len() {
        let mut end = (start + max).min(text.len());
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        if end == start {
            return Err(error("COMPILE_UTF8", "片段上限不足以容纳一个字符。"));
        }
        if end < text.len() {
            let sentence_end = if uses_sentence_boundaries(strategy_version) {
                sentence_segments::preferred_boundary(text, start, end)
            } else {
                None
            };
            if let Some(sentence_end) = sentence_end {
                end = sentence_end;
            } else {
                if let Some(newline) = text[start..end].rfind('\n').filter(|i| *i > max / 2) {
                    end = start + newline + 1;
                }
                if uses_sentence_boundaries(strategy_version) {
                    boundary_issues.push(json!({
                        "code": FRAGMENT_BOUNDARY_CODE,
                        "message": "片段长度内没有识别到句末，需结合相邻原文核对边界。",
                        "source_id": source.source_id,
                        "page_number": page_number,
                        "page_sha256": page_sha,
                        "cut_byte": end,
                    }));
                }
            }
        }
        units.push(Unit {
            unit_id: uuid::Uuid::new_v4().to_string(),
            source_id: source.source_id.clone(),
            source_sha256: source.source_sha256.clone(),
            page_number,
            page_sha256: page_sha.into(),
            bbox: [0.0, 0.0, width, height],
            source_status: page["status"].as_str().unwrap_or("pending").into(),
            start_byte: start,
            end_byte: end,
            text: text[start..end].into(),
            issue_codes: issues.clone(),
        });
        start = end;
    }
    Ok((units, boundary_issues))
}

fn check_stop(store: &Store, id: &str, cancel: &AtomicBool) -> Result<(), ProjectError> {
    if cancel.load(Ordering::SeqCst) || store.should_stop(id)? {
        return Err(error(
            "COMPILE_PAUSED",
            "停止新调度；在途消耗按实际回执保存。",
        ));
    }
    Ok(())
}

const PAUSE_DRAIN: Duration = Duration::from_secs(2);

fn check_transfer(
    store: &Store,
    run_id: &str,
    cancel: &AtomicBool,
    started: bool,
    pause_at: &Cell<Option<Instant>>,
) -> Result<(), ProjectError> {
    if !started {
        return check_stop(store, run_id, cancel);
    }
    let (paused, cancelled) = store.stop_flags(run_id)?;
    if !cancelled && !cancel.load(Ordering::SeqCst) {
        if !paused {
            return Ok(());
        }
        let since = pause_at.get().unwrap_or_else(Instant::now);
        pause_at.set(Some(since));
        if since.elapsed() < PAUSE_DRAIN {
            return Ok(());
        }
    }
    Err(error("COMPILE_PAUSED", "在途请求已停止，保留实际回执。"))
}

fn finish_source_pages(
    project: &Path,
    run_id: &str,
    source_id: &str,
    cancel: &Arc<AtomicBool>,
) -> Result<(), ProjectError> {
    let finished = Arc::new(AtomicBool::new(false));
    let parser_cancel = Arc::new(AtomicBool::new(false));
    let watcher_project = project.to_owned();
    let watcher_run = run_id.to_owned();
    let watcher_finished = finished.clone();
    let watcher_cancel = parser_cancel.clone();
    let outer_cancel = cancel.clone();
    let watcher = std::thread::spawn(move || {
        let control = required(&watcher_project);
        while !watcher_finished.load(Ordering::SeqCst) {
            if outer_cancel.load(Ordering::SeqCst) {
                watcher_cancel.store(true, Ordering::SeqCst);
                break;
            }
            match &control {
                Ok(store) if store.should_stop(&watcher_run).unwrap_or(true) => {
                    watcher_cancel.store(true, Ordering::SeqCst);
                    break;
                }
                Err(_) => {
                    watcher_cancel.store(true, Ordering::SeqCst);
                    break;
                }
                _ => std::thread::sleep(Duration::from_millis(20)),
            }
        }
    });
    if cancel.load(Ordering::SeqCst) {
        parser_cancel.store(true, Ordering::SeqCst);
    }
    let result = corpus::process(project, source_id, parser_cancel);
    finished.store(true, Ordering::SeqCst);
    let _ = watcher.join();
    result.map(|_| ())
}

pub fn run(
    project: &Path,
    run_id: &str,
    cancel: Arc<AtomicBool>,
) -> Result<RunSummary, ProjectError> {
    run_at_pause_revision(project, run_id, cancel, None)
}

pub const PAUSE_REVISION_ENV: &str = "NOETOME_COMPILE_PAUSE_REVISION";

pub fn launch_pause_revision(
    project: &Path,
    run_id: &str,
    supplied: Option<u32>,
) -> Result<u32, ProjectError> {
    match supplied {
        Some(revision) => Ok(revision),
        None => required(project)?.current_pause_revision(run_id),
    }
}

fn run_at_pause_revision(
    project: &Path,
    run_id: &str,
    cancel: Arc<AtomicBool>,
    expected: Option<u32>,
) -> Result<RunSummary, ProjectError> {
    let store = required(project)?;
    let _lease = store.lease(run_id)?;
    let previous = store.summary(run_id)?;
    let expected = expected.unwrap_or(previous.pause_revision);
    if previous.status != "cancelled"
        && (previous.error.is_some() || previous.pause_revision != expected)
    {
        // A service/protocol failure closes scheduling until the operator
        // explicitly retries. Reopening alone never clears that stop reason.
        drop(_lease);
        return status(project, run_id);
    }
    store.read_snapshot()?.verify_dispositions(run_id)?;
    let config = store.config(run_id)?;
    provider::validate_config(&config)?;
    let credential = if config.transport_mode == "local_openai" {
        String::new()
    } else {
        std::env::var(&config.credential_env)
            .map_err(|_| error("COMPILE_CREDENTIAL", "所选凭据未注入，未发送模型请求。"))?
    };
    validate_credential(&config, &credential)?;
    let mut budget = BudgetAuthority::open(&config.usage_ledger)?;
    if !store.resume_at(run_id, expected)? {
        drop(_lease);
        return status(project, run_id);
    }
    let outcome = execute(
        project,
        run_id,
        &store,
        &config,
        &credential,
        &mut budget,
        &cancel,
    );
    if let Err(e) = outcome {
        if e.code() == "COMPILE_PAUSED" {
            if cancel.load(Ordering::SeqCst) {
                store.pause(run_id)?;
            }
        } else {
            store.set_error(run_id, e.code(), &e.to_string())?;
            store.set_status(
                run_id,
                if e.code().contains("BUDGET") {
                    "budget_stop"
                } else {
                    "failed"
                },
                "extracting",
            )?;
        }
    }
    store.pin_export_budget(run_id, &mut budget)?;
    drop(_lease);
    status(project, run_id)
}

fn validate_credential(config: &CompileConfig, credential: &str) -> Result<(), ProjectError> {
    if config.transport_mode != "local_openai"
        && (credential.is_empty()
            || credential.len() > 8192
            || !credential.bytes().all(|b| (33..=126).contains(&b))
            || (config.transport_mode == "local_http_test"
                && !credential.starts_with("noetome-test-")))
    {
        return Err(error(
            "COMPILE_CREDENTIAL",
            "所选凭据格式无效或不属于测试凭据，未发送模型请求。",
        ));
    }
    Ok(())
}

const MAX_CONSECUTIVE_UNIT_FAILURES: u64 = 5;

fn unit_scoped_failure(e: &ProjectError) -> bool {
    matches!(
        e.code(),
        "COMPILE_REQUEST_FAILED" | "COMPILE_CANDIDATE_FAILED"
    )
}

fn handle_unit_result(
    result: Result<(), ProjectError>,
    store: &Store,
    run_id: &str,
) -> Result<(), ProjectError> {
    if let Err(failure) = result {
        if !unit_scoped_failure(&failure) {
            return Err(failure);
        }
    }
    if store.consecutive_failures(run_id)? >= MAX_CONSECUTIVE_UNIT_FAILURES {
        return Err(error(
            "COMPILE_UNIT_FAILURES",
            "连续五个片段无有效候选，已停止新请求；检查问题后显式重试。",
        ));
    }
    Ok(())
}

fn recover_without_receipt(
    store: &Store,
    run_id: &str,
    budget: &mut BudgetAuthority,
    attempt: &Attempt,
    directory: &Path,
) -> Result<(), ProjectError> {
    let attempt_key = key(run_id, attempt);
    let entry = budget.attempt(&attempt_key)?;
    if attempt.state == "response_saved"
        || attempt.response_sha256.is_some()
        || attempt.receipt_sha256.is_some()
        || entry
            .as_ref()
            .is_some_and(|record| record.request.request_sha256 != attempt.request_sha256)
    {
        return Err(error("COMPILE_RECEIPT", "已封存回执缺失或请求绑定改变。"));
    }
    let request = directory.join("request-body.json");
    let intact = match fs::symlink_metadata(&request) {
        Ok(_) => sha256(&read_artifact(&request, 256 * 1024)?) == attempt.request_sha256,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            entry.is_none() && attempt.state == "prepared"
        }
        Err(err) => return Err(ProjectError::io(&request, err)),
    };
    if !intact {
        return Err(error(
            "COMPILE_REQUEST_CHANGED",
            "请求原件缺失或变化，停止调度，不释放预留。",
        ));
    }
    match entry.map(|record| record.state) {
        Some(BudgetAttemptState::Sent) => {
            return store.reject_batch(
                run_id,
                &attempt.unit_id,
                "COMPILE_USAGE_UNKNOWN",
                "已发送请求缺完整回执，保留旧预留；显式重试另建attempt。",
                Some(store::FailureEvidence::UnknownUsage(attempt, None)),
            );
        }
        Some(state @ (BudgetAttemptState::Reserved | BudgetAttemptState::NotSent)) => {
            let proof = serde_json::to_vec(&json!({
                "schema_version":1,"request_id":attempt.request_id,
                "request_sha256":attempt.request_sha256,"network_attempts":0,
                "reason":"Durable budget state remained Reserved; mark_sent was never committed"
            }))
            .map_err(|_| error("COMPILE_ENCODING", "零发送证明编码失败。"))?;
            let path = directory.join("not-sent.json");
            if state == BudgetAttemptState::Reserved {
                save_artifact(&path, &proof)?;
            } else if read_artifact(&path, 65536)? != proof {
                return Err(error("COMPILE_RECEIPT", "原零发送证明改变。"));
            }
            budget.settle(
                &attempt_key,
                &BudgetSettlement {
                    network_attempts: 0,
                    usage: None,
                    receipt_sha256: sha256(&proof),
                },
            )?;
        }
        None if attempt.state == "prepared" => {}
        _ => {
            return Err(error(
                "COMPILE_RECEIPT",
                "已结算回执或发送记录缺失，停止调度。",
            ));
        }
    }
    store.mark_unit_failed(
        run_id,
        &attempt.unit_id,
        "COMPILE_NOT_SENT",
        "准备中断，未发送；重试使用新attempt且历史保留。",
    )
}

fn execute(
    project: &Path,
    run_id: &str,
    store: &Store,
    config: &CompileConfig,
    credential: &str,
    budget: &mut BudgetAuthority,
    cancel: &Arc<AtomicBool>,
) -> Result<(), ProjectError> {
    for source in &store.summary(run_id)?.sources {
        let current = corpus::verify_source(project, &source.source_id)?;
        if current.content_sha256.as_deref() != Some(&source.source_sha256)
            || current.page_count != Some(source.physical_pages)
        {
            return Err(error(
                "COMPILE_SOURCE_CHANGED",
                "原件快照或全书页分母变化。",
            ));
        }
        if current.processed_pages < source.physical_pages {
            store.set_status(run_id, "running", "preparing")?;
            check_stop(store, run_id, cancel)?;
            finish_source_pages(project, run_id, &source.source_id, cancel)?;
            check_stop(store, run_id, cancel)?;
        }
    }
    store.set_status(run_id, "running", "preparing")?;
    while let Some((source, number)) = store.next_unprepared_page(run_id)? {
        check_stop(store, run_id, cancel)?;
        let snapshot = corpus::page_snapshot(project, &source.source_id, number)?;
        let page = &snapshot["page"];
        let sha = snapshot["page_sha256"]
            .as_str()
            .ok_or_else(|| error("COMPILE_PAGE", "页原字节摘要缺失。"))?;
        let (units, boundary_issues) = chunks(
            &source,
            page,
            sha,
            config.max_chunk_bytes,
            config.strategy_version()?,
        )?;
        let issues = page["issues"].as_array().cloned().unwrap_or_default();
        store.save_prepared_page(
            run_id,
            &source,
            number,
            sha,
            page["status"]
                .as_str()
                .ok_or_else(|| error("COMPILE_PAGE", "页状态缺失。"))?,
            units,
            issues,
            &boundary_issues,
        )?;
    }
    store.set_status(run_id, "running", "extracting")?;
    store.restore_failure_history(run_id, budget)?;
    handle_unit_result(Ok(()), store, run_id)?;
    for attempt in store.attempts_needing_recovery(run_id)? {
        check_stop(store, run_id, cancel)?;
        let unit = store.unit(run_id, &attempt.unit_id)?;
        let directory = store.attempt_directory(run_id, &attempt)?;
        let receipt = directory.join("receipt.json");
        if receipt
            .try_exists()
            .map_err(|err| ProjectError::io(&receipt, err))?
        {
            handle_unit_result(
                finish(
                    project, run_id, store, config, budget, &unit, &attempt, credential,
                ),
                store,
                run_id,
            )?;
        } else {
            recover_without_receipt(store, run_id, budget, &attempt, &directory)?;
            handle_unit_result(Ok(()), store, run_id)?;
        }
    }
    while let Some(unit) = store.next_unit(run_id)? {
        check_stop(store, run_id, cancel)?;
        let current_page = corpus::page_revision(
            project,
            &unit.source_id,
            unit.page_number,
            &unit.page_sha256,
        )?;
        if current_page["status"] != unit.source_status
            || current_page["text"]
                .as_str()
                .and_then(|t| t.get(unit.start_byte..unit.end_byte))
                != Some(&unit.text)
        {
            return Err(error(
                "COMPILE_SOURCE_CHANGED",
                "固定来源切片与准备记录不同。",
            ));
        }
        let context = if uses_compact_wire(config.strategy_version()?) {
            Vec::new()
        } else {
            store.context_concepts(run_id, &unit.text, 16)?
        };
        let request_id = uuid::Uuid::new_v4().to_string();
        let prepared = provider::prepare_with_source_page(
            store.project_id(),
            run_id,
            &request_id,
            &unit,
            config,
            &context,
            &current_page,
        )?;
        if !credential.is_empty()
            && crate::extraction_api::credential_echo(&prepared.body, credential)
        {
            return Err(error("COMPILE_CREDENTIAL_ECHO", "请求含外部凭据，未发送。"));
        }
        let request_sha = sha256(&prepared.body);
        let mut attempt = match store.begin_attempt(run_id, &unit, &request_id, &request_sha) {
            Err(stopped) if stopped.code() == "COMPILE_STOPPED" => {
                check_stop(store, run_id, cancel)?;
                return Err(stopped);
            }
            result => result?,
        };
        let directory = store.root.join(&attempt.directory);
        save_artifact(&directory.join("request-body.json"), &prepared.body)?;
        // Metering uses an estimate for unresolved requests, not a generation cap.
        let output_estimate = if config.metered() {
            32_768
        } else {
            config.max_output_tokens
        };
        let reservation = (prepared.body.len() as u64)
            .checked_add(1024)
            .and_then(|n| n.checked_add(output_estimate))
            .ok_or_else(|| error("COMPILE_BUDGET", "请求保守预留溢出。"))?;
        let request = BudgetRequest {
            key: key(run_id, &attempt),
            request_sha256: request_sha.clone(),
            reserved_tokens: reservation,
        };
        let reserved = if config.metered() {
            budget.reserve_metered(&request)
        } else {
            budget.reserve(&request)
        }?;
        if reserved.state != BudgetAttemptState::Reserved {
            return Err(error("COMPILE_RECEIPT", "原请求已发送或已结算，不再派发。"));
        }
        let pause_at = Cell::new(None);
        let transport = crate::extraction_api_transport::send_with_start(
            &config.endpoint,
            credential,
            &prepared.body,
            (!config.metered()).then(|| Duration::from_millis(config.request_timeout_ms)),
            1024 * 1024,
            &|started| check_transfer(store, run_id, cancel, started, &pause_at),
            |before_commit| {
                attempt.state = "sending".into();
                store.update_attempt(run_id, &attempt)?;
                check_stop(store, run_id, cancel)?;
                if config.metered() {
                    budget.mark_metered_sent_if(&reserved.request.key, before_commit)
                } else {
                    budget.mark_sent_if(&reserved.request.key, before_commit)
                }
            },
        )
        .unwrap_or_else(|failure| crate::extraction_api_transport::TransportResult {
            status: None,
            request_id: None,
            body: Vec::new(),
            complete: false,
            attempts: 0,
            failure: Some(failure),
        });
        if transport.attempts == 0
            && budget.attempt(&reserved.request.key)?.is_none_or(|record| {
                record.state != BudgetAttemptState::Reserved
                    || record.request.request_sha256 != request_sha
            })
        {
            return Err(error(
                "COMPILE_RECEIPT",
                "发送许可状态变化，不能封存零次回执。",
            ));
        }
        if !credential.is_empty()
            && crate::extraction_api::credential_echo(&transport.body, credential)
        {
            store.mark_unit_failed(
                run_id,
                &unit.unit_id,
                "COMPILE_CREDENTIAL_ECHO",
                "模型回显凭据，未保存泄密原件；预留保持未知。",
            )?;
            return Err(error(
                "COMPILE_CREDENTIAL_ECHO",
                "模型回显凭据；已停止新请求，预留保持未知。",
            ));
        }
        save_artifact(&directory.join("response.bin"), &transport.body)?;
        let receipt = provider::Receipt {
            schema_version: 1,
            request_id,
            request_sha256: request_sha,
            status: transport.status,
            network_attempts: transport.attempts,
            complete: transport.complete,
            response_sha256: sha256(&transport.body),
            response_bytes: transport.body.len() as u64,
            failure_code: transport.failure.as_ref().map(|e| e.code().into()),
        };
        let bytes = serde_json::to_vec(&receipt)
            .map_err(|_| error("COMPILE_ENCODING", "回执编码失败。"))?;
        save_artifact(&directory.join("receipt.json"), &bytes)?;
        attempt.state = "response_saved".into();
        attempt.response_sha256 = Some(receipt.response_sha256);
        attempt.receipt_sha256 = Some(sha256(&bytes));
        store.update_attempt(run_id, &attempt)?;
        handle_unit_result(
            finish(
                project, run_id, store, config, budget, &unit, &attempt, credential,
            ),
            store,
            run_id,
        )?;
    }
    finish_run(store, run_id)
}

fn finish_run(store: &Store, run_id: &str) -> Result<(), ProjectError> {
    let summary = store.summary(run_id)?;
    store.set_status(
        run_id,
        if summary.units_failed > 0 || summary.unresolved_pages > 0 || summary.pending_ocr_pages > 0
        {
            "needs_review"
        } else {
            "completed"
        },
        "finished",
    )
}

struct AttemptArtifacts {
    receipt: provider::Receipt,
    receipt_sha256: String,
    response: Vec<u8>,
    body: Vec<u8>,
}

fn read_attempt_artifacts(
    directory: &Path,
    attempt: &Attempt,
) -> Result<AttemptArtifacts, ProjectError> {
    let receipt_bytes = read_artifact(&directory.join("receipt.json"), 65536)?;
    let receipt_sha256 = sha256(&receipt_bytes);
    let receipt: provider::Receipt = serde_json::from_slice(&receipt_bytes)
        .map_err(|_| error("COMPILE_RECEIPT", "回执不可读。"))?;
    let response = read_artifact(&directory.join("response.bin"), 1024 * 1024)?;
    let body = read_artifact(&directory.join("request-body.json"), 256 * 1024)?;
    if receipt.schema_version != 1
        || receipt.network_attempts > 1
        || receipt.network_attempts == 0
            && (receipt.status.is_some()
                || receipt.complete
                || !response.is_empty()
                || receipt.failure_code.as_deref().is_none_or(str::is_empty)
                || attempt.receipt_sha256.is_some() != attempt.response_sha256.is_some()
                || attempt.receipt_sha256.is_some() != (attempt.state == "response_saved"))
        || receipt.network_attempts == 1
            && receipt.failure_code.as_deref() == Some("COMPILE_NOT_SENT")
        || receipt.status.is_some_and(|s| !(100..=599).contains(&s))
        || sha256(&body) != attempt.request_sha256
        || receipt.request_sha256 != attempt.request_sha256
        || receipt.request_id != attempt.request_id
        || receipt.response_sha256 != sha256(&response)
        || receipt.response_bytes != response.len() as u64
        || attempt
            .response_sha256
            .as_ref()
            .is_some_and(|s| s != &receipt.response_sha256)
        || attempt
            .receipt_sha256
            .as_ref()
            .is_some_and(|saved| saved != &receipt_sha256)
    {
        return Err(error("COMPILE_RECEIPT", "请求/响应/回执原件不一致。"));
    }
    Ok(AttemptArtifacts {
        receipt,
        receipt_sha256,
        response,
        body,
    })
}

fn finish(
    project: &Path,
    run_id: &str,
    store: &Store,
    config: &CompileConfig,
    budget: &mut BudgetAuthority,
    unit: &Unit,
    attempt: &Attempt,
    credential: &str,
) -> Result<(), ProjectError> {
    let directory = store.attempt_directory(run_id, attempt)?;
    let AttemptArtifacts {
        receipt,
        receipt_sha256,
        response,
        body,
    } = read_attempt_artifacts(&directory, attempt)?;
    if !credential.is_empty() && crate::extraction_api::credential_echo(&response, credential) {
        return Err(error("COMPILE_RECEIPT", "请求/响应/回执原件不一致。"));
    }
    if receipt.network_attempts == 0 && attempt.receipt_sha256.is_none() {
        let record = budget
            .attempt(&key(run_id, attempt))?
            .filter(|record| record.request.request_sha256 == attempt.request_sha256)
            .ok_or_else(|| error("COMPILE_RECEIPT", "零次回执缺少匹配的请求预留。"))?;
        match record.state {
            BudgetAttemptState::Reserved => {}
            BudgetAttemptState::Sent => {
                let digest = receipt_sha256;
                return store.reject_batch(
                    run_id,
                    &unit.unit_id,
                    "COMPILE_USAGE_UNKNOWN",
                    &format!(
                        "请求 {} 已取得发送许可，零次回执 {digest} 未封存；按未知用量保留预留，不重发原请求。",
                        attempt.request_id
                    ),
                    Some(store::FailureEvidence::UnknownUsage(attempt, Some(&digest))),
                );
            }
            _ => {
                return Err(error(
                    "COMPILE_RECEIPT",
                    "未封存的零次回执与已结算状态不符。",
                ));
            }
        }
    }
    // A crash can occur after both files are durable but before these pins were
    // recorded. Seal the verified originals before committing their knowledge.
    let mut sealed = attempt.clone();
    sealed.state = "response_saved".into();
    sealed.response_sha256 = Some(receipt.response_sha256.clone());
    sealed.receipt_sha256 = Some(receipt_sha256.clone());
    store.update_attempt(run_id, &sealed)?;
    let settled = budget.settle(
        &key(run_id, attempt),
        &BudgetSettlement {
            network_attempts: receipt.network_attempts,
            usage: if receipt.complete {
                provider::usage(&response)
            } else {
                None
            },
            receipt_sha256,
        },
    )?;
    if settled.state == BudgetAttemptState::NotSent {
        store.mark_unit_failed(
            run_id,
            &unit.unit_id,
            "COMPILE_NOT_SENT",
            "传输未启动，已释放预留，未计入连续失败。",
        )?;
        return Err(
            if receipt.failure_code.as_deref() == Some("COMPILE_PAUSED") {
                error("COMPILE_PAUSED", "发包前停止，未消耗模型额度。")
            } else {
                error("COMPILE_NOT_SENT", "请求未发送，检查传输配置后显式重试。")
            },
        );
    }
    // Settle first: a provider exceeding the request still consumed those tokens.
    // Stop before decoding or committing any knowledge from that response.
    let input_limit = (body.len() as u64)
        .checked_add(1024)
        .ok_or_else(|| error("COMPILE_BUDGET_STOP", "请求输入上限溢出。"))?;
    let usage = settled.settlement.as_ref().and_then(|s| s.usage.as_ref());
    let reserved = settled.request.reserved_tokens;
    let overrun = if config.metered() {
        false
    } else if let Some(usage) = usage {
        usage.input_tokens > input_limit
            || usage.output_tokens > config.max_output_tokens
            || usage.total_tokens > reserved
    } else {
        receipt.complete
            && provider::reported_overrun(
                &response,
                input_limit,
                config.max_output_tokens,
                reserved,
            )
    };
    if overrun {
        let message = if usage.is_some() {
            "实际用量超过单请求上限；已如实结算，未提交知识并停止后续请求。"
        } else {
            "回执报告超出单请求上限，用量无法完整核实。保留未知占额，未提交知识并停止后续请求。"
        };
        store.mark_unit_failed(run_id, &unit.unit_id, "COMPILE_BUDGET_STOP", message)?;
        return Err(error("COMPILE_BUDGET_STOP", message));
    }
    if provider::service_stop(&receipt, &response) {
        let message = format!(
            "模型服务拒绝请求（HTTP {:?}），已停止调度；检查原服务及额度后显式重试。",
            receipt.status
        );
        store.mark_unit_failed(run_id, &unit.unit_id, "COMPILE_SERVICE_STOP", &message)?;
        return Err(error("COMPILE_SERVICE_STOP", message));
    }
    if !receipt.complete || receipt.failure_code.is_some() || receipt.status != Some(200) {
        store.mark_unit_failed(
            run_id,
            &unit.unit_id,
            receipt.failure_code.as_deref().unwrap_or("COMPILE_HTTP"),
            "请求未完整成功；原件与实际/未知用量保留。",
        )?;
        if receipt.failure_code.as_deref() == Some("COMPILE_PAUSED") {
            return Err(error(
                "COMPILE_PAUSED",
                "在途请求已停止并保留回执与未知预留。",
            ));
        }
        return Err(error(
            "COMPILE_REQUEST_FAILED",
            format!(
                "请求失败（HTTP {:?}，{}）；实际/未知用量保留。",
                receipt.status,
                receipt.failure_code.as_deref().unwrap_or("COMPILE_HTTP")
            ),
        ));
    }
    let payload: Value =
        serde_json::from_slice(&body).map_err(|_| error("COMPILE_REQUEST", "请求原件不可读。"))?;
    let input: Value = serde_json::from_str(
        payload["messages"][1]["content"]
            .as_str()
            .ok_or_else(|| error("COMPILE_REQUEST", "请求上下文缺失。"))?,
    )
    .map_err(|_| error("COMPILE_REQUEST", "请求上下文不可读。"))?;
    let context: Vec<ConceptContext> = if uses_compact_wire(config.strategy_version()?) {
        Vec::new()
    } else {
        serde_json::from_value(input["request"]["existing_concepts"].clone())
            .map_err(|_| error("COMPILE_REQUEST", "原语义上下文不可读。"))?
    };
    let page = corpus::page_revision(
        project,
        &unit.source_id,
        unit.page_number,
        &unit.page_sha256,
    )?;
    let prepared = provider::prepare_with_source_page(
        store.project_id(),
        run_id,
        &attempt.request_id,
        unit,
        config,
        &context,
        &page,
    )?;
    if prepared.body != body {
        return Err(error(
            "COMPILE_REQUEST_CHANGED",
            "原策略或上下文发生变化，不重写已发送请求。",
        ));
    }
    let mut decisions = Vec::new();
    match provider::decode_with_decisions(&response, &prepared, &attempt.request_id, &mut decisions)
    {
        Ok(candidates) if candidates.atoms.is_empty() => store.mark_unit_failed(
            run_id,
            &unit.unit_id,
            "COMPILE_NO_ATOMS",
            "本片段无可确认候选；保留未解决范围，不假报知识覆盖。",
        ),
        Ok(candidates) => store.commit_batch(
            run_id,
            unit,
            &sealed,
            AcceptedBatch {
                candidates,
                allowed_existing_concepts: context.into_iter().map(|c| c.concept).collect(),
            },
        ),
        Err(e) => {
            store.reject_batch(
                run_id,
                &unit.unit_id,
                e.code(),
                &e.to_string(),
                Some(store::FailureEvidence::Dispositions(&sealed, &decisions)),
            )?;
            Err(error(
                "COMPILE_CANDIDATE_FAILED",
                format!("候选协议校验失败，已保留原件：{e}"),
            ))
        }
    }
}
