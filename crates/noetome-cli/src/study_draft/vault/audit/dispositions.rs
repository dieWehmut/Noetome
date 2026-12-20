use super::*;

#[derive(Default)]
struct ExpectedPage<'a> {
    claims: Vec<(usize, &'a str)>,
    failed: Vec<&'a Value>,
    rejected: Vec<&'a Value>,
}

fn page_of(row: &Value) -> Result<usize> {
    Ok(usize::try_from(row["page"].as_u64().ok_or("缺历史页码")?)?)
}

pub(super) fn check_all(
    state: &State,
    notes: &Notes,
    found: &Placements,
    manifest: &Value,
    by_page: bool,
) -> Result<BTreeSet<usize>> {
    let mut risk = Reader::open(state, notes, "风险清单", "风险清单")?;
    risk.link("首页", None, None)?;
    risk.take(&format!(" · {RISK_GUIDE}\n\n"))?;
    let ledger = manifest["claims"].as_array().ok_or("缺少对账主张")?;
    check(ledger.len() == state.claims.len(), "主张分母不符")?;
    let mut pages = BTreeMap::<usize, ExpectedPage>::new();
    if by_page {
        for &n in &state.edition.as_ref().ok_or("缺本地编排")?.missing_pages {
            pages.entry(n).or_default();
        }
    } else {
        pages.entry(0).or_default();
    }
    let section = |n| if by_page { n } else { 0 };
    for ((&key, claim), entry) in state.claims.iter().zip(ledger) {
        let item = state.item(key);
        check(
            entry["claim"] == key
                && entry["stable_id"] == state.stable_id(key)
                && entry["atom"] == item.atom
                && entry["review"] == serde_json::to_value(claim)?,
            "主张对账错位",
        )?;
        let result = &entry["result"];
        if let Some(&(head, root)) = found.get(&key) {
            check(
                result["note"] == topic(state, head)
                    && result["canonical"] == state.stable_id(root)
                    && result.get("risk").is_none(),
                "正文归属对账不符",
            )?;
        } else {
            let reason = if state.holds.contains(&key) {
                if state.chapter.is_some() {
                    "同一条件下说法冲突，双方待核"
                } else {
                    "协调冲突或缺证"
                }
            } else {
                state.risks.get(&key).ok_or("未隔离主张缺正文")?
            };
            check(result == &json!({"risk":reason}), "隔离去向对账不符")?;
            pages
                .entry(section(item.page))
                .or_default()
                .claims
                .push((key, reason));
        }
    }
    for row in &state.input.attempts {
        if row["state"] == "failed" {
            pages
                .entry(section(page_of(row)?))
                .or_default()
                .failed
                .push(row);
        }
    }
    for row in &state.input.rejected {
        pages
            .entry(section(page_of(row)?))
            .or_default()
            .rejected
            .push(row);
    }
    let mut page_blocks = BTreeSet::new();
    for (n, expected) in pages {
        if by_page {
            page_blocks.insert(n);
            risk.take("## 第 ")?;
            check(risk.number()? == n, "风险页次序不符")?;
            risk.take(" 页")?;
            risk.block(&format!("p-{n}"))?;
            risk.take("隔离主张 ")?;
            check(risk.number()? == expected.claims.len(), "逐页隔离数不符")?;
            risk.take(" 条 · 历史失败 ")?;
            check(risk.number()? == expected.failed.len(), "逐页失败数不符")?;
            risk.take(" 次 · 未入库候选 ")?;
            check(
                risk.number()? == expected.rejected.len(),
                "逐页未入库数不符",
            )?;
            risk.take(" 条\n\n")?;
        }
        for (key, reason) in expected.claims {
            let item = state.item(key);
            risk.take(&format!("**隔离 {key}** "))?;
            risk.field(&item.name)?;
            risk.take(" · ")?;
            risk.field(&item.text)?;
            risk.claim_limits(state, key, by_page)?;
            risk.take(" **原因** ")?;
            risk.field(reason)?;
            risk.take(" ")?;
            let number = (key - 1) % state.input.candidates.len() + 1;
            risk.link("来源索引", Some(&format!("a-{number}")), Some("原主张"))?;
            for other in materials::conflicts(state, key)? {
                risk.take(" · ")?;
                risk.link(
                    "风险清单",
                    Some(&state.stable_id(other)),
                    Some(&format!("对照冲突项 {other}")),
                )?;
            }
            risk.citations(state, key)?;
        }
        if !by_page {
            risk.take("## 原始失败、缺回执和未入库候选\n\n")?;
        }
        for (label, items) in [
            ("**历史失败** ", expected.failed),
            ("**未入库** ", expected.rejected),
        ] {
            for item in items {
                if by_page || state.chapter.is_some() {
                    risk.take(label)?;
                }
                risk.take("第 ")?;
                check(item["page"] == risk.number()?, "历史失败串页")?;
                risk.take(" 页 · ")?;
                risk.field(item["atom"]["concept"].as_str().unwrap_or("历史请求"))?;
                risk.take(" · ")?;
                risk.field(item["reason"].as_str().unwrap_or("未解析"))?;
                risk.take(" · ")?;
                risk.field(item["request"].as_str().ok_or("缺历史请求")?)?;
                if state.chapter.is_some() {
                    if let Some(text) = item["atom"]["text"].as_str() {
                        risk.take(" · ")?;
                        risk.field(text)?;
                    }
                    risk.take(" · ")?;
                    risk.document_page(
                        state,
                        item["run"].as_str().ok_or("缺少资料运行")?,
                        page_of(item)?,
                    )?;
                    risk.block(&materials::gap(item)?)?;
                } else {
                    risk.take("\n\n")?;
                }
            }
        }
    }
    risk.finish()?;
    Ok(page_blocks)
}
