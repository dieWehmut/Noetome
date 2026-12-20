use super::super::import::Candidate;
use super::*;

const MODEL_FAILURE: &str = "模型主张结构或逐字证据不合格，隔离待审";
const LINE_FAILURE: &str = "证据行号无效，隔离待审";
const ANCHOR: &str = "语义锚点不足、详解过短、有疑点或反证";
const UNCOVERED: &str = "未核对全部原证据";

pub(super) fn eligible(state: &State, id: usize) -> bool {
    let total = state.input.candidates.len();
    let Some(item) = id
        .checked_sub(1)
        .and_then(|n| state.input.candidates.get(n))
    else {
        return false;
    };
    let (Some(claim), Some(reason)) = (state.claims.get(&id), state.risks.get(&id)) else {
        return false;
    };
    // Replacing one part of a split claim could orphan a sibling.
    if state.holds.contains(&id)
        || [id + total, id + total * 2].iter().any(|key| {
            state.claims.contains_key(key)
                || state.risks.contains_key(key)
                || state.holds.contains(key)
        })
    {
        return false;
    }
    recoverable(item, claim, reason)
}

fn recoverable(item: &Candidate, claim: &Claim, reason: &str) -> bool {
    candidate_safe(item)
        && match claim.verdict {
            Verdict::Weak => normalized_weak(claim, reason),
            Verdict::Ok => isolated_ok(item, claim, reason),
            _ => false,
        }
}

fn candidate_safe(item: &Candidate) -> bool {
    item.measure.is_null()
        && !item.evidence.is_empty()
        && item
            .evidence
            .iter()
            .all(|proof| proof.relation == "supports" && text_safe(&proof.quote))
        && text_safe(&item.name)
        && text_safe(&item.text)
        && item.conditions.iter().all(|condition| text_safe(condition))
}

fn text_safe(value: &str) -> bool {
    super::science_risk(value).is_none() && !locates_visual(value)
}

fn locates_visual(value: &str) -> bool {
    const ENGLISH: &[&str] = &[
        "figure", "figures", "table", "tables", "chart", "charts", "diagram", "diagrams",
        "formula", "formulas", "formulae",
    ];
    const PHRASES: &[&str] = &[
        "as shown",
        "shown above",
        "shown below",
        "shown on the right",
        "shown on the left",
        "right panel",
        "left panel",
        "top panel",
        "bottom panel",
    ];
    const CHINESE: &[&str] = &[
        "所示", "如图", "图中", "图示", "见图", "图注", "图例", "图表", "附图", "插图", "原图",
        "看图", "读图", "右图", "左图", "上图", "下图", "上表", "下表", "如表", "表格", "表中",
        "表内",
    ];

    let lower = value.to_ascii_lowercase();
    value
        .split(|letter: char| !letter.is_ascii_alphabetic())
        .any(|word| ENGLISH.iter().any(|term| word.eq_ignore_ascii_case(term)))
        || PHRASES.iter().any(|phrase| lower.contains(phrase))
        || CHINESE.iter().any(|term| value.contains(term))
}

// The projection stores historical reasons verbatim. Only recognized technical
// failures qualify, and a single additional review can never erase the receipt.
fn normalized_weak(claim: &Claim, reason: &str) -> bool {
    if !matches!(claim.doubt.as_str(), MODEL_FAILURE | LINE_FAILURE)
        || claim.wording().iter().any(|field| !field.is_empty())
        || !claim.refs.is_empty()
        || !claim.excerpt.is_empty()
    {
        return false;
    }
    let cause = reason
        .strip_suffix(&format!("；{UNCOVERED}"))
        .unwrap_or(reason);
    cause
        .strip_prefix("\"weak\"：")
        .or_else(|| cause.strip_prefix("weak："))
        == Some(claim.doubt.as_str())
}

fn isolated_ok(item: &Candidate, claim: &Claim, reason: &str) -> bool {
    if !claim.doubt.is_empty()
        || claim.commentary()
        || !text_safe(&claim.excerpt)
        || claim.wording().iter().any(|field| !text_safe(field))
    {
        return false;
    }
    // assess validates citation bounds, uniqueness and the verbatim excerpt.
    let gap = claim.refs.len() != item.evidence.len();
    match claim.assess(item) {
        Ok(Some(cause)) if cause == ANCHOR && gap => {
            reason == format!("{ANCHOR}；{UNCOVERED}") || reason == format!("{UNCOVERED}；{ANCHOR}")
        }
        Ok(Some(cause)) => cause == ANCHOR && reason == ANCHOR,
        Ok(None) => gap && reason == UNCOVERED,
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::study_draft::import::Evidence;

    fn proof(quote: &str) -> Evidence {
        Evidence {
            id: "e1".into(),
            start: 0,
            end: quote.len(),
            quote: quote.into(),
            relation: "supports".into(),
        }
    }

    fn safe_item() -> Candidate {
        Candidate {
            run: "run".into(),
            page: 1,
            page_sha: "sha".into(),
            unit: "unit".into(),
            request: "request".into(),
            ordinal: 1,
            atom: "atom".into(),
            concept: "concept".into(),
            name: "水溶解食盐".into(),
            text: "水分子能溶解食盐并形成均匀溶液。".into(),
            kind: "fact".into(),
            conditions: Vec::new(),
            measure: serde_json::Value::Null,
            evidence: vec![proof("水分子能溶解食盐并形成均匀溶液。")],
        }
    }

    fn weak_claim(doubt: &str) -> Claim {
        Claim {
            verdict: Verdict::Weak,
            subject: String::new(),
            relation: String::new(),
            object: String::new(),
            detail: String::new(),
            refs: Vec::new(),
            excerpt: String::new(),
            doubt: doubt.into(),
        }
    }

    fn weak_reason(doubt: &str) -> String {
        format!("\"weak\"：{doubt}；{UNCOVERED}")
    }

    fn ok_claim() -> Claim {
        Claim {
            verdict: Verdict::Ok,
            subject: "水分子".into(),
            relation: "溶解".into(),
            object: "食盐".into(),
            detail: "水分子能溶解食盐并形成均匀溶液，这是常见物理过程。".into(),
            refs: vec![1],
            excerpt: "水分子能溶解食盐并形成均匀溶液".into(),
            doubt: String::new(),
        }
    }

    fn normalized_state() -> State {
        let mut input = Snapshot::default();
        input.candidates = vec![safe_item(); 3];
        let mut claims = BTreeMap::new();
        claims.insert(1, weak_claim(MODEL_FAILURE));
        let mut risks = BTreeMap::new();
        risks.insert(1, weak_reason(MODEL_FAILURE));
        State {
            chapter: None,
            input,
            job: String::new(),
            head: String::new(),
            revision: 0,
            batches: Vec::new(),
            reviewed: 0,
            support: Default::default(),
            sections: None,
            edition: None,
            reading: Default::default(),

            claims,
            risks,
            coordination: None,
            previous: Vec::new(),
            roots: Default::default(),
            holds: Default::default(),
            plan: None,
        }
    }

    #[test]
    fn weak_normalization_requires_exact_doubt_and_empty_fields() {
        let item = safe_item();
        let claim = weak_claim(MODEL_FAILURE);
        assert!(recoverable(&item, &claim, &weak_reason(MODEL_FAILURE)));
        assert!(recoverable(
            &item,
            &weak_claim(LINE_FAILURE),
            &weak_reason(LINE_FAILURE)
        ));
        assert!(recoverable(
            &item,
            &claim,
            &format!("weak：{MODEL_FAILURE}")
        ));
        assert!(!recoverable(
            &item,
            &weak_claim("模型主张结构或逐字证据不合格"),
            &weak_reason("模型主张结构或逐字证据不合格")
        ));

        let mut extra = claim.clone();
        extra.subject = "水分子".into();
        assert!(!recoverable(&item, &extra, &weak_reason(MODEL_FAILURE)));
        let mut refs = claim.clone();
        refs.refs = vec![1];
        assert!(!recoverable(&item, &refs, &weak_reason(MODEL_FAILURE)));
        assert!(!recoverable(
            &item,
            &claim,
            &format!("{}；{ANCHOR}", weak_reason(MODEL_FAILURE))
        ));
    }

    #[test]
    fn ok_is_allowed_only_for_anchor_or_coverage_gap() {
        let item = safe_item();
        let claim = ok_claim();
        assert!(!recoverable(&item, &claim, UNCOVERED));

        let mut anchored = claim.clone();
        anchored.detail = "水分子与食盐相关。".into();
        assert!(recoverable(&item, &anchored, ANCHOR));

        let mut gap_item = safe_item();
        gap_item.evidence.push(proof("溶解后的食盐溶液保持澄清。"));
        assert!(recoverable(&gap_item, &claim, UNCOVERED));
        assert!(recoverable(
            &gap_item,
            &anchored,
            &format!("{UNCOVERED}；{ANCHOR}")
        ));
        assert!(!recoverable(&gap_item, &anchored, ANCHOR));
        assert!(!recoverable(&gap_item, &claim, ANCHOR));

        let mut doubt = claim.clone();
        doubt.doubt = "有疑点".into();
        assert!(!recoverable(&gap_item, &doubt, UNCOVERED));
        let mut meta = claim.clone();
        meta.detail = "对象为水分子，能溶解食盐并形成均匀溶液，这是常见物理过程。".into();
        assert!(!recoverable(&gap_item, &meta, UNCOVERED));
        let mut number = claim.clone();
        number.detail = "水分子能溶解食盐并形成均匀溶液，重复100次，这是常见物理过程。".into();
        assert!(!recoverable(&gap_item, &number, UNCOVERED));
        assert!(!recoverable(&item, &anchored, ""));
        assert!(!recoverable(
            &item,
            &anchored,
            &format!("{ANCHOR}；其他原因")
        ));
    }

    #[test]
    fn candidate_boundaries_reject_measure_relations_and_visual_or_numeric_evidence() {
        let claim = weak_claim(MODEL_FAILURE);
        let reason = weak_reason(MODEL_FAILURE);
        let base = safe_item();
        assert!(recoverable(&base, &claim, &reason));

        let mut empty = base.clone();
        empty.evidence.clear();
        assert!(!recoverable(&empty, &claim, &reason));
        let mut refutes = base.clone();
        refutes.evidence[0].relation = "refutes".into();
        assert!(!recoverable(&refutes, &claim, &reason));
        let mut measured = base.clone();
        measured.measure = serde_json::json!({"unit": "g"});
        assert!(!recoverable(&measured, &claim, &reason));

        let mut named = base.clone();
        named.name = "FIGURE".into();
        assert!(!recoverable(&named, &claim, &reason));
        let mut table = base.clone();
        table.text = "See TaBlE with the result".into();
        assert!(!recoverable(&table, &claim, &reason));
        let mut condition = base.clone();
        condition.conditions = vec!["右侧所示".into()];
        assert!(!recoverable(&condition, &claim, &reason));
        let mut visual = base.clone();
        visual.evidence[0].quote = "如图，水分子能溶解食盐并形成均匀溶液。".into();
        assert!(!recoverable(&visual, &claim, &reason));
        let mut formula = base.clone();
        formula.evidence[0].quote = "The formula describes the solution.".into();
        assert!(!recoverable(&formula, &claim, &reason));
        let mut charge = base.clone();
        charge.evidence[0].quote = "The ion carries H+ charge.".into();
        assert!(!recoverable(&charge, &claim, &reason));
        let mut numeric = base.clone();
        numeric.evidence[0].quote = "水分子溶解食盐的比例为100%。".into();
        assert!(!recoverable(&numeric, &claim, &reason));

        let mut boundaries = base.clone();
        boundaries.name = "Configured suitable result".into();
        boundaries.text = "configure suitable settings".into();
        assert!(recoverable(&boundaries, &claim, &reason));
    }

    #[test]
    fn state_requires_one_unheld_unconfirmed_slot() {
        let mut state = normalized_state();
        assert!(eligible(&state, 1));
        assert!(!eligible(&state, 0));
        assert!(!eligible(&state, 4));

        state.holds.insert(1);
        assert!(!eligible(&state, 1));
        let mut state = normalized_state();
        state.holds.insert(7);
        assert!(!eligible(&state, 1));

        let mut state = normalized_state();
        state.claims.remove(&1);
        assert!(!eligible(&state, 1));
        let mut state = normalized_state();
        state.risks.remove(&1);
        assert!(!eligible(&state, 1));

        let mut state = normalized_state();
        state.claims.insert(4, weak_claim(MODEL_FAILURE));
        assert!(!eligible(&state, 1));
        let mut state = normalized_state();
        state.risks.insert(7, weak_reason(MODEL_FAILURE));
        assert!(!eligible(&state, 1));
    }
}
