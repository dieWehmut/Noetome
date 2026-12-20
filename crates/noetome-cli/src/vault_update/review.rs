//! 本地静态对照。只嵌入本次将改写的文件与影响清单，不携带机器路径或只读笔记正文。
use super::*;
use crate::vault_store::MAX_BYTES;

mod diff;
mod page;

const MAX_CONTENT: usize = 32 * 1024 * 1024;

#[derive(Serialize)]
struct Preview<'a> {
    policy: &'static str,
    plan_sha256: &'a str,
    summary: &'a str,
    case_id: &'a str,
    kind: &'a str,
    created_at: &'a str,
    affected_count: usize,
    manual_count: usize,
    files: Vec<PreviewFile<'a>>,
    dependencies: Vec<&'a str>,
    other_impacts: Vec<&'a Impact>,
}

#[derive(Serialize)]
struct PreviewFile<'a> {
    path: &'a str,
    action: EntryAction,
    generation: u64,
    manual: bool,
    generated: Version,
    current: Version,
    candidate: Version,
    edits: Option<Vec<diff::Hunk>>,
    changes: Option<Vec<diff::Hunk>>,
    impacts: Vec<&'a Impact>,
}

#[derive(Serialize)]
struct Version {
    sha256: Option<String>,
    bytes: usize,
    text: Option<String>,
}

fn too_large() -> ProjectError {
    error(
        "manual-review-limit",
        "本次对照超过上限。三份内容合计最多 32 MiB，每份文本最多 10 万行，页面最多 48 MiB。请按独立改动拆分计划。",
    )
}

impl Version {
    fn from(
        data: Option<Vec<u8>>,
        is_note: bool,
        budget: &mut usize,
    ) -> Result<Self, ProjectError> {
        let Some(data) = data else {
            return Ok(Self {
                sha256: None,
                bytes: 0,
                text: None,
            });
        };
        *budget = budget.checked_sub(data.len()).ok_or_else(too_large)?;
        let bytes = data.len();
        let sha256 = Some(sha256(&data));
        let text = if is_note && !data.contains(&0) {
            String::from_utf8(data).ok()
        } else {
            None
        };
        if text
            .as_ref()
            .is_some_and(|s| s.split_inclusive('\n').count() > diff::MAX_LINES)
        {
            return Err(too_large());
        }
        Ok(Self {
            sha256,
            bytes,
            text,
        })
    }

    fn lines(&self) -> Option<&str> {
        if self.sha256.is_none() {
            Some("")
        } else {
            self.text.as_deref()
        }
    }

    fn compare(&self, other: &Self) -> Option<Vec<diff::Hunk>> {
        Some(diff::ranges(self.lines()?, other.lines()?))
    }
}

fn current(store: &VaultStore, entry: &Entry) -> Result<Option<Vec<u8>>, ProjectError> {
    if entry.previous_sha256.is_empty() {
        return Ok(None);
    }
    let path = store.vault_path(&entry.path);
    project::check_components(&path)?;
    project::checked_file(&path)?;
    let bytes = read_bounded(&path, MAX_BYTES)?;
    if sha256(&bytes) != entry.previous_sha256 {
        return Err(stale("读取原件时发现新改动，请重新规划。"));
    }
    Ok(Some(bytes))
}

fn preview<'a>(
    store: &VaultStore,
    id: &'a str,
    payload: &'a PlanPayload,
    origins: &manual::Origins,
    mut staged: BTreeMap<String, Vec<u8>>,
) -> Result<Preview<'a>, ProjectError> {
    let mut impacts: BTreeMap<&str, Vec<&Impact>> = BTreeMap::new();
    for impact in &payload.impacts {
        impacts.entry(&impact.path).or_default().push(impact);
    }
    let mut notes = store.author.notes_set();
    for operation in &payload.operations {
        if let Operation::Rename { from, to } = operation
            && notes.contains(from)
        {
            notes.insert(to.clone());
        }
    }
    let mut budget = MAX_CONTENT;
    let mut files = Vec::with_capacity(payload.entries.len());
    for entry in &payload.entries {
        let path = entry.path.as_str();
        let origin = origins
            .get(path)
            .ok_or_else(|| integrity("缺少生成版本。"))?;
        let note = notes.contains(path);
        let generated = Version::from(generations::read(store, path, origin)?, note, &mut budget)?;
        let current = Version::from(current(store, entry)?, note, &mut budget)?;
        let candidate = Version::from(staged.remove(path), note, &mut budget)?;
        let manual = payload
            .manual_edits
            .binary_search_by(|item| item.path.as_str().cmp(path))
            .is_ok();
        if (generated.sha256 != current.sha256) != manual
            || candidate.sha256.as_deref()
                != (entry.action == EntryAction::Write).then_some(entry.sha256.as_str())
        {
            return Err(integrity("逐项对照的内容与计划摘要不一致。"));
        }
        files.push(PreviewFile {
            path,
            action: entry.action,
            generation: origin.generation,
            manual,
            edits: generated.compare(&current),
            changes: current.compare(&candidate),
            generated,
            current,
            candidate,
            impacts: impacts.remove(path).unwrap_or_default(),
        });
    }
    let dependencies = payload
        .stamps
        .iter()
        .filter(|slot| !origins.contains_key(&slot.path))
        .map(|slot| slot.path.as_str())
        .collect();
    Ok(Preview {
        policy: manual::REVIEW_POLICY,
        plan_sha256: id,
        summary: &payload.summary,
        case_id: &payload.case_id,
        kind: &payload.kind,
        created_at: &payload.created_at,
        affected_count: payload.stamps.len(),
        manual_count: payload.manual_edits.len(),
        files,
        dependencies,
        other_impacts: impacts.into_values().flatten().collect(),
    })
}

/// 只读打开账本，文件锁与批准路径相同，不生成批准，不执行发布。
pub fn review(root: &Path, plan: &Path, output: &Path) -> Result<String, ProjectError> {
    let path = resolve_caller_path(output)?;
    require_new_file(&path)?;
    if !path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("html"))
    {
        return Err(argument("离线预览请选择新的 .html 文件。"));
    }
    let store = VaultStore::open_readonly(root)?;
    store.require_baseline()?;
    let _lock = store.lock()?;
    let CheckedPlan {
        id,
        payload,
        origins,
        staged,
    } = checked_plan(&store, plan, &path, None)?;
    let data = preview(&store, &id, &payload, &origins, staged)?;
    let html = page::render(&data)?;
    // 较大的对照可能耗时。生成后重新核实现场和候选，不能把过时的字节当作当前原件。
    let staged = source_bytes(&store, &payload)?;
    verify_scene(&store, &payload, &states_from(&payload.entries))?;
    verify_graph(&store, &payload, Some(&staged))?;
    write_new_file(&path, &html)?;
    Ok(format!(
        "已生成本地对照页。计划 {id} 包含 {} 项写入或移除，另有 {} 项只读依赖。\n其中 {} 项与上次生成内容不同。预览含原文，请妥善保存。未批准，未发布。\n",
        data.files.len(),
        data.dependencies.len(),
        data.manual_count
    ))
}
