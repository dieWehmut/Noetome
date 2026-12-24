//! Exactly one physical send per content-derived key. The ledger, not the
//! presence of a working directory, determines whether a send is still possible.
use super::*;
use crate::production_compile::{check_transfer, provider, validate_credential};

pub(super) struct Answer {
    pub value: Value,
    pub receipt: String,
    pub tokens: u64,
    bytes: u64,
}
const RESPONSE_LIMIT: usize = 2 * 1024 * 1024;
fn request(run: &str, g: &Group) -> BudgetRequest {
    BudgetRequest {
        key: BudgetAttemptKey {
            run_id: format!("chapter-{run}"),
            unit_id: g.key.clone(),
            attempt_no: 1,
            request_id: g.key.clone(),
        },
        request_sha256: sha256(&g.payload),
        reserved_tokens: g.payload.len() as u64 + 1024 + 32768,
    }
}

fn resume(
    budget: &mut BudgetAuthority,
    req: &BudgetRequest,
    dir: &Path,
    write: bool,
) -> ResultOf<Answer> {
    let entry = budget
        .attempt(&req.key)?
        .ok_or_else(|| integrity("批次缺少原计量记录。"))?;
    if entry.request != *req
        || !matches!(
            entry.state,
            BudgetAttemptState::Sent | BudgetAttemptState::Known
        )
    {
        return Err(integrity("批次未知或计量身份不匹配，已停止。"));
    }
    let bytes = read_artifact(&dir.join("receipt.json"), 65536)?;
    let receipt: provider::Receipt =
        serde_json::from_slice(&bytes).map_err(|_| integrity("编排回执损坏。"))?;
    let raw = read_artifact(&dir.join("response.bin"), RESPONSE_LIMIT as u64)?;
    if receipt.request_id != req.key.request_id
        || receipt.schema_version != 1
        || receipt.network_attempts != 1
        || receipt.request_sha256 != req.request_sha256
        || receipt.response_bytes != raw.len() as u64
        || receipt.response_sha256 != sha256(&raw)
    {
        return Err(integrity("编排回执与原始响应不符。"));
    }
    let settlement = BudgetSettlement {
        network_attempts: 1,
        usage: provider::usage(&raw),
        receipt_sha256: sha256(&bytes),
    };
    if entry.state == BudgetAttemptState::Sent && write {
        budget.settle(&req.key, &settlement)?;
    } else if entry.settlement.as_ref() != Some(&settlement) {
        return Err(integrity("编排回执未结算或被改动，请先恢复核对。"));
    }
    if receipt.status != Some(200)
        || receipt.failure_code.is_some()
        || !receipt.complete
        || provider::service_error(&raw)
    {
        return Err(integrity("服务未完成编排，保留原响应并停止。"));
    }
    let usage = settlement
        .usage
        .ok_or_else(|| integrity("用量未知，停止新请求。"))?;
    let value = crate::extraction_api_wire::chat_candidate_value(&raw)?;
    Ok(Answer {
        value,
        receipt: settlement.receipt_sha256,
        tokens: usage.total_tokens,
        bytes: receipt.response_bytes,
    })
}

pub(super) fn run(
    project: &Path,
    store: &Store,
    config: &CompileConfig,
    summary: &RunSummary,
    chapter: &Chapter,
    work: &Path,
    mut limit: u32,
) -> ResultOf<Vec<Answer>> {
    let write = limit != 0;
    let run = &summary.run_id;
    provider::validate_config(config)?;
    if !config.usage_ledger.is_absolute()
        || !config.metered()
        || !(config.transport_mode == "live" && config.reasoning_effort.as_deref() == Some("max")
            || config.transport_mode == "local_http_test")
    {
        return Err(integrity(
            "编排要求使用本任务已绑定的最高思考计量服务或显式本地测试服务。",
        ));
    }
    if write
        && (!matches!(summary.status.as_str(), "needs_review" | "completed")
            || summary.stage != "finished"
            || summary.error.is_some()
            || store.should_stop(run)?)
    {
        return Err(integrity("仅允许为已正常结束且未停止的运行撰写主题。"));
    }
    let work = project::check_components(work)?;
    crate::extraction_preview::ensure_outside_vault(&work)?;
    if within(&work, project)? || within(project, &work)? {
        return Err(integrity("请使用项目外独立的编排工作目录。"));
    }
    let root = directory_identity(&work)?;
    let mut budget = BudgetAuthority::open(&config.usage_ledger)?;
    // Verify or finish settling all previously sent requests before
    // reserving even the first new one in a changed plan.
    let mut saved = BTreeMap::new();
    let mut response_bytes = 0u64;
    for group in &chapter.groups {
        let req = request(run, group);
        if let Some(entry) = budget.attempt(&req.key)? {
            if entry.request != req {
                return Err(integrity("批次请求与计量记录不一致。"));
            }
            if entry.state == BudgetAttemptState::Reserved {
                continue;
            }
            let dir = work.join(&group.key);
            if read_artifact(&dir.join("request.json"), 256 * 1024)? != group.payload {
                return Err(integrity("既有编排请求发生变化。"));
            }
            let answer = resume(&mut budget, &req, &dir, write)?;
            response_bytes += answer.bytes;
            if response_bytes > 32 * 1024 * 1024 {
                return Err(integrity("编排回执累计超过本地重放上限。"));
            }
            saved.insert(group.key.as_str(), answer);
        }
    }
    let mut answers = Vec::new();
    for group in &chapter.groups {
        let req = request(run, group);
        let dir = work.join(&group.key);
        verify_directory_identity_data(&work, root)?;
        if let Some(answer) = saved.remove(group.key.as_str()) {
            answers.push(answer);
            continue;
        }
        if limit == 0 {
            if write {
                break;
            }
            return Err(integrity("尚有未完成的编排批次，导出不会触发发送。"));
        }
        let credential = std::env::var(&config.credential_env)
            .map_err(|_| integrity("本轮没有注入已绑定的服务凭据。"))?;
        validate_credential(config, &credential)?;
        if crate::extraction_api::credential_echo(&group.payload, &credential) {
            return Err(integrity("编排输入含凭据，未发送。"));
        }
        let check = || -> ResultOf<()> {
            verify_directory_identity_data(&work, root)?;
            if path_exists(&work.join("PAUSE"))?
                || store.current_pause_revision(run)? != summary.pause_revision
                || store.should_stop(run)?
            {
                return Err(error("COMPILE_PAUSED", "编排已暂停，未发送下一批。"));
            }
            Ok(())
        };
        check()?;
        if path_exists(&dir)? && !path_exists(&dir.join("request.json"))? {
            return Err(integrity("已有同名目录不含本次检查点，不予接管。"));
        }
        if !path_exists(&dir)? {
            fs::create_dir(&dir).map_err(|e| ProjectError::io(&dir, e))?;
        }
        let identity = directory_identity(&dir)?;
        if path_exists(&dir.join("response.bin"))? || path_exists(&dir.join("receipt.json"))? {
            return Err(integrity("未发送批次已存在响应，拒绝覆盖。"));
        }
        save_artifact(&dir.join("request.json"), &group.payload)?;
        if budget.reserve_metered(&req)?.state != BudgetAttemptState::Reserved {
            return Err(integrity("发送许可已被占用。"));
        }
        let paused = Cell::new(None);
        let cancel = AtomicBool::new(false);
        let transport = crate::extraction_api_transport::send_with_start(
            &config.endpoint,
            &credential,
            &group.payload,
            None,
            RESPONSE_LIMIT,
            &|started| {
                if !started {
                    check()?;
                }
                check_transfer(store, run, &cancel, started, &paused)
            },
            |before| {
                budget.mark_metered_sent_if(&req.key, || {
                    check()?;
                    verify_directory_identity_data(&dir, identity)?;
                    if read_artifact(&dir.join("request.json"), 256 * 1024)? != group.payload {
                        return Err(integrity("封存请求已变化。"));
                    }
                    before()
                })
            },
        )?;
        if transport.attempts != 1
            || crate::extraction_api::credential_echo(&transport.body, &credential)
        {
            return Err(integrity("传输未确认或回显凭据，保留原许可，停止新发送。"));
        }
        verify_directory_identity_data(&work, root)?;
        verify_directory_identity_data(&dir, identity)?;
        let receipt = provider::Receipt {
            schema_version: 1,
            request_id: req.key.request_id.clone(),
            request_sha256: req.request_sha256.clone(),
            status: transport.status,
            network_attempts: transport.attempts,
            complete: transport.complete,
            response_sha256: sha256(&transport.body),
            response_bytes: transport.body.len() as u64,
            failure_code: transport.failure.map(|e| e.code().to_owned()),
        };
        save_artifact(&dir.join("response.bin"), &transport.body)?;
        save_artifact(&dir.join("receipt.json"), &encode(&receipt)?)?;
        let answer = resume(&mut budget, &req, &dir, true)?;
        response_bytes += answer.bytes;
        if response_bytes > 32 * 1024 * 1024 {
            return Err(integrity("编排回执累计超过本地重放上限。"));
        }
        answers.push(answer);
        limit -= 1;
    }
    verify_directory_identity_data(&work, root)?;
    Ok(answers)
}
