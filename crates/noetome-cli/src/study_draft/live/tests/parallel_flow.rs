use super::*;

const TEXT: &str = "甲类属于样例类别。";
const DETAIL: &str = "甲类属于样例类别，这是一条用于说明分类关系的合格解释。";
const NEW: &str = "甲类属于样例类别，这条措辞清楚说明该示例中的分类关系并保持原意。";
const Q1: &str =
    "Class A belongs to the example category.\nThe statement places Class A in that category.";
const Q2: &str = "Members of group A are examples of the category.\nGroup A is classified in the example category.";

fn fixture() -> Fixture {
    Fixture::custom(|input| {
        input.candidates.truncate(2);
        let template = input.candidates[0].evidence[0].clone();
        let proof = |id: &str, start: usize, quote: &str| {
            let mut proof = template.clone();
            proof.id = id.into();
            proof.start = start;
            proof.quote = quote.into();
            proof.end = start + quote.len();
            proof
        };
        let facts = [
            ("甲类完整定义", "a1", 0, Q1),
            ("甲类简称定义", "b1", 256, Q2),
        ];
        for (index, (name, id, start, quote)) in facts.into_iter().enumerate() {
            let item = &mut input.candidates[index];
            item.name = name.into();
            item.concept = "甲类".into();
            item.text = TEXT.into();
            item.evidence = vec![proof(id, start, quote)];
        }
    })
}

fn proposed(input: Value, details: &[&str]) -> TransportResult {
    let mut reply = review(&input);
    let items = reply["items"].as_array_mut().unwrap();
    for (pair, detail) in items.iter_mut().zip(details) {
        pair[1][0] = json!(["ok", "甲类", "属于", "样例类别", *detail, [1, 2], 1, ""]);
    }
    transport(chat(&reply.to_string()))
}

fn supplement(fixture: &Fixture) -> Value {
    fixture
        .drive(1, false, |input| {
            assert_eq!(input["rows"].as_array().unwrap().len(), 1);
            assert_eq!(input["rows"][0][0], json!(2));
            proposed(input, &[NEW])
        })
        .unwrap()
}

fn check_support(fixture: &Fixture, reject: Option<&str>) -> Value {
    fixture
        .drive(1, false, |input| {
            assert_eq!(input["rows"][0][4], json!(DETAIL));
            assert_eq!(input["rows"][1][4], json!(NEW));
            assert_eq!(input["rows"][0][5], json!([Q1]));
            assert_eq!(input["rows"][1][5], json!([Q2]));
            let reason = reject.unwrap_or("");
            let reply = json!({"ticket": input["ticket"], "checks": [[1, ""], [2, reason]]});
            transport(chat(&reply.to_string()))
        })
        .unwrap()
}

#[test]
fn supplement_changes_only_detail_and_support_uses_each_own_evidence() {
    let fixture = fixture();
    let initial = fixture
        .drive(1, false, |input| proposed(input, &[DETAIL, TEXT]))
        .unwrap();
    assert_eq!(initial["isolated"], 1);
    assert_eq!(initial["supplement"], true);
    assert!(fixture.audit().unwrap().state.risks[&2].contains("语义锚点"));
    let report = supplement(&fixture);
    assert_eq!(report["supplement"], false);
    assert_eq!(report["support_review"]["total"], 1);
    let after = fixture.audit().unwrap().state;
    assert_eq!(after.claims[&2].detail, NEW);
    assert_eq!(after.claims[&2].refs, vec![1]);
    assert_eq!(after.claims[&1].detail, DETAIL);
    let report = check_support(&fixture, None);
    assert_eq!(report["support_review"]["completed"], 1);
    assert_eq!(report["isolated"], 0);
    let replay = fixture.audit().unwrap().state;
    assert_eq!(replay.head, report["head"].as_str().unwrap());
    assert!(replay.roots.is_empty());
    let mut state = replay;
    let group = json!({"ticket":"demo","groups":[[1,[[2,"duplicate","完整原主张与限定一致"]]]]});
    state
        .coordinate(serde_json::from_value(group).unwrap(), "demo")
        .unwrap();
    assert_eq!(state.roots[&1][0].0, 2);
}

#[test]
fn semantic_support_rejection_does_not_escalate_or_lose_its_reason() {
    let fixture = fixture();
    fixture
        .drive(1, false, |input| proposed(input, &[DETAIL, TEXT]))
        .unwrap();
    supplement(&fixture);
    let reason = "原文只说明类别名称，没有说明所属关系";
    let report = check_support(&fixture, Some(reason));
    assert_eq!(report["support_review"]["completed"], 1);
    assert_eq!(report["supplement"], false);
    let state = fixture.audit().unwrap().state;
    assert_eq!(state.risks[&2], format!("解释与证据复核未通过：{reason}"));
    assert_eq!(state.claims[&2].detail, NEW);
    assert_eq!(state.batches.len(), 2);
    assert_ne!(state.apply_action(), review::SUPPLEMENT);
    let replay = fixture.audit().unwrap().state;
    assert_eq!(replay.head, state.head);
    assert_eq!(replay.risks.get(&2), state.risks.get(&2));
}

#[test]
fn unresolved_short_wording_requires_review_on_the_receiving_evidence() {
    for rejected in [false, true] {
        let fixture = fixture();
        fixture
            .drive(1, false, |q| proposed(q, &[DETAIL, TEXT]))
            .unwrap();
        fixture.drive(1, false, |q| proposed(q, &[TEXT])).unwrap();
        let before = fixture.audit().unwrap().state;
        assert_eq!(before.apply_action(), support::ALTERNATES);
        assert!(before.risks.contains_key(&2));
        let reason = if rejected {
            "原文没有说明所属关系"
        } else {
            ""
        };
        fixture
            .drive(1, false, |q| {
                assert_eq!(q["rows"][1][4], DETAIL);
                assert_eq!(q["rows"][1][5], json!([Q2]));
                let reply = json!({"ticket":q["ticket"],"checks":[[2,reason],[1,""]]});
                transport(chat(&reply.to_string()))
            })
            .unwrap();
        let state = fixture.audit().unwrap().state;
        assert_eq!(state.head, store::open(&fixture.work).unwrap().head);
        assert_eq!(state.claims[&2].excerpt, before.claims[&2].excerpt);
        assert!(state.coordination.is_none());
        if rejected {
            assert!(state.risks[&2].contains(reason));
            assert!(state.risks[&2].contains(&before.risks[&2]));
            assert_eq!(state.claims[&2].detail, TEXT);
        } else {
            assert!(!state.risks.contains_key(&2));
            assert_eq!(state.claims[&2].detail, DETAIL);
        }
    }
}
