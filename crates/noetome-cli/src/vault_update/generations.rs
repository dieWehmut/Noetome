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
) -> Result<ReleaseRecord, ProjectError> {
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
    if !payload.manual_edits.is_empty() {
        manual::check_receipt(store, &row.approval_sha256, &release.plan_sha256, &payload)?;
    }
    Ok(release)
}

pub(super) fn latest(
    store: &VaultStore,
    entries: &[Entry],
) -> Result<BTreeMap<String, Generated>, ProjectError> {
    let mut requested = BTreeSet::new();
    for entry in entries {
        // 路径稍后还将用于读取历史副本，绝不允许替换根或退到父目录。
        if entry.path.contains(':')
            || entry.path.split('/').any(|p| {
                p.is_empty()
                    || p == "."
                    || p == ".."
                    || p.contains('\\')
                    || p.eq_ignore_ascii_case(".obsidian")
            })
            || !requested.insert(entry.path.as_str())
        {
            return Err(integrity("生成版本查询有不合法或重复的路径。"));
        }
    }
    let mut found = BTreeMap::new();
    let rows = store.releases()?;
    store.check_release_index(&rows)?;
    for row in rows.iter().rev() {
        if row.status == STATUS_PENDING {
            continue;
        }
        let release = published(store, row)?;
        for item in release.entries {
            if requested.remove(item.path.as_str()) {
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
            }
        }
        if requested.is_empty() {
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
