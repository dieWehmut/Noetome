//! The accepted dispositions determine membership, never the plan or a text search.
use super::*;

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Selection {
    schema_version: u32,
    run_id: String,
    ir_revision: u64,
    pages: Vec<(String, u32)>,
}

fn location(row: &Value) -> Result<(String, u32), ProjectError> {
    Ok((
        field_nonempty_str(row, "source_id")?.into(),
        field_u32(row, "page_number")?,
    ))
}

// Paged reads are bound to the same SQLite snapshot. Cap both retained rows
// and bytes before allocating a whole run, including out-of-sample candidates.
fn rows(
    snapshot: &store::ReadSnapshot<'_>,
    run: &str,
    kind: &str,
    expected: u64,
) -> ResultOf<Vec<Value>> {
    let mut rows = Vec::new();
    let mut bytes = 0;
    while (rows.len() as u64) < expected {
        let mut page = snapshot.query(run, kind, rows.len() as u64, 50, "")?;
        bytes += page.to_string().len();
        if bytes > 32 * 1024 * 1024
            || page["total"] != expected
            || field_array(&page, "items")?.is_empty()
        {
            return Err(integrity("学习输入分页不完整或超过样章读取上限。"));
        }
        rows.append(page["items"].as_array_mut().unwrap());
    }
    if rows.len() as u64 != expected {
        return Err(integrity("学习输入数量不一致。"));
    }
    Ok(rows)
}

fn verify_quote(
    cache: &mut PageTruthCache<'_>,
    decision: &Value,
    unit: &Value,
    ev: &Value,
) -> Result<(), ProjectError> {
    let (source, number) = location(decision)?;
    let pin = field_nonempty_str(decision, "page_sha256")?;
    let start = field_u64(ev, "start_byte")?;
    let end = field_u64(ev, "end_byte")?;
    let quote = field_nonempty_str(ev, "quote")?;
    let saved = cache.page(&source, number, pin)?;
    let text = field_str(saved, "text")?;
    let unit_text = page_text_slice(
        text,
        field_u64(unit, "start_byte")?,
        field_u64(unit, "end_byte")?,
        "学习单元",
    )?;
    if [
        "source_id",
        "source_sha256",
        "page_number",
        "page_sha256",
        "unit_id",
    ]
    .iter()
    .any(|k| ev[*k] != decision[*k] || unit[*k] != decision[*k])
        || ev["request_id"] != decision["request_id"]
        || unit["status"] != "confirmed"
        || unit["excerpt_sha256"] != sha256(unit_text.as_bytes())
        || start >= end
        || start < field_u64(unit, "start_byte")?
        || end > field_u64(unit, "end_byte")?
        || ev["excerpt_sha256"] != sha256(quote.as_bytes())
        || page_text_slice(field_str(saved, "text")?, start, end, "学习引文")? != quote
    {
        return Err(integrity("学习引文与原始单元、请求或保存页不一致。"));
    }
    Ok(())
}

pub(super) fn load(project: &Path, run: &str, scope: &Selection) -> Result<Value, ProjectError> {
    load_inner(project, run, scope, false)
}

pub(super) fn chapter(project: &Path, run: &str, summary: &RunSummary) -> ResultOf<Value> {
    let pages = summary
        .sources
        .iter()
        .flat_map(|s| {
            (1..=s.physical_pages)
                .filter(|n| s.contains_page(*n))
                .map(|n| (s.source_id.clone(), n))
        })
        .collect();
    load_inner(
        project,
        run,
        &Selection {
            schema_version: 1,
            run_id: run.into(),
            ir_revision: summary.ir_revision,
            pages,
        },
        true,
    )
}

fn load_inner(project: &Path, run: &str, scope: &Selection, chapter: bool) -> ResultOf<Value> {
    let selected: BTreeSet<_> = scope.pages.iter().cloned().collect();
    if scope.schema_version != 1
        || scope.run_id != run
        || selected.is_empty()
        || selected.len() != scope.pages.len()
        || (!chapter && selected.len() > 32)
    {
        return Err(integrity(
            "样章须指定同一运行中 1 至 32 个不重复的来源和页号。",
        ));
    }
    let store = required(project)?;
    let snapshot = store.read_snapshot()?;
    let summary = snapshot.summary(run)?;
    if summary.ir_revision != scope.ir_revision
        || !precise_request(&summary)
        || summary.status == "running"
        || summary.atoms > 20_000
        || summary.evidence > 100_000
        || summary.units_total > 20_000
        || summary.physical_pages > 10_000
        || summary.dispositions > 40_000
    {
        return Err(integrity(
            "运行版本、状态、规模或精确证据策略不适用于离线样章。",
        ));
    }
    let version = snapshot.settled_version(run)?;
    let sources = summary_source_map(&summary)?;
    let mut names = BTreeMap::new();
    for (id, number) in &selected {
        let scope = sources
            .get(id.as_str())
            .filter(|s| s.contains_page(*number))
            .ok_or_else(|| integrity("样章选页不属于运行。"))?;
        if !names.contains_key(id) {
            let source = corpus::verify_source(project, id)?;
            if source.content_sha256.as_deref() != Some(&scope.source_sha256)
                || source.page_count != Some(scope.physical_pages)
            {
                return Err(integrity("原件版本与运行不一致。"));
            }
            names.insert(id, scope.display_name.as_str());
        }
    }
    snapshot.verify_dispositions(run)?;
    let mut pages = BTreeMap::new();
    for page in rows(&snapshot, run, "pages", summary.physical_pages)? {
        let key = location(&page)?;
        if selected.contains(&key)
            && (page["in_scope"] != true
                || page["source_sha256"] != sources[key.0.as_str()].source_sha256
                || pages.insert(key, page).is_some())
        {
            return Err(integrity("样章来源页重复或版本错误。"));
        }
    }
    if pages.len() != selected.len() {
        return Err(integrity("缺少选定来源页。"));
    }
    let mut decisions = BTreeMap::new();
    let mut rejected = Vec::new();
    for row in rows(&snapshot, run, "dispositions", summary.dispositions)? {
        if row["disposition"] == "accepted" {
            let id = field_nonempty_str(&row, "atom_id")?.to_owned();
            if decisions.insert(id, row).is_some() {
                return Err(integrity("重复接受同一输入。"));
            }
        } else if selected.contains(&location(&row)?) {
            rejected.push(row);
        }
    }
    if decisions.len() as u64 != summary.atoms {
        return Err(integrity("缺少逐项接受记录，不能确定样章分母。"));
    }
    let mut units = BTreeMap::new();
    for row in rows(&snapshot, run, "units", summary.units_total)? {
        if selected.contains(&location(&row)?)
            && units
                .insert(field_nonempty_str(&row, "unit_id")?.to_owned(), row)
                .is_some()
        {
            return Err(integrity("单元身份重复。"));
        }
    }
    let mut cache = PageTruthCache::new(project);
    let mut records = BTreeMap::new();
    let mut evidence = BTreeMap::new();
    let mut order = Vec::new();
    let mut empty = selected.clone();
    let mut evidence_bytes = 0usize;
    for atom in rows(&snapshot, run, "atoms", summary.atoms)? {
        let id = field_nonempty_str(&atom, "atom_id")?.to_owned();
        let row = decisions
            .remove(&id)
            .ok_or_else(|| integrity("输入重复或缺少接受记录。"))?;
        let key = location(&row)?;
        let Some(page) = pages.get(&key) else {
            continue;
        };
        if page["page_sha256"] != row["page_sha256"]
            || page["source_sha256"] != row["source_sha256"]
        {
            return Err(integrity("接受记录与选页版本不一致。"));
        }
        let unit = units
            .get(field_nonempty_str(&row, "unit_id")?)
            .ok_or_else(|| integrity("接受记录缺少选中单元。"))?;
        let mut supports = false;
        let mut seen = BTreeSet::new();
        for link in field_array(&atom, "evidence_links")? {
            let eid = field_nonempty_str(link, "evidence_id")?;
            let role = field_nonempty_str(link, "relation")?;
            if !matches!(role, "supports" | "qualifies" | "refutes") || !seen.insert((eid, role)) {
                return Err(integrity("引文关系重复或未知。"));
            }
            supports |= role == "supports";
            let ev = snapshot.evidence(run, eid)?;
            if ev["evidence_id"] != eid {
                return Err(integrity("引文身份不符。"));
            }
            verify_quote(&mut cache, &row, unit, &ev)?;
            evidence_bytes += ev.to_string().len();
            if evidence_bytes > 8 * 1024 * 1024 {
                return Err(integrity("选页引文过多，请缩小范围。"));
            }
            evidence.insert(eid.to_owned(), ev);
        }
        if !supports {
            return Err(integrity("输入缺少支持引文。"));
        }
        empty.remove(&key);
        order.push(id.clone());
        records.insert(id, json!({"atom":atom,"decision":row}));
    }
    if !decisions.is_empty() || records.is_empty() {
        return Err(integrity("样章没有可用输入或接受记录未对齐。"));
    }
    let mut data = json!({"selection":scope,"usage_version":version,"sources":names,
        "pages":pages.values().collect::<Vec<_>>(),"no_atoms":empty,"rejected":rejected,
        "records":records,"evidence":evidence});
    if chapter {
        let mut concepts = BTreeMap::new();
        for row in rows(&snapshot, run, "concepts", summary.concepts)? {
            let key = field_nonempty_str(&row, "concept_id")?.to_owned();
            if concepts.insert(key, row).is_some() {
                return Err(integrity("概念身份重复。"));
            }
        }
        let mut ambiguous = BTreeSet::new();
        let total = field_u64(&snapshot.query(run, "issues", 0, 1, "")?, "total")?;
        for issue in rows(&snapshot, run, "issues", total)? {
            if issue["code"] == "CONCEPT_IDENTITY_UNRESOLVED" && issue["resolution"] == "pending" {
                ambiguous.insert(field_nonempty_str(&issue["detail"], "concept_id")?.to_owned());
            }
        }
        data["order"] = json!(order);
        data["concepts"] = json!(concepts);
        data["ambiguous"] = json!(ambiguous);
        data["strategy"] = json!(summary.request_strategy_version);
        data["config_sha256"] = json!(sha256(
            &serde_json::to_vec(&snapshot.config(run)?)
                .map_err(|_| integrity("编译配置不可读。"))?
        ));
    }
    let bytes = serde_json::to_vec(&data).map_err(|_| integrity("选页无法编码。"))?;
    if bytes.len() > 8 * 1024 * 1024 {
        return Err(integrity("选页数据过大，请缩小范围。"));
    }
    Ok(json!({"input_sha256":sha256(&bytes),"data":data}))
}
