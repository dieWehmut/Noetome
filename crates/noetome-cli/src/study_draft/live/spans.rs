use super::super::import::Candidate;
use super::*;

const LIMIT: usize = 320;
const INVALID: &str = "证据行号无效，隔离待审";

pub(super) fn encode(rows: &mut Value) -> Result<()> {
    let rows = rows.as_array_mut().ok_or("核对行无效")?;
    for row in rows {
        let row = row.as_array_mut().ok_or("核对候选无效")?;
        check(row.len() == 7, "核对候选结构无效")?;
        let evidence = row[6].as_array_mut().ok_or("核对证据无效")?;
        let mut line = 0;
        for proof in evidence {
            let proof = proof.as_array_mut().ok_or("核对证据项无效")?;
            check(proof.len() == 2 && proof[0].is_string(), "核对证据项无效")?;
            let spans = {
                let quote = proof[1].as_str().ok_or("核对证据原文无效")?;
                let mut spans = Vec::new();
                for text in quote_spans(quote) {
                    line += 1;
                    spans.push(json!([line, text]));
                }
                spans
            };
            proof[1] = Value::Array(spans);
        }
    }
    Ok(())
}

pub(super) fn resolve(state: &State, reply: &mut Value, line_refs: bool) -> Result<usize> {
    let batch = state.batches.get(state.reviewed).ok_or("没有待核对批次")?;
    let items = reply["items"].as_array_mut().ok_or("核对列表无效")?;
    check(items.len() == batch.rows.len(), "核对列表不完整")?;
    let mut seen = BTreeSet::new();
    let mut invalid = 0;
    for pair in items.iter_mut() {
        let pair = pair.as_array_mut().ok_or("核对项无效")?;
        check(pair.len() == 2, "核对项无效")?;
        let id = usize::try_from(pair[0].as_u64().ok_or("核对编号无效")?)?;
        check(batch.includes(id) && seen.insert(id), "核对编号不符")?;
        let Some(claims) = pair[1].as_array_mut() else {
            continue;
        };
        let candidate = state.input.candidates.get(id - 1).ok_or("核对候选缺失")?;
        let lines = candidate_lines(candidate);
        let mut rejected = false;
        let mut bad = false;
        for claim in claims.iter_mut() {
            let Some(claim) = claim.as_array_mut() else {
                continue;
            };
            let Some(ok) = claim
                .first()
                .and_then(Value::as_str)
                .map(|value| value == "ok")
            else {
                continue;
            };
            if line_refs && !map_lines(claim, &lines, ok) {
                bad = true;
                rejected |= !ok;
                continue;
            }
            let refs = claim.get(5).and_then(refs);

            if ok {
                if claim
                    .get_mut(6)
                    .and_then(|slot| restore(slot, refs.as_ref(), candidate, &lines))
                    .is_none()
                {
                    bad = true;
                }
            } else {
                rejected = true;
                check(
                    !matches!(
                        claim.get(7).and_then(Value::as_str),
                        Some(INVALID | "模型主张结构或逐字证据不合格，隔离待审")
                    ),
                    "外部裁决不能冒充本地隔离原因",
                )?;
                if !claim.get_mut(6).is_some_and(non_ok) {
                    bad = true;
                }
            }
        }
        check(!(rejected && bad), "否决项证据行号不合法")?;
        if rejected {
            let typed: Vec<Claim> = serde_json::from_value(pair[1].clone())?;
            let mut unique = BTreeSet::new();
            check(
                (1..=3).contains(&typed.len())
                    && typed.iter().all(|claim| {
                        claim.assess(candidate).is_ok()
                            && serde_json::to_vec(claim).is_ok_and(|bytes| unique.insert(bytes))
                    }),
                "不得丢失否决项",
            )?;
        }
        if bad {
            pair[1] = invalid_candidate();
            invalid += 1;
        }
    }
    check(invalid < items.len(), "整批证据行号无效")?;
    Ok(invalid)
}

struct Line<'a> {
    evidence: usize,
    text: &'a str,
}

fn quote_spans(quote: &str) -> Vec<&str> {
    let mut spans = Vec::new();
    for line in quote.split_inclusive('\n') {
        let mut rest = line;
        while !rest.is_empty() {
            let mut end = rest.len().min(LIMIT);
            while !rest.is_char_boundary(end) {
                end -= 1;
            }
            spans.push(&rest[..end]);
            rest = &rest[end..];
        }
    }
    spans
}

fn candidate_lines(candidate: &Candidate) -> Vec<Line<'_>> {
    let mut lines = Vec::new();
    for (index, proof) in candidate.evidence.iter().enumerate() {
        for text in quote_spans(&proof.quote) {
            lines.push(Line {
                evidence: index + 1,
                text,
            });
        }
    }
    lines
}

// V4 has a single numbering system on the wire. A selection can include
// multiple lines of the same evidence; the projection keeps the evidence once.
fn map_lines(claim: &mut [Value], lines: &[Line<'_>], ok: bool) -> bool {
    let Some(numbers) = claim.get(5).and_then(Value::as_array) else {
        return false;
    };
    if ok && claim.get(6).is_none_or(|key| !numbers.contains(key)) {
        return false;
    }
    let mut seen = BTreeSet::new();
    let mut evidence = BTreeSet::new();
    for number in numbers {
        let Some(index) = number
            .as_u64()
            .and_then(|id| usize::try_from(id).ok())
            .and_then(|id| id.checked_sub(1))
        else {
            return false;
        };
        let Some(line) = lines.get(index) else {
            return false;
        };
        if !seen.insert(index) {
            return false;
        }
        evidence.insert(line.evidence);
    }
    claim[5] = json!(evidence);
    true
}

fn refs(value: &Value) -> Option<BTreeSet<usize>> {
    value
        .as_array()?
        .iter()
        .map(|value| usize::try_from(value.as_u64()?).ok())
        .collect()
}

fn restore(
    slot: &mut Value,
    refs: Option<&BTreeSet<usize>>,
    candidate: &Candidate,
    lines: &[Line<'_>],
) -> Option<()> {
    let number = usize::try_from(slot.as_u64()?).ok()?;
    let line = lines.get(number.checked_sub(1)?)?;
    if !refs?.contains(&line.evidence)
        || candidate.evidence.get(line.evidence - 1)?.relation != "supports"
    {
        return None;
    }
    let trimmed = line.text.trim();
    if trimmed.chars().count() < 8
        || trimmed
            .chars()
            .filter(|letter| letter.is_alphanumeric())
            .count()
            < 4
    {
        return None;
    }
    *slot = json!(line.text);
    Some(())
}

fn non_ok(slot: &mut Value) -> bool {
    if slot.as_u64() == Some(0) || slot.as_str() == Some("") {
        *slot = json!("");
        true
    } else {
        false
    }
}

fn invalid_candidate() -> Value {
    json!([["weak", "", "", "", "", [], "", INVALID]])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve(state: &State, reply: &mut Value) -> Result<usize> {
        super::resolve(state, reply, false)
    }
    use crate::study_draft::import::{Evidence, Snapshot};
    use crate::study_draft::{Batch, State};

    fn candidate(evidence: &[(&str, &str)]) -> Candidate {
        Candidate {
            run: String::new(),
            page: 1,
            page_sha: String::new(),
            unit: String::new(),
            request: String::new(),
            ordinal: 1,
            atom: String::new(),
            concept: String::new(),
            name: "概念".into(),
            text: "原主张".into(),
            kind: String::new(),
            conditions: Vec::new(),
            measure: Value::Null,
            evidence: evidence
                .iter()
                .map(|(relation, quote)| Evidence {
                    id: String::new(),
                    start: 0,
                    end: 0,
                    quote: (*quote).into(),
                    relation: (*relation).into(),
                })
                .collect(),
        }
    }

    fn encoded_rows(candidates: &[Candidate]) -> Value {
        Value::Array(
            candidates
                .iter()
                .enumerate()
                .map(|(index, item)| {
                    json!([
                        index + 1,
                        item.page,
                        item.name,
                        item.text,
                        item.conditions,
                        item.measure,
                        item.evidence
                            .iter()
                            .map(|proof| json!([proof.relation, proof.quote]))
                            .collect::<Vec<_>>()
                    ])
                })
                .collect(),
        )
    }

    fn state(candidates: Vec<Candidate>) -> State {
        let rows = encoded_rows(&candidates).as_array().unwrap().clone();
        State {
            chapter: None,
            input: Snapshot {
                candidates,
                ..Default::default()
            },
            job: "job".into(),
            head: "head".into(),
            revision: 0,
            batches: vec![Batch {
                start: 0,
                rows,
                supplement: false,
            }],
            reviewed: 0,
            support: Default::default(),
            sections: None,
            edition: None,
            reading: BTreeSet::new(),
            claims: Default::default(),
            risks: Default::default(),
            coordination: None,
            previous: Vec::new(),
            roots: Default::default(),
            holds: Default::default(),
            plan: None,
        }
    }

    fn replies(items: &[(usize, Vec<Value>)]) -> Value {
        json!({ "items": items })
    }

    fn claim(verdict: &str, refs: Value, excerpt: Value) -> Value {
        json!([
            verdict,
            "对象",
            "关系",
            "宾语",
            "面向学生的中文详解内容",
            refs,
            excerpt,
            if verdict == "ok" { "" } else { "明确疑点" }
        ])
    }

    fn joined(spans: &Value) -> String {
        spans
            .as_array()
            .unwrap()
            .iter()
            .map(|span| span[1].as_str().unwrap())
            .collect()
    }

    fn numbers(spans: &Value) -> Vec<u64> {
        spans
            .as_array()
            .unwrap()
            .iter()
            .map(|span| span[0].as_u64().unwrap())
            .collect()
    }

    #[test]
    fn encode_keeps_lines_and_restarts_per_candidate() {
        let first = "第一行\nsecond line\n";
        let second = "third line";
        let candidates = vec![
            candidate(&[("supports", first), ("contradicts", second)]),
            candidate(&[("supports", second)]),
        ];
        let mut rows = encoded_rows(&candidates);
        encode(&mut rows).unwrap();

        assert_eq!(numbers(&rows[0][6][0][1]), [1, 2]);
        assert_eq!(numbers(&rows[0][6][1][1]), [3]);
        assert_eq!(
            joined(&rows[0][6][0][1]) + &joined(&rows[0][6][1][1]),
            format!("{first}{second}")
        );
        assert_eq!(numbers(&rows[1][6][0][1]), [1]);
        assert_eq!(joined(&rows[1][6][0][1]), second);
    }

    #[test]
    fn encode_splits_overlong_utf8_without_loss() {
        let long = "界".repeat(200);
        let quote = format!("{long}\n尾行\n");
        let candidates = vec![candidate(&[("supports", &quote)])];
        let mut rows = encoded_rows(&candidates);
        encode(&mut rows).unwrap();

        let spans = &rows[0][6][0][1];
        assert!(spans.as_array().unwrap().iter().all(|span| {
            let text = span[1].as_str().unwrap();
            text.len() <= LIMIT && !text.contains('\u{fffd}')
        }));
        assert_eq!(joined(spans), quote);
    }

    #[test]
    fn resolve_restores_exact_line_from_referenced_support() {
        let quote = "First supporting line\nSecond supporting line\n";
        let state = state(vec![
            candidate(&[("supports", quote)]),
            candidate(&[("supports", "Another support line\n")]),
        ]);
        let mut reply = replies(&[
            (1, vec![claim("ok", json!([1]), json!(2))]),
            (2, vec![claim("ok", json!([1]), json!(1))]),
        ]);
        resolve(&state, &mut reply).unwrap();

        assert_eq!(
            reply["items"][0][1][0][6],
            json!("Second supporting line\n")
        );
        assert_eq!(reply["items"][1][1][0][6], json!("Another support line\n"));
    }

    #[test]
    fn resolve_isolates_wrong_or_non_support_refs() {
        let state = state(vec![
            candidate(&[
                ("supports", "First support line\n"),
                ("supports", "Second support line\n"),
            ]),
            candidate(&[
                ("supports", "First support line\n"),
                ("contradicts", "Contradicting line here\n"),
            ]),
            candidate(&[("supports", "A good supporting line\n")]),
        ]);
        let mut reply = replies(&[
            (1, vec![claim("ok", json!([2]), json!(1))]),
            (2, vec![claim("ok", json!([2]), json!(2))]),
            (3, vec![claim("ok", json!([1]), json!(1))]),
        ]);
        resolve(&state, &mut reply).unwrap();

        for index in 0..2 {
            assert_eq!(
                reply["items"][index][1],
                json!([["weak", "", "", "", "", [], "", INVALID]])
            );
        }
        assert_eq!(
            reply["items"][2][1][0][6],
            json!("A good supporting line\n")
        );
    }

    #[test]
    fn encode_keeps_empty_lines_and_resolve_rejects_blank() {
        let quote = "first line\n\nlast line\n";
        let mut rows = encoded_rows(&[candidate(&[("supports", quote)])]);
        encode(&mut rows).unwrap();
        assert_eq!(numbers(&rows[0][6][0][1]), [1, 2, 3]);
        assert_eq!(rows[0][6][0][1][1][1], json!("\n"));
        assert_eq!(joined(&rows[0][6][0][1]), quote);

        let state = state(vec![
            candidate(&[("supports", quote)]),
            candidate(&[("supports", "valid backup line\n")]),
        ]);
        let mut reply = replies(&[
            (1, vec![claim("ok", json!([1]), json!(2))]),
            (2, vec![claim("ok", json!([1]), json!(1))]),
        ]);
        resolve(&state, &mut reply).unwrap();
        assert_eq!(reply["items"][0][1][0][7], json!(INVALID));
    }

    #[test]
    fn resolve_accepts_only_zero_or_empty_for_rejections() {
        let state = state(vec![candidate(&[("supports", "A support line here\n")])]);
        let mut reply = replies(&[(
            1,
            vec![
                claim("weak", json!([]), json!(0)),
                claim("unrelated", json!([]), json!("")),
            ],
        )]);
        resolve(&state, &mut reply).unwrap();
        assert_eq!(reply["items"][0][1][0][6], json!(""));
        assert_eq!(reply["items"][0][1][1][6], json!(""));
    }

    #[test]
    fn resolve_isolates_string_evidence_for_ok() {
        let state = state(vec![
            candidate(&[("supports", "A support line here\n")]),
            candidate(&[("supports", "Another support line\n")]),
        ]);
        let mut reply = replies(&[
            (
                1,
                vec![claim("ok", json!([1]), json!("A support line here"))],
            ),
            (2, vec![claim("ok", json!([1]), json!(1))]),
        ]);
        resolve(&state, &mut reply).unwrap();
        assert_eq!(
            reply["items"][0][1],
            json!([["weak", "", "", "", "", [], "", INVALID]])
        );
    }

    #[test]
    fn resolve_keeps_other_rejections_while_isolating_invalid() {
        let state = state(vec![
            candidate(&[("supports", "A support line here\n")]),
            candidate(&[("supports", "Another support line\n")]),
        ]);
        let mut reply = replies(&[
            (
                1,
                vec![claim("ok", json!([1]), json!("A support line here"))],
            ),
            (2, vec![claim("weak", json!([]), json!(0))]),
        ]);
        resolve(&state, &mut reply).unwrap();
        assert_eq!(
            reply["items"][0][1],
            json!([["weak", "", "", "", "", [], "", INVALID]])
        );
        assert_eq!(reply["items"][1][1][0][0], json!("weak"));
        assert_eq!(reply["items"][1][1][0][6], json!(""));
        assert_eq!(reply["items"][1][1][0][7], json!("明确疑点"));
    }

    #[test]
    fn resolve_rejects_invalid_rejections_and_all_invalid_batches() {
        let rejected = state(vec![candidate(&[("supports", "A support line here\n")])]);
        let mut reply = replies(&[(1, vec![claim("weak", json!([1]), json!(1))])]);
        assert!(resolve(&rejected, &mut reply).is_err());
        let mut reply = replies(&[(
            1,
            vec![claim("weak", json!([1]), json!("A support line here"))],
        )]);
        assert!(resolve(&rejected, &mut reply).is_err());

        let mixed = state(vec![candidate(&[("supports", "A support line here\n")])]);
        let mut reply = replies(&[(
            1,
            vec![
                claim("ok", json!([1]), json!(0)),
                claim("weak", json!([]), json!(0)),
            ],
        )]);
        assert!(resolve(&mixed, &mut reply).is_err());

        let invalid = state(vec![
            candidate(&[("supports", "A support line here\n")]),
            candidate(&[("supports", "Another support line\n")]),
        ]);
        let mut reply = replies(&[
            (
                1,
                vec![claim("ok", json!([1]), json!("A support line here"))],
            ),
            (2, vec![claim("ok", json!([1]), json!(99))]),
        ]);
        assert!(resolve(&invalid, &mut reply).is_err());
    }

    #[test]
    fn resolve_rejects_candidate_number_mismatch() {
        let state = state(vec![candidate(&[("supports", "A support line here\n")])]);
        let mut reply = replies(&[(2, vec![claim("ok", json!([1]), json!(1))])]);
        assert!(resolve(&state, &mut reply).is_err());
    }

    #[test]
    fn resolve_accepts_sparse_batch_numbers() {
        let mut state = state(vec![
            candidate(&[("supports", "First support line\n")]),
            candidate(&[("supports", "Second support line\n")]),
            candidate(&[("supports", "Third supporting line\n")]),
        ]);
        state.batches[0].rows = vec![
            state.batches[0].rows[0].clone(),
            state.batches[0].rows[2].clone(),
        ];
        let mut reply = replies(&[
            (1, vec![claim("ok", json!([1]), json!(1))]),
            (3, vec![claim("ok", json!([1]), json!(1))]),
        ]);
        resolve(&state, &mut reply).unwrap();
        assert_eq!(reply["items"][0][1][0][6], json!("First support line\n"));
        assert_eq!(reply["items"][1][1][0][6], json!("Third supporting line\n"));
    }

    #[test]
    fn v4_maps_three_lines_to_two_original_sources_and_requires_the_key_line() {
        let fixture = state(vec![candidate(&[
            ("supports", "First support line.\nSecond support line."),
            ("supports", "Third support line."),
        ])]);
        let mut valid = replies(&[(1, vec![claim("ok", json!([1, 2, 3]), json!(2))])]);
        assert_eq!(super::resolve(&fixture, &mut valid, true).unwrap(), 0);
        assert_eq!(valid["items"][0][1][0][5], json!([1, 2]));
        assert_eq!(valid["items"][0][1][0][6], "Second support line.");
        for bad in [
            json!([1, 3]),
            json!([2, 2]),
            json!([2, 4]),
            json!([0, 2]),
            json!([2, "1"]),
        ] {
            let mut invalid = replies(&[(1, vec![claim("ok", bad, json!(2))])]);
            assert!(super::resolve(&fixture, &mut invalid, true).is_err());
        }
    }
}
