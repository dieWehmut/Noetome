use super::*;

const ANCHOR: &str = "语义锚点不足、详解过短、有疑点或反证";

pub(in crate::study_draft) fn alternatives(state: &State) -> BTreeMap<usize, String> {
    let count = state.input.candidates.len();
    let providers: Vec<_> = (1..=count).filter(|&id| provider(state, id)).collect();
    let mut result = BTreeMap::new();
    for id in (1..=count).filter(|&id| recipient(state, id)) {
        let mut details = BTreeSet::new();
        for &source in &providers {
            if !same_fact(state, id, source) {
                continue;
            }
            let detail = state.claims[&source].detail.clone();
            let mut claim = state.claims[&id].clone();
            claim.detail = detail.clone();
            if matches!(claim.assess(&state.input.candidates[id - 1]), Ok(None)) {
                details.insert(detail);
            }
        }
        if details.len() == 1 {
            result.insert(id, details.pop_first().expect("one detail"));
        }
    }
    result
}

fn recipient(state: &State, id: usize) -> bool {
    let Some(claim) = state.claims.get(&id) else {
        return false;
    };
    let item = &state.input.candidates[id - 1];
    recovery::eligible(state, id)
        && claim.verdict == Verdict::Ok
        && state.risks.get(&id).is_some_and(|risk| risk == ANCHOR)
        && claim.detail == item.text
        && chinese(&claim.detail) < 20
        && claim.refs.len() == item.evidence.len()
        && item.text.contains(claim.subject.as_str())
        && item.text.contains(claim.object.as_str())
}

fn provider(state: &State, id: usize) -> bool {
    let Some(claim) = state.claims.get(&id) else {
        return false;
    };
    let count = state.input.candidates.len();
    claim.verdict == Verdict::Ok
        && !state.risks.contains_key(&id)
        && !state.holds.contains(&id)
        && [id + count, id + 2 * count].iter().all(|key| {
            !state.claims.contains_key(key)
                && !state.risks.contains_key(key)
                && !state.holds.contains(key)
        })
}

fn same_fact(state: &State, recipient: usize, provider: usize) -> bool {
    let left = &state.input.candidates[recipient - 1];
    let right = &state.input.candidates[provider - 1];
    let left_claim = &state.claims[&recipient];
    let right_claim = &state.claims[&provider];
    left.text == right.text
        && left.kind == right.kind
        && left.measure == right.measure
        && left.conditions == right.conditions
        && left_claim.subject == right_claim.subject
        && left_claim.object == right_claim.object
}
