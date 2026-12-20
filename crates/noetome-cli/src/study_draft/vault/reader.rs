//! Build the pending-review view only from a verified projection and its
//! authenticated, in-memory page revisions. No Markdown is interpreted here.
use super::*;

const MAX_READER_BYTES: usize = 4 << 20;
const CONTEXT_CHARS: usize = 96;

fn field<'a>(value: &'a Value, name: &str) -> Result<&'a str> {
    value[name]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or("阅读来源缺少字段".into())
}

fn clean(text: &str) -> String {
    text.chars().map(display).collect()
}

// Coordinates are absolute page UTF-8 bytes, not JS string indices. Keep
// the exact quote intact even for non-BMP characters and line breaks.
fn passage(text: &str, item: &Candidate, slot: usize) -> Result<Value> {
    let proof = slot
        .checked_sub(1)
        .and_then(|i| item.evidence.get(i))
        .ok_or("阅读引文序号无效")?;
    let (start, end) = (proof.start, proof.end);
    check(
        start < end && text.get(start..end) == Some(proof.quote.as_str()),
        "阅读引文与原页字节不符",
    )?;
    let left = text[..start]
        .char_indices()
        .rev()
        .nth(CONTEXT_CHARS - 1)
        .map_or(0, |v| v.0);
    let right = text[end..]
        .char_indices()
        .nth(CONTEXT_CHARS)
        .map_or(text.len(), |v| end + v.0);
    Ok(json!({
        "id": proof_id(item,slot), "role":proof.relation, "start":start, "end":end,
        "before": &text[left..start], "quote":proof.quote, "after":&text[end..right],
    }))
}

#[derive(Default, Serialize)]
struct Coverage {
    body: usize,
    risks: Vec<Value>,
    failed: usize,
    rejected: usize,
    missing_receipts: usize,
}

fn count_history(input: &Snapshot, coverage: &mut BTreeMap<usize, Coverage>) -> Result<()> {
    for (rows, rejected) in [(&input.attempts, false), (&input.rejected, true)] {
        for row in rows {
            let page = usize::try_from(row["page"].as_u64().ok_or("缺历史页码")?)?;
            let bucket = coverage.get_mut(&page).ok_or("历史记录页码越界")?;
            if rejected {
                bucket.rejected += 1;
            } else {
                bucket.failed += usize::from(row["state"] == "failed");
                bucket.missing_receipts += usize::from(row["receipt"].is_null());
            }
        }
    }
    Ok(())
}

fn source_list(input: &Snapshot) -> Result<Vec<Value>> {
    let mut runs = BTreeSet::new();
    let mut sources = Vec::new();
    for source in &input.sources {
        let run = field(source, "run")?;
        let scope = &source["scope"];
        check(runs.insert(run), "阅读来源运行重复")?;
        for row in source["pages"].as_array().ok_or("阅读来源缺少原页")? {
            let page = usize::try_from(row["page"].as_u64().ok_or("阅读来源缺页码")?)?;
            let text = input
                .originals
                .get(&(run.to_owned(), page))
                .ok_or("需要重新核验原始页")?;
            check(
                hash(text.as_bytes()) == field(row, "text_sha")?,
                "阅读原页校验不符",
            )?;
        }
        sources.push(json!({"run":run,"name":clean(field(scope,"display_name")?),
            "sha256":field(scope,"source_sha256")?}));
    }
    check(!sources.is_empty(), "缺阅读来源")?;
    Ok(sources)
}

fn block(state: &State, key: usize, kind: Option<Kind>) -> Result<Value> {
    let item = state.item(key);
    let claim = state.claims.get(&key).ok_or("缺正文主张")?;
    check(
        !state.holds.contains(&key)
            && !state.risks.contains_key(&key)
            && claim.verdict == review::Verdict::Ok,
        "隔离主张不可进入阅读正文",
    )?;
    let page = state
        .input
        .originals
        .get(&(item.run.clone(), item.page))
        .ok_or("缺少原始页")?;
    let proofs = claim
        .refs
        .iter()
        .map(|&slot| passage(page, item, slot))
        .collect::<Result<Vec<_>>>()?;
    check(
        proofs.iter().any(|p| p["role"] == "supports")
            && proofs.iter().all(|p| p["role"] != "refutes"),
        "正文缺少支持或存在反证",
    )?;
    let quantity = (!item.measure.is_null()).then(|| match known_quantity(item) {
        Some((value, unit)) => clean(&format!("{value} {unit}")),
        None => clean(&item.measure.to_string()),
    });
    let duplicate = kind == Some(Kind::Duplicate);
    Ok(
        json!({"id":state.stable_id(key),"name":clean(&item.name),"kind":kind,
        "parallel":state.parallel(key),"detail":if duplicate {None} else {Some(clean(&claim.detail))},
        "conditions":item.conditions.iter().map(|s|clean(s)).collect::<Vec<_>>(),
        "quantity":quantity,"run":item.run,"page":item.page,"page_sha256":item.page_sha,
        "original":clean(&item.text),"proofs":proofs}),
    )
}

pub(super) fn document(state: &State, notes: &Notes, report: Value) -> Result<Value> {
    let plan = state.plan.as_ref().ok_or("缺少主题编排")?;
    let edition = state
        .edition
        .as_ref()
        .ok_or("仅可阅读已复验的本地编排草稿")?;
    check(
        report["human_review"] == "pending" && report["revision"] == state.revision,
        "阅读版本或待审状态不符",
    )?;
    let mut coverage = state
        .input
        .physical_pages()?
        .into_iter()
        .map(|page| (page, Coverage::default()))
        .collect::<BTreeMap<_, _>>();
    let sources = source_list(&state.input)?;
    count_history(&state.input, &mut coverage)?;

    let mut seen = BTreeSet::new();
    let mut topics = Vec::new();
    for (head, roots, after) in &plan.topics {
        let mut groups = Vec::new();
        for &root in roots {
            let mut blocks = Vec::new();
            let others = state
                .roots
                .get(&root)
                .ok_or("缺少规范解释")?
                .iter()
                .map(|&(key, kind, _)| (key, Some(kind)));
            for (key, kind) in std::iter::once((root, None)).chain(others) {
                check(seen.insert(key), "正文说明重复归属")?;
                coverage
                    .get_mut(&state.item(key).page)
                    .ok_or("正文页码越界")?
                    .body += 1;
                blocks.push(block(state, key, kind)?);
            }
            groups.push(json!({"title":title(state,root),"blocks":blocks}));
        }
        topics.push(
            json!({"id":state.stable_id(*head),"title":clean(&lesson_title(state,*head)),
            "file":format!("{}.md",topic(state,*head)),
            "after":after.iter().map(|&n|state.stable_id(n)).collect::<Vec<_>>(),"groups":groups}),
        );
    }
    check(
        !seen.is_empty()
            && seen.len() == state.roots.len() + state.roots.values().map(Vec::len).sum::<usize>(),
        "正文覆盖不符",
    )?;
    let body = seen.len();
    for &key in state.risks.keys().chain(&state.holds) {
        check(seen.insert(key), "主张处置重复")?;
        let item = state.item(key);
        let reason = risks::detail(state, key)?.reason;
        coverage
            .get_mut(&item.page)
            .ok_or("待核页码越界")?
            .risks
            .push(json!({"name":clean(&item.name),"reason":clean(reason),"run":item.run}));
    }
    check(
        seen.len() == state.claims.len() && report["isolated"] == seen.len() - body,
        "正文与待核未对账",
    )?;
    let pages = coverage
        .into_iter()
        .map(|(page, status)| {
            json!({
                "page":page,"counts":status
            })
        })
        .collect::<Vec<_>>();
    let manifest = hash(notes.get("对账.json").ok_or("缺对账清单")?.as_bytes());
    // Bind the watcher's first observation to the exact bytes checked here,
    // including the manifest. A second directory scan alone leaves a race.
    let files = notes
        .iter()
        .map(|(name, body)| (name, hash(body.as_bytes())))
        .collect::<BTreeMap<_, _>>();
    let data = json!({
        "inventory":hash(&serde_json::to_vec(&files)?),
        "check":report,
        "reader":{"version":1,"job":state.job,"revision":state.revision,
            "human_review":"pending","manifest":manifest,"digest":edition.digest,
            "parallel":state.reading,"sources":sources,"pages":pages,"topics":topics}
    });
    check(
        serde_json::to_vec(&data)?.len() <= MAX_READER_BYTES,
        "阅读快照过大",
    )?;
    Ok(data)
}

#[cfg(test)]
mod tests;
