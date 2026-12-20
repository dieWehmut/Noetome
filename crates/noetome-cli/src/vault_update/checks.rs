//! 计划、批准、待写与终局共用的现场核验。只把批准过的托管路径当作文件读取。
use super::*;
use crate::vault_model::{CANDIDATE_INVALID, LINK_WOULD_BREAK, MANAGED_CONFLICT};

/// 独立审阅文件不属于托管根，也不能混进之后还要核验的候选目录。
pub(super) fn check_external_file(
    store: &VaultStore,
    out: &Path,
    candidate: Option<&Path>,
) -> Result<(), ProjectError> {
    let folder = |path: &Path| {
        project::check_components(path)?;
        fs::canonicalize(path).map_err(|e| ProjectError::io(path, e))
    };
    let root = folder(store.root())?;
    let parent = folder(
        out.parent()
            .ok_or_else(|| argument("独立审阅文件没有父目录。"))?,
    )?;
    if parent.starts_with(&root) {
        return Err(argument(
            "请将计划、预览、逐项意见和批准文件放在托管根之外。",
        ));
    }
    if let Some(path) = candidate {
        let source = folder(path)?;
        if source.starts_with(&root) || root.starts_with(&source) || parent.starts_with(&source) {
            return Err(argument(
                "候选目录须与托管根分离。请将计划、预览、逐项意见和批准文件放在两者之外。",
            ));
        }
    }
    Ok(())
}

/// 全量指纹只能证明旧计划绑定了哪些文件，不能证明其中的操作在当前版本仍然允许。
/// 在访问候选、核对现场或暂存任何字节前，批准、发布和恢复执行同一份检查。
pub(super) fn check_plan_scope(
    store: &VaultStore,
    plan: &PlanPayload,
    external: &[&Path],
) -> Result<(), ProjectError> {
    legacy::require_link_scope(store, plan)?;
    let candidate = match plan.kind.as_str() {
        KIND_UPDATE => {
            crate::vault_model::validate_operations(&store.author, &plan.operations)
                .map_err(refuse)?;
            Some(Path::new(&plan.source.root))
        }
        KIND_ROLLBACK if plan.operations.is_empty() => None,
        _ => return Err(integrity("计划类型与操作清单不符。")),
    };
    for file in external {
        check_external_file(store, file, candidate)?;
    }

    let managed = store.author.managed();
    let destinations: BTreeSet<_> = plan
        .operations
        .iter()
        .filter_map(Operation::candidate_path)
        .collect();
    let sources: BTreeSet<_> = plan
        .operations
        .iter()
        .filter_map(|op| match op {
            Operation::Rename { from, .. } => Some(from.as_str()),
            _ => None,
        })
        .collect();
    for entry in &plan.entries {
        let path = entry.path.as_str();
        crate::vault_model::check_relative(path).map_err(refuse)?;
        let allowed = match entry.action {
            EntryAction::Delete => sources.contains(path),
            EntryAction::Write if candidate.is_some() => destinations.contains(path),
            EntryAction::Write => managed.contains(path),
        };
        if !allowed {
            return Err(error(
                PATH_OUTSIDE,
                format!("路径 {path} 不属于此计划许可的操作。"),
            ));
        }
    }
    for slot in &plan.stamps {
        crate::vault_model::check_relative(&slot.path).map_err(refuse)?;
        if !managed.contains(&slot.path)
            && (slot.stamp.is_some() || !destinations.contains(slot.path.as_str()))
        {
            return Err(error(PATH_OUTSIDE, "现场指纹包含未授权的路径。"));
        }
    }
    Ok(())
}

pub(super) fn ensure_available(
    store: &VaultStore,
    resume: Option<&str>,
) -> Result<(), ProjectError> {
    if store
        .releases()?
        .iter()
        .any(|row| row.status == STATUS_PENDING && Some(row.release_id.as_str()) != resume)
    {
        return Err(error(
            "VAULT_PENDING",
            "另有待恢复的发布。请先用其原批准文件恢复，未执行本次操作。",
        ));
    }
    Ok(())
}

pub(super) fn bounded_json(value: &impl Serialize) -> Result<String, ProjectError> {
    let text = canonical(value)?;
    if text.len() as u64 > MAX_PLAN_BYTES {
        return Err(error(CANDIDATE_INVALID, "计划或批准超过 8 MiB，未写入。"));
    }
    Ok(text)
}

/// 不能将分析得到的旧字节与稍后读到的新指纹混用。尚未托管的目标必须不存在。
pub(super) fn snapshot_stamps(
    store: &VaultStore,
    affected: &BTreeSet<String>,
    current: &BTreeMap<String, Vec<u8>>,
) -> Result<Vec<StampSlot>, ProjectError> {
    let managed = store.author.managed();
    for path in affected.difference(&managed) {
        // 同名非托管文件只查存在性，不能因为一次重命名就打开其内容。
        if project::exists(&store.vault_path(path))? {
            return Err(error(
                MANAGED_CONFLICT,
                format!("重命名目标已有非托管文件：{path}。"),
            ));
        }
    }
    let stamps = store.stamps(affected)?;
    for slot in &stamps {
        if slot.stamp.is_some() && !managed.contains(&slot.path) {
            return Err(error(
                MANAGED_CONFLICT,
                format!("重命名目标已有非托管文件：{}。", slot.path),
            ));
        }
        let observed = slot.stamp.as_ref().map(|v| v.sha256.as_str());
        if current.get(&slot.path).map(|b| sha256(b)).as_deref() != observed {
            return Err(stale(format!(
                "分析时 {} 已被编辑，请重新生成计划。",
                slot.path
            )));
        }
    }
    Ok(stamps)
}

/// 仅用目录已有的文件名判断歧义。绝不读取私有文件的正文或遍历库外目录。
pub(super) fn check_names(
    store: &VaultStore,
    paths: &BTreeSet<String>,
    links: &[ResolvedLink],
) -> Result<(), ProjectError> {
    if !links.iter().any(|l| l.present && l.raw.starts_with("[[")) {
        return Ok(());
    }
    let mut other = BTreeSet::new();
    let mut other_full = BTreeSet::new();
    let managed = store.author.managed();
    let inventory = tree(&store.root().join(VAULT))?;
    for path in inventory.files.keys() {
        if paths.contains(path)
            || managed.contains(path)
            || path.split('/').any(|s| s.starts_with('.'))
        {
            continue;
        }
        let name = path.rsplit('/').next().unwrap_or(path);
        other.insert(name.to_lowercase());
        other_full.insert(path.to_lowercase());
    }
    for link in links.iter().filter(|l| l.present) {
        let Some(raw) = link
            .raw
            .strip_prefix("[[")
            .and_then(|s| s.strip_suffix("]]"))
        else {
            continue;
        };
        let name = raw.split('#').next().unwrap_or("");
        let file = link.resolves_to.rsplit('/').next().unwrap_or("");
        if !name.is_empty()
            && (other_full.contains(&link.resolves_to.to_lowercase())
                || (!name.contains('/') && other.contains(&file.to_lowercase())))
        {
            return Err(error(
                LINK_WOULD_BREAK,
                format!(
                    "{} 的双链 {} 与非托管文件重名，请用明确路径。",
                    link.from, link.raw
                ),
            ));
        }
    }
    Ok(())
}

/// 数据源与计划必须仍然一致。连同操作清单和无须再次写入的候选一起核对。
pub(super) fn source_bytes(
    store: &VaultStore,
    plan: &PlanPayload,
) -> Result<BTreeMap<String, Vec<u8>>, ProjectError> {
    let mut supplied = match (plan.kind.as_str(), plan.source.kind.as_str()) {
        (KIND_ROLLBACK, SOURCE_BASELINE) => store.baseline_bytes()?,
        (KIND_UPDATE, SOURCE_CANDIDATE) => {
            let root = Path::new(&plan.source.root);
            if !root.is_absolute() {
                return Err(argument("批准的候选来源不是绝对路径。"));
            }
            require_dir(root)?;
            let ops = read_bounded(&root.join(OPERATIONS_FILE), MAX_PLAN_BYTES)?;
            let record = Candidate::parse(&ops, candidate_files(root)?).map_err(refuse)?;
            let expected: BTreeSet<_> = plan
                .operations
                .iter()
                .filter_map(Operation::candidate_path)
                .collect();
            if record.case_id != plan.case_id
                || record.summary != plan.summary
                || record.operations != plan.operations
                || record.files.keys().any(|p| !expected.contains(p.as_str()))
            {
                return Err(error(
                    "VAULT_SOURCE_CHANGED",
                    "候选的操作、说明或文件集合已变化，请重新生成计划。",
                ));
            }
            if expected.len() != record.files.len() {
                return Err(error(CANDIDATE_MISSING, "候选缺少操作清单中的文件。"));
            }
            check_images(
                &store.author,
                &plan.operations,
                &record.files,
                CANDIDATE_INVALID,
            )?;
            record.files
        }
        _ => return Err(integrity("计划与来源类型不匹配。")),
    };
    let mut result = BTreeMap::new();
    for entry in plan
        .entries
        .iter()
        .filter(|e| e.action == EntryAction::Write)
    {
        let body = supplied.remove(&entry.path).ok_or_else(|| {
            error(
                CANDIDATE_MISSING,
                format!("没有找到 {} 的候选字节。", entry.path),
            )
        })?;
        if body.len() as u64 != entry.byte_length || sha256(&body) != entry.sha256 {
            return Err(error(
                "VAULT_SOURCE_CHANGED",
                format!("{} 的候选内容已变，请重新生成计划。", entry.path),
            ));
        }
        result.insert(entry.path.clone(), body);
    }
    if plan.kind == KIND_UPDATE {
        for (path, body) in supplied {
            let expected = plan
                .stamps
                .iter()
                .find(|s| s.path == path)
                .and_then(|s| s.stamp.as_ref());
            if !expected.is_some_and(|stamp| stamp.sha256 == sha256(&body)) {
                return Err(error(
                    "VAULT_SOURCE_CHANGED",
                    format!("{} 的候选内容已变。", path),
                ));
            }
        }
    }
    Ok(result)
}

/// 按批准逐项检查现场。落盘的条目验证新摘要，其余写入目标与只读依赖仍须符合原指纹。
pub(super) fn verify_scene(
    store: &VaultStore,
    payload: &PlanPayload,
    states: &[ReleaseEntryState],
) -> Result<(), ProjectError> {
    if !same_states(states, &payload.entries) {
        return Err(integrity("逐项记录与计划条目不一致。"));
    }
    let managed = store.author.managed();
    let bound: BTreeSet<_> = payload.stamps.iter().map(|s| s.path.clone()).collect();
    let previous: BTreeMap<_, _> = payload
        .entries
        .iter()
        .map(|e| (&e.path, e.previous_sha256.as_str()))
        .collect();
    for slot in &payload.stamps {
        if slot.stamp.is_some() && !managed.contains(&slot.path) {
            return Err(error(
                MANAGED_CONFLICT,
                "批准绑定了已经存在的非托管目标，请重新规划。",
            ));
        }
        if let Some(hash) = previous.get(&slot.path)
            && slot.stamp.as_ref().map_or("", |s| s.sha256.as_str()) != *hash
        {
            return Err(integrity("计划的原始内容摘要与现场绑定不一致。"));
        }
    }
    for slot in payload.stamps.iter().filter(|s| s.stamp.is_none()) {
        if states
            .iter()
            .any(|s| s.path == slot.path && s.state == STATE_WRITTEN)
        {
            continue;
        }
        if project::exists(&store.vault_path(&slot.path))? {
            return Err(stale(format!(
                "{} 在审批期间出现新文件，保留现场。",
                slot.path
            )));
        }
    }
    let actual = store.stamps(&bound)?;
    let by_path: BTreeMap<_, _> = states.iter().map(|entry| (&entry.path, entry)).collect();
    if by_path.len() != states.len()
        || by_path.keys().any(|p| !bound.contains(*p))
        || actual.len() != payload.stamps.len()
    {
        return Err(integrity("逐项记录缺少现场绑定或包含重复路径。"));
    }
    for (old, live) in payload.stamps.iter().zip(actual) {
        if old.path != live.path {
            return Err(integrity("现场绑定次序不一致。"));
        }
        let Some(state) = by_path.get(&old.path).filter(|s| s.state != STATE_PENDING) else {
            if live != *old {
                return Err(stale(format!(
                    "{} 已被编辑、替换或删除。保留现场，请重新核对批准。",
                    old.path
                )));
            }
            continue;
        };
        let agrees = match (state.action, state.state.as_str(), &live.stamp) {
            (EntryAction::Write, STATE_WRITTEN, Some(stamp)) => {
                stamp.sha256 == state.sha256 && stamp.byte_length == state.byte_length
            }
            (EntryAction::Delete, STATE_DELETED, None) => true,
            _ => false,
        };
        if !agrees {
            return Err(error(
                "VAULT_COMMIT_MISMATCH",
                format!("已确认条目 {} 与计划不一致，保留待恢复现场。", old.path),
            ));
        }
    }
    Ok(())
}

/// 从当下真实的未改文件、已核准的候选或已落盘的结果重建图。保留整个托管范围内的入链。
pub(super) fn verify_graph(
    store: &VaultStore,
    payload: &PlanPayload,
    staged: Option<&BTreeMap<String, Vec<u8>>>,
) -> Result<(), ProjectError> {
    let current = store.current_bytes()?;
    let landing = if let Some(staged) = staged {
        compute_final_state(&store.author, &current, &payload.entries, staged)?
    } else {
        let mut files: BTreeMap<_, _> = current.into_iter().map(|(p, b)| (p, Some(b))).collect();
        // 重命名引入的新路径不在初始清单中。所有条目均已核对，仍从实际路径读回。
        for entry in &payload.entries {
            if entry.action == EntryAction::Write && !files.contains_key(&entry.path) {
                let body = read_bounded(&store.vault_path(&entry.path), MAX_FILE_BYTES)?;
                files.insert(entry.path.clone(), Some(body));
            }
        }
        files
    };
    let final_paths: BTreeSet<_> = landing
        .iter()
        .filter(|(_, bytes)| bytes.is_some())
        .map(|(path, _)| path.clone())
        .collect();
    if final_paths.iter().ne(&payload.final_paths) {
        return Err(error(
            "VAULT_STAGE_MISMATCH",
            "现场重建的托管路径集合与计划不一致。",
        ));
    }
    let links = projected_links(&store.author, &landing, &payload.operations).map_err(refuse)?;
    if links != payload.final_links {
        return Err(error(
            "VAULT_STAGE_MISMATCH",
            "重建的链接或块解析与计划不一致，请重新核对。",
        ));
    }
    check_names(store, &final_paths, &links)?;
    for impact in &payload.impacts {
        if !landing.contains_key(&impact.path)
            && !payload
                .entries
                .iter()
                .any(|entry| entry.path == impact.path)
        {
            return Err(error(
                "VAULT_STAGE_MISMATCH",
                format!("影响路径 {} 不在计划范围。", impact.path),
            ));
        }
    }
    Ok(())
}
