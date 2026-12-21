use super::*;
use crate::extraction_api_transport::{TransportResult, send_with_start};
use crate::production_budget::{
    BudgetAttemptKey, BudgetRequest, BudgetUsage, DRAFT_BATCH_LIMIT, DRAFT_RUN, DraftBudget,
};
use crate::project::ProjectError;
use std::time::Duration;

mod audit;
mod selection;
pub use selection::validate_reading_ids;
mod spans;
#[cfg(test)]
mod tests;
mod wire;

pub const REQUEST_TIMEOUT_SECONDS: u64 = 300;

type Start<'a> = dyn FnMut(
        &dyn Fn() -> std::result::Result<(), ProjectError>,
    ) -> std::result::Result<(), ProjectError>
    + 'a;

fn work_root(work: &Path) -> Result<PathBuf> {
    let root = files::directory(&crate::project::check_components(work)?)?;
    for ancestor in root.ancestors() {
        for name in [".noetome-compile", ".noetome-corpus", ".obsidian"] {
            check(
                files::absent(&ancestor.join(name))?,
                "不能在项目或 Vault 内执行",
            )?;
        }
    }
    crate::compile_identity::sqlite_identity(&root.join("draft.sqlite"))?;
    Ok(root)
}

fn lock(work: &Path) -> Result<fs::File> {
    let path = work.join("live.lock");
    let file = match fs::File::create_new(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            crate::compile_identity::identity(&path)?;
            fs::File::open(path)?
        }
        Err(error) => return Err(error.into()),
    };
    file.try_lock().map_err(|_| "本工作目录已有执行者")?;
    Ok(file)
}

fn paused(work: &Path) -> Result<bool> {
    Ok(store::pause_state(work)?.paused)
}

pub fn pause(work: &Path) -> Result<Value> {
    let root = work_root(work)?;
    let state = store::open(&root)?;
    let revision = store::change_pause(&root, &state.job, None)?;
    Ok(json!({"job":state.job,"pause_requested":true,"pause_revision":revision}))
}

enum Intent {
    Run,
    Resume(Option<i64>),
}

fn authorize(
    root: &Path,
    intent: Intent,
    sources: impl FnOnce() -> Result<Snapshot>,
) -> Result<(State, Option<i64>)> {
    let observed = match intent {
        Intent::Run => None,
        Intent::Resume(expected) => {
            let control = store::pause_state(root)?;
            check(
                expected.is_none_or(|revision| revision == control.revision),
                "暂停版本已变化，请重新确认",
            )?;
            Some(control)
        }
    };
    let state = store::authorized(root, sources()?)?;
    check(
        observed.as_ref().is_none_or(|pause| pause.job == state.job),
        "暂停作业已变化",
    )?;
    Ok((state, observed.map(|pause| pause.revision)))
}

fn local_path(path: &Path) -> Result<()> {
    check(
        path.is_absolute()
            && path.file_name().is_some()
            && matches!(path.components().next(), Some(std::path::Component::Prefix(prefix))
        if matches!(prefix.kind(), std::path::Prefix::Disk(_))),
        "需要本机绝对路径",
    )?;
    crate::project::check_components(path)?;
    Ok(())
}

fn approve(
    work: &Path,
    main: &Path,
    overlap: &Path,
    intent: Intent,
) -> Result<(PathBuf, State, Option<i64>)> {
    check(cfg!(windows) && !cfg!(test), "仅允许 Windows 原生生产通道")?;
    local_path(work)?;
    let root = work_root(work)?;
    let (state, resume) = authorize(&root, intent, || {
        local_path(main)?;
        local_path(overlap)?;
        Snapshot::approved(main, overlap)
    })?;
    Ok((root, state, resume))
}

pub fn status(work: &Path, main: &Path, overlap: &Path) -> Result<Value> {
    let (root, initial, _) = approve(work, main, overlap, Intent::Run)?;
    let mut budget = DraftBudget::open_readonly()?;
    audit::load(&root, &initial, &mut budget)?.report(&root)
}

/// Called with the work lock held by the desktop session or the CLI.
/// Recheck the exact receipts and bind to the previously displayed edition.
fn local_state(
    work: &Path,
    main: &Path,
    overlap: &Path,
    expected: &str,
) -> Result<(PathBuf, State)> {
    let (root, initial, _) = approve(work, main, overlap, Intent::Run)?;
    let mut budget = DraftBudget::open_readonly()?;
    let audit = audit::load(&root, &initial, &mut budget)?;
    let state = audit.local_edition(&root)?;
    check(
        state
            .edition
            .as_ref()
            .is_some_and(|ed| ed.digest == expected),
        "本地编排在确认后发生变化",
    )?;
    Ok((root, state))
}

/// Only this explicit, local action returns the phrasings and shared quote.
/// Keep private reading material out of ordinary audit and progress reports.
pub fn local_pairs(work: &Path, main: &Path, overlap: &Path, expected: &str) -> Result<Value> {
    let (_, state) = local_state(work, main, overlap, expected)?;
    state.reading_pairs()
}

/// Keep the original local-edition API and byte format for callers that
/// do not opt into changing the reading presentation.
pub fn local_vault(
    work: &Path,
    main: &Path,
    overlap: &Path,
    output: &Path,
    expected: &str,
    verify: bool,
) -> Result<Value> {
    local_vault_with_reading(work, main, overlap, output, expected, verify, &[])
}

pub fn local_vault_with_reading(
    work: &Path,
    main: &Path,
    overlap: &Path,
    output: &Path,
    expected: &str,
    verify: bool,
    parallel: &[usize],
) -> Result<Value> {
    let (root, state) = selected(work, main, overlap, output, expected, parallel)?;
    if verify {
        vault::verify(&state, output)
    } else {
        vault::export(&state, &root, output)
    }
}

fn selected(
    work: &Path,
    main: &Path,
    overlap: &Path,
    output: &Path,
    expected: &str,
    parallel: &[usize],
) -> Result<(PathBuf, State)> {
    validate_reading_ids(parallel)?;
    local_path(output)?;
    let (root, mut state) = local_state(work, main, overlap, expected)?;
    if !parallel.is_empty() {
        state.select_reading(parallel)?;
    }
    Ok((root, state))
}

/// Explicit, read-only view of an existing local edition. The caller holds
/// live.lock. Ordinary verify/status replies never include the text.
pub fn local_read(
    work: &Path,
    main: &Path,
    overlap: &Path,
    output: &Path,
    expected: &str,
    parallel: &[usize],
) -> Result<Value> {
    let (_, state) = selected(work, main, overlap, output, expected, parallel)?;
    vault::read(&state, output)
}

fn recover(work: &Path, initial: &State, budget: &mut DraftBudget) -> Result<Value> {
    let _lock = lock(work)?;
    let audit = audit::load(work, initial, budget)?;
    if audit.unsealed_response {
        return audit.report(work);
    }
    if let Some((head, action, bytes)) = audit.missing {
        store::append_at(work, action, &bytes, Some(&head))?;
        return audit::load(work, initial, budget)?.report(work);
    }
    audit.report(work)
}

pub fn recheck(work: &Path, main: &Path, overlap: &Path) -> Result<Value> {
    let (root, initial, _) = approve(work, main, overlap, Intent::Run)?;
    let mut budget = DraftBudget::open()?;
    recover(&root, &initial, &mut budget)
}

fn drive(
    work: &Path,
    initial: &State,
    budget: &mut DraftBudget,
    limit: u32,
    resume: Option<i64>,
    credential: &str,
    mut send: impl FnMut(&[u8], &mut Start<'_>) -> std::result::Result<TransportResult, ProjectError>,
) -> Result<Value> {
    check(limit > 0, "批数须为正整数")?;
    check(
        !credential.is_empty()
            && credential.len() <= 8192
            && credential.bytes().all(|byte| byte.is_ascii_graphic()),
        "凭据不可用",
    )?;
    let _lock = lock(work)?;
    let mut audit = audit::load(work, initial, budget)?;
    check(
        !audit.unsealed_response,
        "本轮有已获发送许可但未结算的请求，预留仍占额度。已停止发送，请核查原始记录",
    )?;
    check(audit.missing.is_none(), "正式响应待恢复，请先 recheck")?;
    check(
        audit.window.metered || limit <= DRAFT_BATCH_LIMIT,
        "旧作业每次至多 48 批",
    )?;
    check(!audit.window.request_overrun, "本轮已有请求用量超限，停止")?;
    check(!audit.trial_required || limit == 1, "首次只允许一次试发")?;
    if let Some(revision) = resume {
        store::change_pause(work, &initial.job, Some(revision))?;
    } else {
        check(!audit.retry, "上次尝试未通过，确认后方可 resume")?;
        check(!paused(work)?, "已暂停，请明确 resume")?;
    }
    for _ in 0..limit {
        if paused(work)? || audit.state.plan.is_some() {
            break;
        }
        let state = &audit.state;
        let prepared = wire::prepare_for_job(
            work,
            state,
            audit.attempts.len() as u32 + 1,
            &uuid::Uuid::new_v4().to_string(),
            audit.window.metered,
        )?;
        check(
            audit.window.metered
                || prepared.request.reserved_tokens <= audit.window.available_tokens,
            "原累计余额不足或单次用量超限，停止",
        )?;
        let directory = audit::start(work, &prepared, credential)?;
        if paused(work)? {
            break;
        }
        budget.reserve(&prepared.request)?;
        let response = send(&prepared.body, &mut |deadline| {
            if !store::open(work).is_ok_and(|current| current.head == state.head)
                || files::pinned(
                    &directory.join("request-body.json"),
                    &prepared.request.request_sha256,
                )
                .is_err()
            {
                return Err(ProjectError::new("DRAFT_CHANGED", 3, "发送前检查不符。"));
            }
            let recheck = || {
                if paused(work).unwrap_or(true) {
                    return Err(ProjectError::new("DRAFT_PAUSED", 3, "暂停，未发送。"));
                }
                deadline()
            };
            budget.sent(&prepared.request.key, recheck)?;
            recheck()
        })?;
        let decision = audit::finish(state, budget, &prepared, &directory, response, credential)?;
        let Some(bytes) = decision.envelope else {
            return Err(
                format!("本次未通过：{}。已停止，详见 live status。", decision.code).into(),
            );
        };
        let before = (
            state.apply_action() == review::SUPPLEMENT,
            state.checking_support(),
            state.sections.is_some() && state.coordination.is_none(),
        );
        store::append_at(work, state.apply_action(), &bytes, Some(&state.head))?;
        audit = audit::load(work, initial, budget)?;
        check(
            !audit.retry && !audit.unsealed_response && audit.missing.is_none(),
            "检查点未确认，已停止",
        )?;
        // Keep supplemental review, support, coordination and planning separate.
        if before
            != (
                audit.state.apply_action() == review::SUPPLEMENT,
                audit.state.checking_support(),
                audit.state.sections.is_some() && audit.state.coordination.is_none(),
            )
        {
            break;
        }
    }
    audit.report(work)
}

pub fn run(work: &Path, main: &Path, overlap: &Path, limit: u32, resume: bool) -> Result<Value> {
    let intent = if resume {
        Intent::Resume(None)
    } else {
        Intent::Run
    };
    run_live(work, main, overlap, limit, intent)
}

fn run_live(work: &Path, main: &Path, overlap: &Path, limit: u32, intent: Intent) -> Result<Value> {
    let (root, initial, resume) = approve(work, main, overlap, intent)?;
    let mut budget = DraftBudget::open()?;
    let credential = std::env::var("NOETOME_DIESW_API_KEY").map_err(|_| "受控子进程凭据缺失")?;
    let metered = budget.inspect(&initial.job)?.0.metered;
    let result = drive(
        &root,
        &initial,
        &mut budget,
        limit,
        resume,
        &credential,
        |body, start| {
            send_with_start(
                wire::ENDPOINT,
                &credential,
                body,
                (!metered).then(|| Duration::from_secs(REQUEST_TIMEOUT_SECONDS)),
                wire::RESPONSE_LIMIT,
                &|_| Ok(()),
                start,
            )
        },
    );
    let output = match &result {
        Ok(value) => value.to_string(),
        Err(error) => error.to_string(),
    };
    check(
        !crate::extraction_api::credential_echo(output.as_bytes(), &credential),
        "输出已阻止",
    )?;
    result
}

pub(super) fn execute(args: &[OsString]) -> Result<Value> {
    let Some((action, rest)) = args.split_first() else {
        return Err(HELP.into());
    };
    match (action.to_str(), rest) {
        (Some("local-pairs"), [work, main, overlap, digest]) => {
            let work = Path::new(work);
            for path in [work, Path::new(main), Path::new(overlap)] {
                local_path(path)?;
            }
            let _lock = lock(&work_root(work)?)?;
            local_pairs(
                work,
                Path::new(main),
                Path::new(overlap),
                digest.to_str().ok_or("本地编排摘要无效")?,
            )
        }
        (
            Some("local-export" | "local-verify" | "local-read"),
            [work, main, overlap, output, digest, options @ ..],
        ) => {
            let parallel = selection::parse(options)?;
            let work = Path::new(work);
            // The CLI acquires its own lock. Reject nonlocal paths before
            // opening the work directory or creating live.lock.
            for path in [work, Path::new(main), Path::new(overlap), Path::new(output)] {
                local_path(path)?;
            }
            let root = work_root(work)?;
            if action == "local-read" {
                let path = root.join("live.lock");
                crate::compile_identity::identity(&path)?;
                let file = fs::File::open(path)?;
                file.try_lock().map_err(|_| "本工作目录已有执行者")?;
                return local_read(
                    work,
                    Path::new(main),
                    Path::new(overlap),
                    Path::new(output),
                    digest.to_str().ok_or("本地编排摘要无效")?,
                    &parallel,
                );
            }
            let _lock = lock(&root)?;
            local_vault_with_reading(
                work,
                Path::new(main),
                Path::new(overlap),
                Path::new(output),
                digest.to_str().ok_or("本地编排摘要无效")?,
                action == "local-verify",
                &parallel,
            )
        }
        (Some("pause"), [work]) => pause(Path::new(work)),
        (Some("status"), [work, main, overlap]) => {
            status(Path::new(work), Path::new(main), Path::new(overlap))
        }
        (Some("recheck"), [work, main, overlap]) => {
            recheck(Path::new(work), Path::new(main), Path::new(overlap))
        }
        (Some("run" | "resume"), [work, limit, main, overlap, options @ ..]) => {
            let intent = match (action.to_str(), options) {
                (Some("run"), []) => Intent::Run,
                (Some("resume"), []) => Intent::Resume(None),
                (Some("resume"), [flag, revision]) if flag == "--pause-revision" => {
                    let revision = revision
                        .to_str()
                        .filter(|text| text.bytes().all(|byte| byte.is_ascii_digit()))
                        .and_then(|text| text.parse::<i64>().ok())
                        .ok_or("暂停版本无效")?;
                    Intent::Resume(Some(revision))
                }
                _ => return Err(HELP.into()),
            };
            let limit = limit
                .to_str()
                .and_then(|text| text.parse().ok())
                .ok_or("次数无效")?;
            run_live(
                Path::new(work),
                Path::new(main),
                Path::new(overlap),
                limit,
                intent,
            )
        }
        _ => Err(HELP.into()),
    }
}
