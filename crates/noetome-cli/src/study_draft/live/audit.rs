use super::*;
use crate::extraction_api::credential_echo;
use crate::production_budget::{BudgetAttempt, BudgetAttemptState, BudgetSettlement, DraftWindow};
use wire::{Decision, Prepared, Transfer};

pub(super) struct Audit {
    pub state: State,
    pub window: DraftWindow,
    pub attempts: Vec<Value>,
    pub trial_required: bool,
    pub retry: bool,
    pub unsealed_response: bool,
    pub missing: Option<(String, &'static str, Vec<u8>)>,
}

impl Audit {
    pub(super) fn local_edition(&self, work: &Path) -> Result<State> {
        check(
            self.window.request_overrun
                && !self.trial_required
                && self.missing.is_none()
                && !self.unsealed_response
                && self.window.pending_calls == 0,
            "本地编排要求已停机且已完整结算的检查点",
        )?;
        local::read(work, &self.state)
    }

    pub fn report(&self, work: &Path) -> Result<Value> {
        let mut report = self.state.status()?;
        let next = self.state.next().and_then(|request| {
            request
                .map(|_| {
                    wire::prepare(
                        work,
                        &self.state,
                        self.attempts.len() as u32 + 1,
                        "forecast",
                    )
                    .map(|prepared| prepared.request.reserved_tokens)
                })
                .transpose()
        });
        report["mode"] = json!("live_audit");
        report["reasoning_effort"] = json!("max");
        report["request_timeout_seconds"] = json!(REQUEST_TIMEOUT_SECONDS);
        report["budget"] = json!(self.window);
        report["attempts"] = json!(self.attempts);
        report["trial_required"] = json!(self.trial_required);
        report["unsealed_response"] = json!(self.unsealed_response);
        report["next_reservation"] = json!(next.as_ref().ok().copied().flatten());
        report["blocked"] = json!(
            self.window.request_overrun
                || next.is_err()
                || self.missing.is_some()
                || self.unsealed_response
                || next.is_ok_and(|reservation| {
                    reservation.is_some_and(|tokens| self.window.available_tokens < tokens)
                })
        );
        if self.window.request_overrun && work.join(local::FILE).try_exists()? {
            match self.local_edition(work) {
                Ok(edition) => report["local_outline"] = edition.edition_summary(),
                Err(_) => report["local_outline_invalid"] = json!(true),
            }
        }
        let control = store::pause_state(work)?;
        check(control.job == self.state.job, "暂停作业已变化")?;
        report["paused"] = json!(control.paused);
        report["pause_revision"] = json!(control.revision);
        report["resume_required"] = json!(self.retry || control.paused);
        report["recheck_required"] = json!(self.missing.is_some());
        Ok(report)
    }
}

fn directory(work: &Path, prepared: &Prepared) -> Result<PathBuf> {
    let id = &prepared.request.key.request_id;
    check(
        uuid::Uuid::parse_str(id)?.to_string() == *id,
        "请求编号不符",
    )?;
    Ok(work.join(format!("live-{id}")))
}

pub(super) fn start(work: &Path, prepared: &Prepared, credential: &str) -> Result<PathBuf> {
    check(
        !credential_echo(&prepared.body, credential),
        "请求疑似包含凭据，禁止保存和发送",
    )?;
    let root = directory(work, prepared)?;
    fs::create_dir(&root)?;
    check(files::directory(&root)? == root, "尝试目录不符")?;
    let path = root.join("request-body.json");
    files::write(&path, &prepared.body)?;
    files::pinned(&path, &prepared.request.request_sha256)?;
    Ok(root)
}

fn receipt(
    state: &State,
    prepared: &Prepared,
    transfer: &Transfer,
    bytes: Option<&[u8]>,
    decision: &Decision,
) -> Result<Vec<u8>> {
    Ok(serde_json::to_vec(&json!({
        "schema":1, "job":state.job, "head":state.head, "digest":prepared.digest,
        "stage":prepared.stage, "ticket":prepared.ticket, "request":prepared.request,
        "endpoint":wire::ENDPOINT, "network_attempts":1, "transfer":transfer,
        "response_sha256":bytes.map(hash), "response_bytes":bytes.map(<[u8]>::len),
        "usage":decision.usage, "result":decision.code, "isolated_invalid":decision.isolated,
        "apply_sha256":decision.envelope.as_deref().map(hash)
    }))?)
}

pub(super) fn finish(
    state: &State,
    budget: &mut DraftBudget,
    prepared: &Prepared,
    directory: &Path,
    response: TransportResult,
    credential: &str,
) -> Result<Decision> {
    check(response.attempts == 1, "未确认单次发送，预留保持未决")?;
    let echo = credential_echo(&response.body, credential)
        || response
            .request_id
            .as_ref()
            .is_some_and(|id| credential_echo(id.as_bytes(), credential));
    let transfer = Transfer {
        status: response.status,
        complete: response.complete,
        failure: if echo {
            Some("credential_echo".into())
        } else {
            response
                .failure
                .as_ref()
                .map(|error| error.code().to_owned())
        },
        provider_request_sha256: response
            .request_id
            .filter(|_| !echo)
            .map(|id| hash(id.as_bytes())),
    };
    let bytes = (!echo).then_some(response.body.as_slice());
    let decision = wire::decide(state, prepared, &transfer, bytes.unwrap_or_default());
    let raw = receipt(state, prepared, &transfer, bytes, &decision)?;
    check(
        !credential_echo(&raw, credential)
            && !decision
                .envelope
                .as_ref()
                .is_some_and(|body| credential_echo(body, credential)),
        "回执疑似包含凭据，预留保持未决",
    )?;
    check(files::directory(directory)? == directory, "尝试目录改变")?;
    files::pinned(
        &directory.join("request-body.json"),
        &prepared.request.request_sha256,
    )?;
    if let Some(bytes) = bytes {
        let file = directory.join("response.bin");
        files::write(&file, bytes)?;
        files::pinned(&file, &hash(bytes))?;
    }
    let file = directory.join("receipt.json");
    files::write(&file, &raw)?;
    files::pinned(&file, &hash(&raw))?;
    budget.settle(
        &prepared.request.key,
        &BudgetSettlement {
            network_attempts: 1,
            usage: decision.usage.clone(),
            receipt_sha256: hash(&raw),
        },
    )?;
    Ok(decision)
}

fn replay_one(
    work: &Path,
    state: &State,
    prepared: &Prepared,
    attempt: &BudgetAttempt,
) -> Result<(Value, Option<Vec<u8>>)> {
    check(
        attempt.request == prepared.request,
        "作业请求与权威预留不符",
    )?;
    let root = directory(work, prepared)?;
    check(
        files::directory(&root)? == root
            && files::read(&root.join("request-body.json"), 56_000)? == prepared.body,
        "请求原件与核准内容不符",
    )?;
    let mut item = json!({"stage":prepared.stage,"digest":prepared.digest,"ticket":prepared.ticket,
        "request":attempt.request,"state":attempt.state,"settlement":attempt.settlement,"result":"unsealed"});
    let Some(settlement) = &attempt.settlement else {
        return Ok((item, None));
    };
    let raw = files::read(&root.join("receipt.json"), 16 << 10)?;
    check(
        hash(&raw) == settlement.receipt_sha256 && settlement.network_attempts == 1,
        "正式回执指纹不符",
    )?;
    let saved: Value = serde_json::from_slice(&raw)?;
    let transfer: Transfer = serde_json::from_value(saved["transfer"].clone())?;
    let path = root.join("response.bin");
    let bytes = if transfer.failure.as_deref() == Some("credential_echo") {
        check(!path.try_exists()?, "回显不得保存原件")?;
        None
    } else {
        let bytes = files::read(&path, wire::RESPONSE_LIMIT)?;
        check(saved["response_sha256"] == hash(&bytes), "响应原件指纹不符")?;
        Some(bytes)
    };
    let decision = wire::decide(
        state,
        prepared,
        &transfer,
        bytes.as_deref().unwrap_or_default(),
    );
    check(
        decision.usage == settlement.usage
            && raw == receipt(state, prepared, &transfer, bytes.as_deref(), &decision)?,
        "回执重验结果或用量不符",
    )?;
    for field in [
        "result",
        "transfer",
        "isolated_invalid",
        "response_sha256",
        "apply_sha256",
    ] {
        item[field] = saved[field].clone();
    }
    Ok((item, decision.envelope))
}

pub(super) fn load(work: &Path, initial: &State, budget: &mut DraftBudget) -> Result<Audit> {
    let (window, history) = budget.inspect(&initial.job)?;
    let current = store::open(work)?;
    let mut state = initial.clone();
    let mut attempts = Vec::new();
    let mut numbered_review = false;
    let mut retry = false;
    let mut unsealed_response = false;
    let mut missing = None;
    for (index, attempt) in history.iter().enumerate() {
        // Pre-packet runs signed a chapter-wide index. Switch at a phase
        // boundary only if this receipt actually used the packet protocol.
        if state.support.complete() && state.sections.is_none() && state.plan.is_none() {
            let mut grouped = state.clone();
            if grouped.begin_sections()
                && wire::prepare(
                    work,
                    &grouped,
                    index as u32 + 1,
                    &attempt.request.key.request_id,
                )?
                .request
                .request_sha256
                    == attempt.request.request_sha256
            {
                state = grouped;
            }
        }
        let mut prepared = wire::prepare(
            work,
            &state,
            index as u32 + 1,
            &attempt.request.key.request_id,
        )?;
        if prepared.request.request_sha256 != attempt.request.request_sha256 {
            prepared = wire::prior(
                work,
                &state,
                index as u32 + 1,
                &attempt.request.key.request_id,
            )?;
        }
        if state.support.can_replay_original()
            && prepared.request.request_sha256 != attempt.request.request_sha256
        {
            // A historical support sequence is immutable, including its first
            // failed request. replay_one still requires the original exact hash.
            state.support = Default::default();
            state.build_support(false)?;
            prepared = wire::prior(
                work,
                &state,
                index as u32 + 1,
                &attempt.request.key.request_id,
            )?;
        }
        if prepared.numbered && prepared.request.request_sha256 != attempt.request.request_sha256 {
            prepared = wire::numbered_legacy(
                work,
                &state,
                index as u32 + 1,
                &attempt.request.key.request_id,
            )?;
        }
        if prepared.numbered && prepared.request.request_sha256 != attempt.request.request_sha256 {
            prepared = wire::quoted(
                work,
                &state,
                index as u32 + 1,
                &attempt.request.key.request_id,
            )?;
        }
        let legacy =
            index == 0 && prepared.request.request_sha256 != attempt.request.request_sha256;
        if legacy {
            prepared = wire::legacy_trial(work, &state, &attempt.request.key.request_id)?;
        }
        let (report, envelope) = replay_one(work, &state, &prepared, attempt)?;
        // A crash between writing a response and settling could hide an overrun.
        // Even a partial file is a stop signal, never an authority to settle.
        if attempt.state == BudgetAttemptState::Sent && attempt.settlement.is_none() {
            let root = directory(work, &prepared)?;
            for name in ["response.bin", "receipt.json"] {
                match std::fs::symlink_metadata(root.join(name)) {
                    Ok(_) => unsealed_response = true,
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => return Err(error.into()),
                }
            }
        }
        retry = envelope.is_none();
        if let Some(bytes) = envelope {
            let action = state.apply_action();
            if index + 1 == history.len() && current.head == state.head {
                missing = Some((state.head.clone(), action, bytes.clone()));
            }
            state.process(action, &bytes)?;
            if legacy {
                state.queue_revisit();
            }
            numbered_review |= prepared.numbered;
            if numbered_review && prepared.stage == "review" {
                state.queue_supplements()?;
                state.queue_support()?;
            }
        } else if prepared.thinking
            && report["transfer"]["failure"] == "EXTRACT_TIMEOUT"
            && (state.checking_support() || state.sections.is_some())
        {
            if state.checking_support() {
                state.support.narrow();
            } else {
                state.narrow_sections();
            }
        } else if state.apply_action() == review::REVISIT {
            state.batches.remove(state.reviewed);
        }
        attempts.push(report);
    }
    check(
        current.job == state.job && (current.head == state.head || missing.is_some()),
        "工作库含非正式响应、更正或回滚，禁止外发",
    )?;
    if missing.is_none() {
        state.begin_sections();
    }
    Ok(Audit {
        state,
        window,
        attempts,
        trial_required: history.iter().all(|attempt| attempt.settlement.is_none()),
        retry,
        unsealed_response,
        missing,
    })
}
