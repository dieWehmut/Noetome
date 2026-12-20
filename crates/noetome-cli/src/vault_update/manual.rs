//! 只对将被实际改写或删除的路径要求逐项决定，普通批准不能替代该决定。
use super::*;

pub(super) const REVIEW_POLICY: &str = "managed-vault-review-v1";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ManualEdit {
    pub(super) path: String,
    pub(super) generation: u64,
    pub(super) generated_sha256: Option<String>,
    pub(super) current_sha256: Option<String>,
    pub(super) candidate_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Decisions {
    policy: String,
    plan_sha256: String,
    decisions: Vec<Choice>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Choice {
    path: String,
    // 缺失文件明确写 null，不能用省略字段代替。
    #[serde(deserialize_with = "Option::deserialize")]
    current_sha256: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    candidate_sha256: Option<String>,
    decision: Decision,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Decision {
    Replace,
    Keep,
}

pub(super) type Origins = BTreeMap<String, generations::Generated>;

pub(super) fn detect(
    entries: &[Entry],
    origins: &Origins,
) -> Result<Vec<ManualEdit>, ProjectError> {
    let mut edits = Vec::new();
    for entry in entries {
        let prior = origins
            .get(&entry.path)
            .ok_or_else(|| integrity("缺少目标的生成版本。"))?;
        let current = (!entry.previous_sha256.is_empty()).then_some(entry.previous_sha256.as_str());
        if prior.sha256.as_deref() != current {
            edits.push(ManualEdit {
                path: entry.path.clone(),
                generation: prior.generation,
                generated_sha256: prior.sha256.clone(),
                current_sha256: current.map(str::to_owned),
                candidate_sha256: (entry.action == EntryAction::Write)
                    .then(|| entry.sha256.clone()),
            });
        }
    }
    edits.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(edits)
}

/// 恢复时必须使用计划的 previous_sha256，已落盘的候选不能当作计划前原件。
pub(super) fn verify_history(
    store: &VaultStore,
    payload: &PlanPayload,
) -> Result<Origins, ProjectError> {
    let origins = generations::latest(store, &payload.entries)?;
    let edits = detect(&payload.entries, &origins)?;
    if payload.kind == KIND_ROLLBACK && !edits.is_empty() {
        return Err(error(
            ROLLBACK_CONFLICT,
            "反向计划涉及后续人工改动，已保留原件。",
        ));
    }
    if edits != payload.manual_edits {
        return Err(stale(
            "计划中对人工改动的记录与上次发布不符。若发布尚未开始，请重新生成计划并逐项对照。若已中断，请保留原件与待恢复记录。",
        ));
    }
    if prior_keeps(store, &edits)? != payload.prior_keeps_sha256 {
        return Err(held());
    }
    // 逐项决定需要可复查的上版原文。批准和恢复不能依赖已经损坏或被移走的历史副本。
    for edit in &edits {
        let origin = origins
            .get(&edit.path)
            .ok_or_else(|| integrity("缺少人工改动对应的生成版本。"))?;
        generations::read(store, &edit.path, origin)?;
    }
    Ok(origins)
}

fn invalid() -> ProjectError {
    error(
        "manual-review-invalid",
        "逐项意见不完整或与计划不符，请核对原计划、文件名、两份指纹及每一项的决定。",
    )
}

pub(super) fn load(path: &Path) -> Result<Decisions, ProjectError> {
    let path = resolve_caller_path(path)?;
    project::check_components(&path)?;
    project::checked_file(&path)?;
    let bytes = read_bounded(&path, MAX_PLAN_BYTES)?;
    serde_json::from_slice(&bytes).map_err(|_| invalid())
}

const HOLD_POLICY: &str = "managed-vault-hold-v1";
const KEPT_CHOICES: &str = "managed-vault-kept-choices-v1";

#[derive(Serialize)]
struct Hold<'a> {
    policy: &'static str,
    plan_sha256: &'a str,
}

fn hold_key(plan_id: &str) -> Result<String, ProjectError> {
    canonical(&Hold {
        policy: HOLD_POLICY,
        plan_sha256: plan_id,
    })
}

fn held() -> ProjectError {
    error(
        "manual-review-kept",
        "已保留这份计划中涉及的人工改动，相关旧计划与批准不再适用。请另行规划独立变更，或合并批注后重新生成计划。",
    )
}

/// 拒绝绑定整个计划的摘要。不会删除原批准或以新的同意文件覆盖保留记录。
pub(super) fn require_open(store: &VaultStore, plan_id: &str) -> Result<(), ProjectError> {
    if has_hold(store, plan_id)? {
        return Err(held());
    }
    Ok(())
}

fn has_hold(store: &VaultStore, plan_id: &str) -> Result<bool, ProjectError> {
    let marker = hold_key(plan_id)?;
    let key = sha256(marker.as_bytes());
    if let Some(row) = store.plan_record(&key)? {
        if row.kind != HOLD_POLICY || row.plan_id != key || row.payload_json != marker {
            return Err(integrity("计划的保留记录异常，未继续处理。"));
        }
        return Ok(true);
    }
    Ok(false)
}

/// 相同现场可能同时有不止一份计划。只绑定实际被选择保留的路径和现场指纹，
/// 不依赖可回拨的时钟、SQLite 行号或候选位置。无匹配时保留旧计划的字节格式。
pub(super) fn prior_keeps(
    store: &VaultStore,
    edits: &[ManualEdit],
) -> Result<Option<String>, ProjectError> {
    use sha2::{Digest, Sha256};

    if edits.is_empty() {
        return Ok(None);
    }
    let subjects: BTreeSet<_> = edits
        .iter()
        .map(|edit| (edit.path.as_str(), edit.current_sha256.as_deref()))
        .collect();
    let mut snapshot = None;
    let mut seen = BTreeSet::new();
    let count = store.visit_records(KEPT_CHOICES, |row| {
        let input: Decisions = strict(row.payload_json.as_bytes())?;
        if input.policy != REVIEW_POLICY
            || !input
                .decisions
                .iter()
                .any(|choice| choice.decision == Decision::Keep)
            || !has_hold(store, &input.plan_sha256)?
            || !seen.insert(input.plan_sha256)
        {
            return Err(integrity("保留意见与计划的停用记录不一致。"));
        }
        if input.decisions.iter().any(|choice| {
            choice.decision == Decision::Keep
                && subjects.contains(&(choice.path.as_str(), choice.current_sha256.as_deref()))
        }) {
            // visit_records 按固定长度的正文摘要排序，不保留笔记或意见原文。
            snapshot
                .get_or_insert_with(Sha256::new)
                .update(row.plan_id.as_bytes());
        }
        Ok(())
    })?;
    if store.visit_records(HOLD_POLICY, |_| Ok(()))? != count {
        return Err(integrity("保留意见缺失，无法核实是否允许覆盖批注。"));
    }
    Ok(snapshot.map(|hasher| format!("{:x}", hasher.finalize())))
}

/// 仅当全部路径和指纹均合法，才接受意见。保留决定与其逐项原文在同一事务中落账。
pub(super) fn submit(
    store: &VaultStore,
    payload: &PlanPayload,
    plan_id: &str,
    decisions: Option<&Decisions>,
) -> Result<(), ProjectError> {
    let count = validate(payload, plan_id, decisions)?;
    if count == 0 {
        return Ok(());
    }
    let marker = hold_key(plan_id)?;
    let details = bounded_json(decisions.ok_or_else(invalid)?)?;
    store.insert_plan_records(&[(HOLD_POLICY, &marker), (KEPT_CHOICES, &details)], &now()?)?;
    Err(held())
}

pub(super) fn confirm(
    payload: &PlanPayload,
    plan_id: &str,
    decisions: Option<&Decisions>,
) -> Result<(), ProjectError> {
    if validate(payload, plan_id, decisions)? != 0 {
        return Err(invalid());
    }
    Ok(())
}

fn validate(
    payload: &PlanPayload,
    plan_id: &str,
    decisions: Option<&Decisions>,
) -> Result<usize, ProjectError> {
    if payload.manual_edits.is_empty() {
        return if decisions.is_none() {
            Ok(0)
        } else {
            Err(invalid())
        };
    }
    let Some(input) = decisions else {
        return Err(error(
            "manual-review-required",
            format!(
                "{} 个文件与上次生成内容不同。请先用 vault review 逐项对照并保存意见，再用 vault approve-reviewed 确认。",
                payload.manual_edits.len()
            ),
        ));
    };
    if input.plan_sha256 != plan_id
        || input.policy != REVIEW_POLICY
        || input.decisions.len() != payload.manual_edits.len()
    {
        return Err(invalid());
    }
    let mut pending: BTreeMap<_, _> = payload
        .manual_edits
        .iter()
        .map(|edit| (&edit.path, edit))
        .collect();
    let mut keep = 0;
    for choice in &input.decisions {
        let edit = pending.remove(&choice.path).ok_or_else(invalid)?;
        if choice.current_sha256 != edit.current_sha256
            || choice.candidate_sha256 != edit.candidate_sha256
        {
            return Err(invalid());
        }
        if choice.decision == Decision::Keep {
            keep += 1;
        }
    }
    if !pending.is_empty() {
        return Err(invalid());
    }
    Ok(keep)
}

/// 只有 approve-reviewed 成功时才在已有计划表登记逐项批准的确切字节。
/// 发布和重试都要核对，不接受在外部批准文件里自行拼接的 reviewed 字段。
pub(super) fn check_receipt(
    store: &VaultStore,
    approval_id: &str,
    plan_id: &str,
    payload: &PlanPayload,
) -> Result<(), ProjectError> {
    let row = store.plan_record(approval_id)?.ok_or_else(invalid)?;
    if row.kind != REVIEW_POLICY || row.plan_id != approval_id {
        return Err(invalid());
    }
    let approved: ApprovalRecord = strict(row.payload_json.as_bytes())?;
    if approved.plan_id != plan_id
        || approved.plan_sha256 != plan_id
        || approved.kind != payload.kind
        || approved.entries != payload.entries
        || approved.stamps != payload.stamps
        || approved.owner_sha256 != payload.owner_sha256
        || approved.metadata_sha256 != payload.metadata_sha256
        || approved.source != payload.source
        || approved.impacts != payload.impacts
    {
        return Err(invalid());
    }
    confirm(payload, plan_id, approved.reviewed.as_ref())
}
