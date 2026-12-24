//! The reader sees grouped reasons; the portable index keeps each disposition.
use super::*;

fn page_reference(data: &Value, row: &Value) -> ResultOf<String> {
    let id = field_str(row, "source_id")?;
    Ok(format!(
        "{} · 物理页 {}",
        precise_literal(field_str(&data["sources"], id)?),
        field_u32(row, "page_number")?
    ))
}
fn withheld(ch: &Chapter, decision: &Value) -> ResultOf<bool> {
    let source = field_str(decision, "source_id")?;
    let number = field_u32(decision, "page_number")?;
    Ok(ch
        .profile
        .review_only
        .iter()
        .any(|(id, n)| id == source && *n == number))
}

// Rejections and unreferenced concept rows have no accepted body span.
// Preserve counts and opaque bindings without exporting free-form details.
pub(super) fn redact_extra(ch: &Chapter, index: &mut Value) -> ResultOf<()> {
    if ch.profile.review_only.is_empty() {
        return Ok(());
    }
    let data = &ch.input["data"];
    let mut referenced = BTreeSet::new();
    for id in field_array(data, "order")? {
        let record = &data["records"][id.as_str().ok_or_else(|| integrity("缺少记录身份。"))?];
        if !withheld(ch, &record["decision"])? {
            for cid in field_array(&record["atom"], "concept_ids")? {
                referenced.insert(cid.as_str().ok_or_else(|| integrity("概念身份缺失。"))?);
            }
        }
    }
    for (cid, row) in data["concepts"]
        .as_object()
        .ok_or_else(|| integrity("概念表缺失。"))?
    {
        if !referenced.contains(cid.as_str()) {
            index["input"]["concepts"][cid] = json!({"concept_sha256":digest(row)?});
        }
    }
    for (i, row) in field_array(data, "rejected")?.iter().enumerate() {
        if withheld(ch, row)? {
            index["input"]["rejected"][i] = json!({"source_id":row["source_id"],"page_number":row["page_number"],
                "disposition":"rejected","record_sha256":digest(row)?});
        }
    }
    Ok(())
}

pub(super) fn pending(ch: &Chapter, index: &mut Value) -> ResultOf<Vec<u8>> {
    let data = &ch.input["data"];
    redact_extra(ch, index)?;
    let mut reasons = BTreeMap::<String, Vec<String>>::new();
    let mut notes = String::from(
        "# 待核对\n\n按原因归类。引文是课件中的说法，保留在此供核对。涉及图片、时效或适用范围的内容请以同一版本的原件为准。\n",
    );
    let mut locations = BTreeMap::<(String, u32), usize>::new();
    for key in field_array(data, "order")? {
        let id = key.as_str().ok_or_else(|| integrity("候选身份缺失。"))?;
        let coverage = &index["coverage"][id];
        let row = &data["records"][id];
        let decision = &row["decision"];
        if withheld(ch, decision)? {
            if coverage["destination"] != "pending" {
                return Err(integrity("仅供核对的选页混入正文。"));
            }
            let record = &mut index["input"]["records"][id];
            // Location and fingerprints stay portable. No prose or excerpts
            // from explicitly excluded pages are copied into the Vault.
            let atom = &row["atom"];
            record["atom"] = json!({"atom_id":id,"evidence_links":atom["evidence_links"],
                "atom_sha256":digest(atom)?,"qualifier_count":field_array(atom,"qualifiers")?.len(),
                "known":atom["measurement"]["value_status"]=="known"});
            for link in field_array(atom, "evidence_links")? {
                let eid = field_str(link, "evidence_id")?;
                index["input"]["evidence"][eid]["quote"] = Value::Null;
            }
            *locations
                .entry((
                    field_str(decision, "source_id")?.into(),
                    field_u32(decision, "page_number")?,
                ))
                .or_default() += 1;
            continue;
        }
        let page = page_reference(data, decision)?;
        if coverage["destination"] == "pending" {
            let reason = field_str(coverage, "reason")?;
            let mut detail = format!(
                "- {page}　{}\n",
                precise_literal(field_str(&row["atom"], "content")?)
            );
            for link in field_array(&row["atom"], "evidence_links")? {
                let ev = &data["evidence"][field_str(link, "evidence_id")?];
                let role = match field_str(link, "relation")? {
                    "supports" => "支持",
                    "qualifies" => "限定",
                    "refutes" => "反证",
                    _ => return Err(integrity("未知证据关系。")),
                };
                writeln!(
                    detail,
                    "  - {role}　「{}」",
                    precise_literal(
                        &field_str(ev, "quote")?
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ")
                    )
                )
                .unwrap();
            }
            reasons.entry(reason.into()).or_default().push(detail);
        } else if let Some(note) = coverage["claim"]["caveat"].as_str() {
            reasons
                .entry("已采用部分内容，另有细节存疑".into())
                .or_default()
                .push(format!("- {page}　{note}\n"));
        }
    }
    for (reason, items) in reasons {
        writeln!(
            notes,
            "\n## {}（{} 条）\n",
            reason.trim_end_matches('。'),
            items.len()
        )
        .unwrap();
        for item in items {
            notes.push_str(&item);
        }
    }
    if !locations.is_empty() {
        notes.push_str(
            "\n## 仅保留位置的材料\n\n这些页面未发送给写作模型。正文和引文请在原项目查看。\n\n",
        );
        for ((id, n), count) in locations {
            writeln!(
                notes,
                "- {} · 物理页 {n}　{count} 条",
                precise_literal(field_str(&data["sources"], &id)?)
            )
            .unwrap();
        }
    }
    let empty = field_array(data, "no_atoms")?;
    if !empty.is_empty() {
        notes.push_str("\n## 没有独立候选的页面\n\n空结果不能说明没有知识，请检查原图和原任务中的失败原因。\n\n");
        for pair in empty {
            let id = pair[0].as_str().ok_or_else(|| integrity("缺少来源。"))?;
            writeln!(
                notes,
                "- {} · 物理页 {}",
                precise_literal(field_str(&data["sources"], id)?),
                pair[1]
            )
            .unwrap();
        }
    }
    let rejected = field_array(data, "rejected")?.len();
    if rejected != 0 {
        writeln!(
            notes,
            "\n另有 {rejected} 个未被原任务接受的候选，未计入正文分母。"
        )
        .unwrap();
    }
    let review = field_array(data, "pages")?
        .iter()
        .filter(|p| p["status"] == "failed" || p["status"] == "needs_review")
        .collect::<Vec<_>>();
    if !review.is_empty() {
        notes.push_str("\n## 原任务仍需看图或复查的页面\n");
        for (id, name) in data["sources"].as_object().unwrap() {
            let list = review
                .iter()
                .filter(|p| p["source_id"] == *id)
                .map(|p| p["page_number"].to_string())
                .collect::<Vec<_>>();
            if !list.is_empty() {
                writeln!(
                    notes,
                    "\n{}　物理页 {}。",
                    precise_literal(name.as_str().unwrap()),
                    list.join("、")
                )
                .unwrap();
            }
        }
    }
    check_note_size(&notes)?;
    Ok(notes.into_bytes())
}
