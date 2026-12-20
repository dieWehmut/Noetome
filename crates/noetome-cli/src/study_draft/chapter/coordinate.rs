//! Deterministic decisions for the annotated, verbatim exercise only.
//! Names, page numbers and text similarity are never identity evidence.
use super::*;
use organize::Kind;
use review::Verdict;

#[cfg(test)]
#[path = "coordinate_tests.rs"]
mod tests;

fn support(row: &Row, quote: &str) -> (Verdict, &'static str) {
    if row.text != quote {
        return (Verdict::Unrelated, "定位存在，但原段不支持该段摘录");
    }
    let fields = [&row.name, &row.relation, &row.object]
        .into_iter()
        .chain(&row.conditions)
        .chain(&row.exceptions)
        .chain((!row.period.is_empty()).then_some(&row.period));
    if !fields
        .into_iter()
        .all(|s| !s.trim().is_empty() && quote.contains(s))
    {
        return (Verdict::Weak, "对象、关系或限定在原段中不完整");
    }
    if let Some(quantity) = &row.quantity
        && (!quote.contains(&quantity.value) || !quote.contains(&quantity.unit))
    {
        return (Verdict::Weak, "量值或单位在原段中不完整");
    }
    if quote.contains(['=', '＝', '×', '÷', '∑', 'Δ']) || quote.contains("公式") {
        return (Verdict::Formula, "公式与适用条件待核");
    }
    // The ordinary assessment still checks for quantities, other scientific
    // notation, visual dependencies and complete citation coverage.
    (Verdict::Ok, "")
}

fn role(root: &Row, other: &Row) -> (Kind, &'static str) {
    if root.relation != other.relation {
        return (Kind::Complement, "概念身份一致，原文说明不同关系");
    }
    if root.period != other.period {
        return (Kind::History, "同一关系的原文注明了不同的适用时期");
    }
    if root.conditions != other.conditions || root.exceptions != other.exceptions {
        return (Kind::Condition, "适用条件或例外不同，保留各自的原段");
    }
    if root.text == other.text && root.name == other.name && root.object == other.object {
        return (
            Kind::Duplicate,
            "同一概念的完整原段、关系、取值与适用范围一致",
        );
    }
    (Kind::Complement, "同一关系和取值，另有原文细节")
}

impl Prepared {
    pub(super) fn review(&self, state: &State, ticket: &str) -> Result<Value> {
        let mut items = Vec::new();
        for record in &state.batches[state.reviewed].rows {
            let id = record[0].as_u64().ok_or("离线核对编号无效")? as usize;
            let row = self.row(id);
            let [proof] = state.item(id).evidence.as_slice() else {
                return Err("逐段摘录需要唯一原段".into());
            };
            let (verdict, doubt) = support(row, &proof.quote);
            items.push(json!([
                id,
                [[
                    verdict,
                    row.name,
                    row.relation,
                    row.object,
                    row.text,
                    [1],
                    proof.quote,
                    doubt
                ]]
            ]));
        }
        Ok(json!({"ticket":ticket,"items":items}))
    }

    pub(super) fn groups(&self, state: &State) -> Vec<(usize, Vec<Member>)> {
        group_rows(
            state
                .claims
                .keys()
                .filter(|id| !state.risks.contains_key(*id))
                .map(|&id| (id, self.row(id))),
        )
    }
}

pub(super) fn group_rows<'a>(
    rows: impl IntoIterator<Item = (usize, &'a Row)>,
) -> Vec<(usize, Vec<Member>)> {
    let rows: BTreeMap<_, _> = rows.into_iter().collect();
    let mut groups = Vec::new();
    // Compare scopes only within one identity and predicate. A missing
    // qualifier cannot make a dated or conditional statement universal.
    let mut predicates = BTreeMap::<_, Vec<usize>>::new();
    for (&id, r) in &rows {
        predicates
            .entry((&r.concept, &r.relation))
            .or_default()
            .push(id);
    }
    let mut scopes = BTreeMap::<_, Vec<usize>>::new();
    for ids in predicates.into_values() {
        let first = rows[&ids[0]];
        let incomplete = ids.iter().any(|id| {
            let peer = rows[id];
            peer.period.is_empty() != first.period.is_empty()
                || peer.conditions.is_empty() != first.conditions.is_empty()
        });
        if incomplete {
            // Hold the whole predicate before subdivision, otherwise an
            // unqualified singleton can survive removal of a conflict pair.
            let members = ids[1..]
                .iter()
                .map(|&id| {
                    (
                        id,
                        Kind::Insufficient,
                        "部分资料未注明适用条件或时期，无法判断各段能否直接比较".into(),
                    )
                })
                .collect();
            groups.push((ids[0], members));
            continue;
        }
        for id in ids {
            let r = rows[&id];
            // Ordering a list of conditions differently cannot mask a conflict.
            let conditions = r.conditions.iter().collect::<BTreeSet<_>>();
            let exceptions = r.exceptions.iter().collect::<BTreeSet<_>>();
            scopes
                .entry((&r.concept, &r.relation, &r.period, conditions, exceptions))
                .or_default()
                .push(id);
        }
    }
    let mut safe = BTreeMap::<_, Vec<usize>>::new();
    for ids in scopes.values() {
        let first = rows[&ids[0]];
        if ids.iter().any(|&id| rows[&id].object != first.object) {
            // Include repeated assertions on both sides; never break a
            // tie by frequency or quarantine unrelated properties.
            let members = ids[1..]
                .iter()
                .map(|&id| {
                    (
                        id,
                        Kind::Conflict,
                        "同一概念、关系、条件和时期出现不同取值，所有相关原段待核".into(),
                    )
                })
                .collect();
            groups.push((ids[0], members));
        } else {
            safe.entry(&first.concept).or_default().extend(ids);
        }
    }
    for ids in safe.values_mut().filter(|v| v.len() > 1) {
        ids.sort_unstable();
        let root = rows[&ids[0]];
        let members = ids[1..]
            .iter()
            .map(|&id| {
                let (kind, reason) = role(root, rows[&id]);
                (id, kind, reason.into())
            })
            .collect();
        groups.push((ids[0], members));
    }
    groups.sort_by_key(|group| group.0);
    groups
}
