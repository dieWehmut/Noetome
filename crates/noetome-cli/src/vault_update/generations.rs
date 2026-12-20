//! 按路径查上一次成功落盘的生成稿。待恢复发布中的文件已可能部分写入，不能反推原稿。
use super::*;
use crate::vault_store::{MAX_BYTES, ReleaseRow};

pub(super) struct Generated {
    pub(super) generation: u64,
    pub(super) sha256: Option<String>,
    length: u64,
    release: Option<String>,
}

/// 条目和来源必须由同一发布、计划原文、托管根及落盘状态四方确认。
pub(super) fn published(
    store: &VaultStore,
    row: &ReleaseRow,
) -> Result<(ReleaseRecord, Vec<Operation>), ProjectError> {
    if row.status != STATUS_PUBLISHED
        || row.release_id != row.approval_sha256
        || !crate::vault_store::is_release_id(&row.release_id)
    {
        return Err(integrity("无法核实已发布版本的身份，保留现场。"));
    }
    let file = store.release_dir(&row.release_id).join(RELEASE_RECORD);
    project::check_components(&file)?;
    project::checked_file(&file)?;
    let release: ReleaseRecord = strict(&read_bounded(&file, MAX_PLAN_BYTES)?)?;
    let plan = store
        .plan_record(&release.plan_sha256)?
        .ok_or_else(|| integrity("已发布的版本缺少对应的原计划，无法确认上次生成内容。"))?;
    let payload: PlanPayload = strict(plan.payload_json.as_bytes())?;
    let states: Vec<ReleaseEntryState> = strict(row.entries_json.as_bytes())?;
    let mut seen = BTreeSet::new();
    if release.policy != POLICY
        || release.schema_version != SCHEMA_VERSION
        || release.release_id != row.release_id
        || release.approval_sha256 != row.release_id
        || release.created_at != row.at
        || release.plan_id != release.plan_sha256
        || release.plan_id != plan.plan_id
        || release.kind != plan.kind
        || !matches!(plan.kind.as_str(), KIND_UPDATE | KIND_ROLLBACK)
        || payload.policy != POLICY
        || payload.schema_version != SCHEMA_VERSION
        || payload.owner_sha256 != store.owner_sha256()
        || payload.metadata_sha256 != store.metadata_sha256()
        || payload.author_manifest_sha256 != store.owner_file().author_manifest_sha256
        || payload.baseline_manifest_sha256 != store.owner_file().baseline_manifest_sha256
        || payload.kind != release.kind
        || payload.case_id != release.case_id
        || payload.impacts != release.impacts
        || payload.source != release.source
        || payload.entries != release.entries
        || states.is_empty()
        || !same_states(&states, &release.entries)
        || states.iter().any(|state| {
            !seen.insert(&state.path)
                || !matches!(
                    (state.action, state.state.as_str()),
                    (EntryAction::Write, STATE_WRITTEN) | (EntryAction::Delete, STATE_DELETED)
                )
        })
    {
        return Err(integrity(format!(
            "第 {} 次发布的历史记录与计划或逐项落盘结果不符。",
            row.sequence
        )));
    }
    journal::require_complete(&store.release_dir(&row.release_id), row.sequence, &states)?;
    if !payload.manual_edits.is_empty() {
        manual::check_receipt(store, &row.approval_sha256, &release.plan_sha256, &payload)?;
    }
    Ok((release, payload.operations))
}

pub(super) fn latest(
    store: &VaultStore,
    entries: &[Entry],
) -> Result<BTreeMap<String, Generated>, ProjectError> {
    for entry in entries {
        // 路径稍后还将用于读取历史副本，绝不允许替换根或退到父目录。
        if entry.path.contains(':') {
            return Err(integrity("生成版本查询有不合法的路径。"));
        }
        crate::vault_model::check_relative(&entry.path).map_err(refuse)?;
    }
    let paths: BTreeSet<_> = entries.iter().map(|item| item.path.as_str()).collect();
    if paths.len() != entries.len() {
        return Err(integrity("生成版本查询有重复路径。"));
    }
    for_paths(store, paths, &store.releases()?, false)
}

/// 计划只需要查询要写入的路径。只读状态还应包含经发布记录和原计划共同确认的新位置。
fn for_paths(
    store: &VaultStore,
    mut requested: BTreeSet<&str>,
    rows: &[ReleaseRow],
    include_moves: bool,
) -> Result<BTreeMap<String, Generated>, ProjectError> {
    let mut found = BTreeMap::new();
    store.check_release_index(rows)?;
    for row in rows.iter().rev() {
        if row.status == STATUS_PENDING {
            continue;
        }
        let (release, operations) = published(store, row)?;
        let mut moved = BTreeSet::new();
        if include_moves {
            for op in &operations {
                if let Operation::Rename { from, to } = op {
                    crate::vault_model::check_relative(to).map_err(refuse)?;
                    if to.contains(':') || !store.author.contains(from) || store.author.contains(to)
                    {
                        return Err(integrity("重命名记录的来源或目标不合法。"));
                    }
                    moved.insert(to.as_str());
                }
            }
        }
        for item in release.entries {
            let target = moved.remove(item.path.as_str());
            if target && (item.action != EntryAction::Write || !item.previous_sha256.is_empty()) {
                return Err(integrity("重命名目标没有对应的新建记录。"));
            }
            if requested.remove(item.path.as_str()) || (target && !found.contains_key(&item.path)) {
                let sha256 = (item.action == EntryAction::Write).then_some(item.sha256);
                found.insert(
                    item.path,
                    Generated {
                        generation: row.sequence,
                        sha256,
                        length: item.byte_length,
                        release: Some(row.release_id.clone()),
                    },
                );
                if found.len() > crate::vault_store::MAX_ENTRIES {
                    return Err(integrity("历史路径过多，无法完整核实。"));
                }
            }
        }
        if !moved.is_empty() {
            return Err(integrity("已发布版本缺少重命名目标。"));
        }
        if !include_moves && requested.is_empty() {
            break;
        }
    }
    let mut baseline = store.author.baseline_digests();
    for path in requested {
        let (sha256, length) = baseline
            .remove(path)
            .map(|(sha, len)| (Some(sha), len))
            .unwrap_or_default();
        found.insert(
            path.to_owned(),
            Generated {
                generation: 0,
                sha256,
                length,
                release: None,
            },
        );
    }
    Ok(found)
}

/// 与接管时的差异只用于历史对照，不足以判断从最近一次写入以来发生的外部改动。
pub(crate) fn status_line(
    store: &VaultStore,
    current: &mut BTreeMap<String, Vec<u8>>,
    rows: &[ReleaseRow],
) -> Result<String, ProjectError> {
    if rows.iter().any(|row| row.status == STATUS_PENDING)
        || !store.incomplete_releases().is_empty()
    {
        return Ok(
            "与上次生成稿的比较暂缓，存在待恢复版本，不能把部分写入识别为人工改动。".to_owned(),
        );
    }
    store.require_baseline()?;
    let paths = store.author.managed();
    let origins = for_paths(
        store,
        paths.iter().map(String::as_str).collect(),
        rows,
        true,
    )?;
    let mut extra = BTreeMap::new();
    let mut moves = 0;
    for path in origins.keys().filter(|path| !paths.contains(*path)) {
        moves += 1;
        if let Some(bytes) = store.observed_target(path)? {
            extra.insert(path.clone(), bytes);
        }
    }
    current.append(&mut extra);
    let mut count = 0;
    let mut sample = Vec::new();
    for (path, origin) in origins {
        let observed = current.get(&path).map(|bytes| sha256(bytes));
        if observed != origin.sha256 {
            count += 1;
            if sample.len() < 10 {
                let change = if observed.is_none() {
                    "缺失"
                } else if origin.sha256.is_none() {
                    "重新出现"
                } else {
                    "内容变化"
                };
                sample.push(format!("{path} {change}"));
            }
        }
    }
    let mut line = format!("与上次生成稿不同：{count} 项（逐一比较接管清单中的路径）");
    if moves > 0 {
        line = format!(
            "与上次生成稿不同：{count} 项（含 {moves} 个已发布的重命名目标，仅核对，不扩展写入范围）"
        );
    }
    if count > 0 {
        line.push_str("。以下内容按人工改动保护：");
        line.push_str(&sample.join("、"));
        if count > sample.len() {
            line.push_str("等，最多列出 10 项");
        }
    }
    Ok(line)
}

/// 按已验证的历史位置读取，不从已经被改写的现场或可变的候选目录补原稿。
pub(super) fn read(
    store: &VaultStore,
    path: &str,
    origin: &Generated,
) -> Result<Option<Vec<u8>>, ProjectError> {
    let Some(expected) = &origin.sha256 else {
        return Ok(None);
    };
    let root = match &origin.release {
        Some(id) => store.release_dir(id).join(RELEASE_CANDIDATE),
        None => store.root().join(BASELINE),
    };
    let file = joined(&root, path);
    project::check_components(&file)?;
    project::checked_file(&file)?;
    let data = read_bounded(&file, MAX_BYTES)?;
    if data.len() as u64 != origin.length || sha256(&data) != *expected {
        return Err(integrity(format!(
            "{} 的生成副本与已记录摘要不符，无法逐项对照。",
            path
        )));
    }
    Ok(Some(data))
}
