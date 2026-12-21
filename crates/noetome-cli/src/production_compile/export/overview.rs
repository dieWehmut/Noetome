use super::*;

struct AtomRef<'a> {
    id: &'a str,
    atom: &'a Value,
    content: &'a str,
    place: (usize, u64, u64),
    pending: bool,
    other: Vec<(usize, u64)>,
}

fn text<'a>(value: &'a Value, what: &str) -> Result<&'a str, ProjectError> {
    value
        .as_str()
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| integrity(format!("{what}缺失或为空。")))
}

fn list<'a>(value: &'a Value, what: &str) -> Result<&'a Vec<Value>, ProjectError> {
    value
        .as_array()
        .filter(|items| !items.is_empty())
        .ok_or_else(|| integrity(format!("{what}缺失或为空。")))
}

fn label(value: &str) -> String {
    let flat = value
        .replace("\r\n", " ")
        .replace(|c: char| c == '\r' || c == '\n', " ");
    precise_literal(&flat)
}

fn join_literals(items: &[Value], what: &str, atom_id: &str) -> Result<String, ProjectError> {
    let mut joined = String::new();
    for (index, item) in items.iter().enumerate() {
        let value = item
            .as_str()
            .ok_or_else(|| integrity(format!("{what}不是文本：{atom_id}。")))?;
        if index > 0 {
            joined.push('；');
        }
        joined.push_str(&precise_literal(value));
    }
    Ok(joined)
}

fn collect_sources<'a>(
    summary: &'a RunSummary,
) -> Result<(Vec<&'a str>, BTreeMap<&'a str, usize>), ProjectError> {
    let mut names = Vec::with_capacity(summary.sources.len());
    let mut ranks = BTreeMap::new();
    for source in &summary.sources {
        let id = source.source_id.as_str();
        let name = source.display_name.as_str();
        if id.trim().is_empty() || name.trim().is_empty() {
            return Err(integrity("资料身份或名称为空。"));
        }
        if ranks.insert(id, names.len()).is_some() {
            return Err(integrity(format!("资料索引重复：{id}。")));
        }
        names.push(name);
    }
    Ok((names, ranks))
}

fn collect_concepts<'a>(
    concepts: &'a [Value],
) -> Result<(Vec<(&'a str, &'a str)>, BTreeMap<&'a str, &'a str>), ProjectError> {
    let mut ordered = Vec::with_capacity(concepts.len());
    let mut by_id = BTreeMap::new();
    for concept in concepts {
        let id = text(&concept["concept_id"], "概念身份")?;
        if !canonical_uuid(id) {
            return Err(integrity(format!("概念身份不是规范 UUID：{id}。")));
        }
        let name = text(&concept["canonical_name"], "概念名称")?;
        if by_id.insert(id, name).is_some() {
            return Err(integrity(format!("概念索引重复：{id}。")));
        }
        ordered.push((id, name));
    }
    Ok((ordered, by_id))
}

fn collect_atoms<'a>(
    atoms: &'a [Value],
    evidence: &BTreeMap<String, Value>,
    source_rank: &BTreeMap<&str, usize>,
    in_source_order: bool,
) -> Result<Vec<AtomRef<'a>>, ProjectError> {
    let mut entries = Vec::with_capacity(atoms.len());
    let mut atom_ids = BTreeSet::new();
    for atom in atoms {
        let id = text(&atom["atom_id"], "原子身份")?;
        if !atom_ids.insert(id) {
            return Err(integrity(format!("原子索引重复：{id}。")));
        }
        let content = text(&atom["content"], "原子正文")?;
        let links = list(&atom["evidence_links"], "原子证据引用")?;
        let mut place: Option<(usize, u64, u64)> = None;
        let mut pages = BTreeSet::new();
        let (mut has_support, mut has_refute) = (false, false);
        for link in links {
            let relation = text(&link["relation"], "证据关系")?;
            match relation {
                "supports" => has_support = true,
                "qualifies" => {}
                "refutes" => has_refute = true,
                _ => return Err(integrity(format!("证据关系不受支持：{relation}。"))),
            }
            let evidence_id = text(&link["evidence_id"], "证据身份")?;
            let record = evidence
                .get(evidence_id)
                .ok_or_else(|| integrity(format!("原子引用未知证据：{evidence_id}。")))?;
            let source_id = text(&record["source_id"], "证据来源")?;
            let rank = *source_rank
                .get(source_id)
                .ok_or_else(|| integrity(format!("证据引用未知来源：{source_id}。")))?;
            let page = record["page_number"]
                .as_u64()
                .filter(|page| *page > 0)
                .ok_or_else(|| integrity("证据物理页无效。"))?;
            let start = record["start_byte"]
                .as_u64()
                .ok_or_else(|| integrity("证据起始位置无效。"))?;
            let current = (rank, page, start);
            if place.is_none_or(|earliest| current < earliest) {
                place = Some(current);
            }
            pages.insert((rank, page));
        }
        let place = place.ok_or_else(|| integrity("原子缺少证据引用。"))?;
        let own_page = (place.0, place.1);
        let other: Vec<(usize, u64)> = pages
            .into_iter()
            .filter(|location| *location != own_page)
            .collect();
        entries.push(AtomRef {
            id,
            atom,
            content,
            place,
            pending: has_refute || !has_support,
            other,
        });
    }
    if in_source_order {
        // If two claims begin at the same line, keep their saved reading order.
        entries.sort_by_key(|a| a.place);
    } else {
        entries.sort_by(|a, b| a.place.cmp(&b.place).then_with(|| a.id.cmp(b.id)));
    }
    Ok(entries)
}

fn append_measurement(out: &mut String, atom: &AtomRef<'_>) -> Result<(), ProjectError> {
    let measurement = &atom.atom["measurement"];
    if measurement.is_null() {
        return Ok(());
    }
    if !measurement.is_object() {
        return Err(integrity("测量信息不可读。"));
    }
    let status = text(&measurement["value_status"], "数值状态")?;
    if status == "not_applicable" {
        return Ok(());
    }
    let unit = match &measurement["unit"] {
        Value::Null => "",
        Value::String(unit) => unit.as_str(),
        _ => return Err(integrity("测量单位不可读。")),
    };
    let line = match status {
        "known" => {
            let value = precise_literal(text(&measurement["value"], "已知数值")?);
            let unit = precise_literal(unit);
            if unit.is_empty() {
                format!("数值：{value}。")
            } else {
                format!("数值：{value} {unit}。")
            }
        }
        "unknown" => {
            let unit = precise_literal(unit);
            if unit.is_empty() {
                "数值：未知；单位：未知。".to_string()
            } else {
                format!("数值：未知；单位：{unit}。")
            }
        }
        _ => return Err(integrity(format!("数值状态不受支持：{status}。"))),
    };
    let _ = writeln!(out, "  - {line}");
    let conditions = &measurement["conditions"];
    if !conditions.is_null() {
        let values = conditions
            .as_array()
            .ok_or_else(|| integrity("测量条件不可读。"))?;
        if !values.is_empty() {
            let joined = join_literals(values, "测量条件", atom.id)?;
            let _ = writeln!(out, "  - 测量条件：{joined}。");
        }
    }
    Ok(())
}

fn render_atom<'a>(
    out: &mut String,
    atom: &AtomRef<'a>,
    names: &BTreeMap<&str, &str>,
    covered: &mut BTreeSet<&'a str>,
    sources: &[&str],
    layout: Option<&ReadingLayout>,
) -> Result<(), ProjectError> {
    let mut links = String::new();
    let mut local = BTreeSet::new();
    for raw in list(&atom.atom["concept_ids"], "原子概念关联")? {
        let concept_id = text(raw, "原子概念关联")?;
        if !local.insert(concept_id) {
            return Err(integrity(format!("原子概念关联重复：{}。", atom.id)));
        }
        let name = *names
            .get(concept_id)
            .ok_or_else(|| integrity(format!("原子引用未知概念：{concept_id}。")))?;
        if covered.insert(concept_id) || layout.is_some() {
            if !links.is_empty() {
                links.push('、');
            }
            if let Some(layout) = layout {
                let caption = if atom.atom["concept_ids"]
                    .as_array()
                    .is_some_and(|ids| ids.len() == 1)
                {
                    "查看原文".to_owned()
                } else {
                    label(name)
                };
                let _ = write!(
                    links,
                    "[{caption}]({}#^{})",
                    layout.path(concept_id)?,
                    reading_layout::anchor(atom.id)
                );
            } else {
                let _ = write!(links, "[{}](知识/{concept_id}.md)", label(name));
            }
        }
    }
    let body = precise_literal(atom.content);
    if layout.is_some() {
        let _ = write!(out, "- {body}");
        if !links.is_empty() {
            let _ = write!(out, "　{links}");
        }
        let _ = writeln!(out, " ^{}", reading_layout::anchor(atom.id));
    } else if links.is_empty() {
        let _ = writeln!(out, "- {body}");
    } else {
        let _ = writeln!(out, "- {links}：{body}");
    }
    let qualifiers = &atom.atom["qualifiers"];
    if !qualifiers.is_null() {
        let values = qualifiers
            .as_array()
            .ok_or_else(|| integrity("原子限定条件不可读。"))?;
        // Keep the exact text. Suppress only fields rendered verbatim again
        // immediately below as a unit or as a measurement condition.
        let filtered;
        let measurement = &atom.atom["measurement"];
        let values = if layout.is_some()
            && matches!(
                measurement["value_status"].as_str(),
                Some("known" | "unknown")
            ) {
            let conditions = measurement["conditions"].as_array();
            filtered = values
                .iter()
                .filter(|item| {
                    !item.is_string()
                        || (**item != measurement["unit"]
                            && !conditions.is_some_and(|c| c.contains(item)))
                })
                .cloned()
                .collect::<Vec<_>>();
            &filtered
        } else {
            values
        };
        if !values.is_empty() {
            let joined = join_literals(values, "限定条件", atom.id)?;
            let _ = writeln!(out, "  - 限定条件：{joined}。");
        }
    }
    append_measurement(out, atom)?;
    if !atom.other.is_empty() {
        let mut pages = String::new();
        for &(rank, page) in &atom.other {
            if !pages.is_empty() {
                pages.push('；');
            }
            let _ = write!(pages, "{} 物理页 {page}", label(sources[rank]));
        }
        let _ = writeln!(out, "  - 其他来源页：{pages}。");
    }
    out.push('\n');
    check_note_size(out)
}

pub(super) fn render(
    summary: &RunSummary,
    concepts: &[Value],
    atoms: &[Value],
    evidence: &BTreeMap<String, Value>,
    layout: Option<&ReadingLayout>,
    include_original: bool,
) -> Result<String, ProjectError> {
    if atoms.is_empty() {
        return Err(integrity("没有可生成的候选正文。"));
    }
    let (sources, ranks) = collect_sources(summary)?;
    let (ordered, names) = collect_concepts(concepts)?;
    let entries = collect_atoms(atoms, evidence, &ranks, layout.is_some())?;
    let mut out = String::new();
    if layout.is_some() {
        let _ = writeln!(
            out,
            "{}选取 {} 页，共 {} 条。点击链接对照原文。  ",
            reading_layout::PREFIX,
            summary.selected_pages,
            entries.len()
        );
        let _ = writeln!(out, "> [查看处理范围和待核对项](处理范围.md)\n");
        if include_original {
            let source = full_original(summary)?;
            let represented: BTreeSet<_> = entries.iter().map(|item| item.place.1).collect();
            let _ = writeln!(
                out,
                "> 本仓库包含完整 PDF。点击各段的「查看原页」可对照图表和版式。\n"
            );
            let mut first = true;
            for n in 1..=source.physical_pages {
                if represented.contains(&u64::from(n)) {
                    continue;
                }
                if first {
                    out.push_str("## 未形成正文的页面\n\n下列页没有独立要点，请对照原页。\n\n");
                    first = false;
                }
                let _ = write!(out, "[[{BOOK_PDF}#page={n}|第 {n} 页]]　");
                check_note_size(&out)?;
            }
            if !first {
                out.push_str("\n\n");
            }
        }
    } else {
        let _ = writeln!(out, "# 学习笔记\n");
        let _ = writeln!(
            out,
            "AI 草稿 · 语义未核验。已选 {} 页，共 {} 条笔记。点击概念可对照原文。\n",
            summary.selected_pages,
            entries.len()
        );
        let _ = writeln!(out, "[处理范围](处理范围.md)\n");
    }
    let mut covered = BTreeSet::new();
    let mut start = 0;
    while start < entries.len() {
        let (rank, page, _) = entries[start].place;
        let mut end = start + 1;
        while end < entries.len() && entries[end].place.0 == rank && entries[end].place.1 == page {
            end += 1;
        }
        let group = &entries[start..end];
        let title = group
            .iter()
            .find(|item| !item.pending && item.atom["kind"] == "definition")
            .and_then(|item| item.atom["concept_ids"][0].as_str())
            .and_then(|id| names.get(id))
            .filter(|name| name.chars().count() <= 24);
        if let Some(name) = title.filter(|_| layout.is_some()) {
            let _ = writeln!(
                out,
                "## {}\n\n{} · 物理页 {page}\n",
                label(name),
                label(sources[rank])
            );
        } else {
            let _ = writeln!(out, "## {} · 物理页 {page}\n", label(sources[rank]));
        }
        if include_original {
            let _ = writeln!(out, "[[{BOOK_PDF}#page={page}|查看原页 · 第 {page} 页]]\n");
        }
        if group.iter().any(|entry| !entry.pending) {
            if layout.is_none() {
                let _ = writeln!(out, "### 阅读笔记\n");
            }
            for entry in group.iter().filter(|entry| !entry.pending) {
                render_atom(&mut out, entry, &names, &mut covered, &sources, layout)?;
            }
        }
        if group.iter().any(|entry| entry.pending) {
            let _ = writeln!(out, "### 需要核对的主张\n");
            for entry in group.iter().filter(|entry| entry.pending) {
                render_atom(&mut out, entry, &names, &mut covered, &sources, layout)?;
            }
        }
        start = end;
    }
    if ordered.iter().any(|concept| !covered.contains(concept.0)) {
        let _ = writeln!(out, "## 概念索引\n");
        for &(id, name) in &ordered {
            if !covered.contains(id) {
                if let Some(layout) = layout {
                    let _ = writeln!(out, "- [{}]({})", label(name), layout.path(id)?);
                } else {
                    let _ = writeln!(out, "- [{}](知识/{id}.md)", label(name));
                }
                check_note_size(&out)?;
            }
        }
        out.push('\n');
    }
    check_note_size(&out)?;
    Ok(out)
}
