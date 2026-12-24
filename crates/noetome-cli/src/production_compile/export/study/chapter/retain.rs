//! Carry forward an explicitly pinned, independently compilable local sample.
//! This is a publishing decision, never part of the outbound model prompt.
use super::*;

pub(super) struct Retained {
    pub ids: BTreeSet<String>,
    pub topics: Vec<Value>,
    pub pending: BTreeMap<String, String>,
    pub ordinal: usize,
}

pub(super) fn read(
    project: &Path,
    run: &str,
    work: &Path,
    ch: &Chapter,
) -> ResultOf<Option<Retained>> {
    let Some(pin) = &ch.profile.retained_plan_sha256 else {
        return Ok(None);
    };
    let raw = read_artifact(&work.join("retained-plan.json"), 1024 * 1024)?;
    if sha256(&raw) != *pin {
        return Err(integrity("保留样章的计划已变化。"));
    }
    let value = strict_json(&raw, "保留样章")?;
    let plan: render::Plan =
        serde_json::from_value(value.clone()).map_err(|_| integrity("保留样章格式无效。"))?;
    let input = source::load(project, run, &plan.selection)?;
    render::compile(&plan, &input, pin)?;
    let topics = field_array(&value, "topics")?.clone();
    for topic in &topics {
        if !audit::heading(field_str(topic, "title")?) {
            return Err(integrity("保留样章也须使用简短陈述句。"));
        }
    }
    let data = &ch.input["data"];
    let mut ids = BTreeSet::new();
    let records = input["data"]["records"]
        .as_object()
        .ok_or_else(|| integrity("保留样章缺少输入。"))?;
    for (id, row) in records {
        if data["records"][id] != *row || ch.held.contains_key(id) {
            return Err(integrity("样章与当前证据不一致，或包含须隔离的材料。"));
        }
        ids.insert(id.clone());
    }
    if input["data"]["usage_version"] != data["usage_version"] {
        return Err(integrity("样章对应的运行版本已变化。"));
    }
    for (id, duplicates) in &ch.aliases {
        if duplicates
            .iter()
            .any(|a| ids.contains(a) != ids.contains(id))
        {
            return Err(integrity("保留范围不能拆分同一合并组。"));
        }
    }
    let ordinal = field_array(data, "order")?
        .iter()
        .position(|id| id.as_str().is_some_and(|id| ids.contains(id)))
        .ok_or_else(|| integrity("保留样章不在本章内。"))?;
    let pending = field_array(&value, "pending")?
        .iter()
        .map(|item| {
            Ok((
                field_nonempty_str(item, "atom_id")?.into(),
                field_nonempty_str(item, "reason")?.into(),
            ))
        })
        .collect::<ResultOf<BTreeMap<_, _>>>()?;
    Ok(Some(Retained {
        ids,
        topics,
        pending,
        ordinal,
    }))
}
pub(super) fn apply(
    ch: &Chapter,
    retained: Retained,
    topics: &mut Vec<Value>,
    held: &mut BTreeMap<String, String>,
) -> ResultOf<()> {
    let order = field_array(&ch.input["data"], "order")?;
    let earlier: BTreeSet<_> = order[..retained.ordinal]
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let position = topics
        .iter()
        .position(|topic| {
            !topic["paragraphs"].as_array().unwrap().iter().any(|p| {
                p["claims"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|c| c["atom_id"].as_str().is_some_and(|id| earlier.contains(id)))
            })
        })
        .unwrap_or(topics.len());
    for id in &retained.ids {
        held.remove(id);
    }
    held.extend(retained.pending);
    topics.splice(position..position, retained.topics);
    Ok(())
}
