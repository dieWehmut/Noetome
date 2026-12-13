use super::*;

fn numbered_fixture() -> Fixture {
    Fixture::custom(|input| {
        let proof = &mut input.candidates[0].evidence[0];
        proof.quote = "Moonlight comes from sunlight.\nThe moon reflects light.".into();
        proof.end = proof.quote.len();
    })
}

fn numbered(input: Value) -> TransportResult {
    let mut result = review(&input);
    for row in result["items"].as_array_mut().unwrap() {
        row[1][0][6] = json!(1);
    }
    transport(chat(&result.to_string()))
}

#[test]
fn legitimate_location_and_first_pass_cannot_bypass_second_semantic_decision() {
    let fixture = numbered_fixture();
    let initial = fixture.drive(1, false, numbered).unwrap();
    assert_eq!(initial["support_review"]["total"], 1);
    assert_eq!(initial["isolated"], 0);
    let mut calls = 0;
    let report = fixture.drive(3, false, |input| {
        calls += 1;
        assert!(input["rows"][0][5][0].as_str().unwrap().contains("Moonlight"));
        let reply = json!({"ticket":input["ticket"],"checks":[[3,""],[1,"原文在谈月光，与分类无关"],[2,""]]});
        transport(chat(&reply.to_string()))
    }).unwrap();
    assert_eq!(calls, 1);
    assert_eq!(report["isolated"], 1);
    assert_eq!(report["support_review"]["completed"], 1);
    assert_eq!(report["budget"]["calls"], 2);
    let state = fixture.audit().unwrap().state;
    assert_eq!(state.index(false).len(), 2);
    assert!(state.risks[&1].contains("月光"));
    assert_eq!(state.head, store::open(&fixture.work).unwrap().head);
    fixture
        .drive(1, false, |input| {
            assert_eq!(input["rows"].as_array().unwrap().len(), 2);
            assert!(
                input["rows"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|row| row[0] != 1)
            );
            transport(chat(
                &json!({"ticket":input["ticket"],"groups":[]}).to_string(),
            ))
        })
        .unwrap();
    fixture
        .drive(1, false, |input| {
            transport(chat(
                &json!({"ticket":input["ticket"],"topics":[[2,[2,3],[]]]}).to_string(),
            ))
        })
        .unwrap();
    let out = fixture.root.join("isolated");
    export(&fixture.work, &out).unwrap();
    let lesson = vault::topic(&fixture.audit().unwrap().state, 2);
    assert!(
        !fs::read_to_string(out.join(format!("{lesson}.md")))
            .unwrap()
            .contains("甲类")
    );
    assert!(
        fs::read_to_string(out.join("风险清单.md"))
            .unwrap()
            .contains("月光")
    );
}

#[test]
fn second_pass_checks_exact_ids_and_does_not_retry_or_accept_incomplete_receipts() {
    let fixture = numbered_fixture();
    let report = fixture.drive(1, false, numbered).unwrap();
    let head = report["head"].clone();
    for (attempt, bad) in [
        json!([[1, ""], [2, ""]]),
        json!([[1, ""], [2, ""], [2, ""]]),
        json!([[1, ""], [2, ""], [4, ""]]),
        json!([[1, "?"], [2, ""], [3, ""]]),
    ]
    .into_iter()
    .enumerate()
    {
        let mut calls = 0;
        assert!(
            fixture
                .drive(3, attempt > 0, |input| {
                    calls += 1;
                    transport(chat(
                        &json!({"ticket":input["ticket"],"checks":bad}).to_string(),
                    ))
                })
                .is_err()
        );
        assert_eq!(calls, 1);
        let audit = fixture.audit().unwrap();
        assert_eq!(audit.state.head, head);
        assert_eq!(audit.attempts.len(), attempt + 2);
        assert!(audit.retry);
    }
}

#[test]
fn historical_quoted_receipt_with_newlines_is_not_regenerated_or_upgraded() {
    for numbered in [false, true] {
        replay_previous_receipt(numbered);
    }
}

fn replay_previous_receipt(numbered: bool) {
    let fixture = numbered_fixture();
    let state = &fixture.initial;
    let id = uuid::Uuid::new_v4().to_string();
    let old = if numbered {
        wire::numbered_legacy(&fixture.work, state, 1, &id)
    } else {
        wire::quoted(&fixture.work, state, 1, &id)
    }
    .unwrap();
    let now = wire::prepare(&fixture.work, state, 1, &id).unwrap();
    assert!(now.numbered);
    assert_eq!(old.numbered, numbered);
    assert_ne!(now.request.request_sha256, old.request.request_sha256);
    let directory = audit::start(&fixture.work, &old, SYNTHETIC).unwrap();
    let mut budget = fixture.budget();
    budget.reserve(&old.request).unwrap();
    budget.sent(&old.request.key, || Ok(())).unwrap();
    let body: Value = serde_json::from_slice(&old.body).unwrap();
    let input: Value =
        serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
    let mut reply = review(&input);
    if numbered {
        for row in reply["items"].as_array_mut().unwrap() {
            row[1][0][6] = json!(1);
        }
        // V3 key line 2 is part of evidence 1. V4 would reject [1] with key 2.
        reply["items"][0][1][0][6] = json!(2);
    } else {
        reply["items"][0][1][0][6] = json!("Moonlight comes from sunlight.");
    }
    let decision = audit::finish(
        state,
        &mut budget,
        &old,
        &directory,
        transport(chat(&reply.to_string())),
        SYNTHETIC,
    )
    .unwrap();
    drop(budget);
    let bytes = decision.envelope.unwrap();
    let first = store::append(&fixture.work, "apply", &bytes).unwrap();
    let replay = fixture.audit().unwrap();
    assert_eq!(replay.state.head, first["head"]);
    assert_eq!(replay.attempts.len(), 1);
    assert!(replay.state.risks.is_empty());
    assert_eq!(replay.state.checking_support(), numbered);
    assert_eq!(
        fs::read(directory.join("request-body.json")).unwrap(),
        old.body
    );
}

#[test]
fn equivalent_whole_statements_need_positive_evidence_and_an_explicit_merge() {
    let fixture = Fixture::custom(|input| {
        let first = &mut input.candidates[0];
        first.name = "学习材料定义".into();
        first.text = "学习材料属于样例类别。".into();
        first.evidence[0].quote = "Study materials are an\nexample category.".into();
        first.evidence[0].end = first.evidence[0].quote.len();
        let alias = &mut input.candidates[1];
        alias.name = "学习材料".into();
        alias.text = "学习材料属于样例类别。".into();
        alias.evidence[0].quote = "Study materials are in this example category.".into();
        alias.evidence[0].end = alias.evidence[0].quote.len();
    });
    let first = fixture
        .drive(1, false, |input| {
            let mut reply = review(&input);
            for row in reply["items"].as_array_mut().unwrap() {
                row[1][0][6] = json!(1);
            }
            reply["items"][0][1][0][1] = json!("学习材料");
            reply["items"][0][1][0][4] =
                json!("学习材料属于样例类别，在这个示例中用来说明如何表示同一类资料。");
            reply["items"][1][1][0][2] = json!("归入");
            transport(chat(&reply.to_string()))
        })
        .unwrap();
    assert_eq!(first["isolated"], 0);
    let mut initial = fixture.audit().unwrap().state;
    let group = json!({"ticket":"demo","groups":[[1,[[2,"duplicate","完整定义与适用条件一致"]]]]});
    assert!(
        initial
            .coordinate(serde_json::from_value(group.clone()).unwrap(), "demo")
            .is_err()
    );
    fixture
        .drive(1, false, |input| {
            transport(chat(
                &json!({"ticket":input["ticket"],"checks":[[1,""],[2,""],[3,""]]}).to_string(),
            ))
        })
        .unwrap();
    let current = fixture.audit().unwrap().state;
    assert!(current.coordination.is_none());
    let mut opposite = current.clone();
    let claim = opposite.claims.get_mut(&2).unwrap();
    claim.relation = "不属于".into();
    claim.detail = "学习材料不属于样例类别。".into();
    assert!(
        opposite
            .coordinate(serde_json::from_value(group.clone()).unwrap(), "demo")
            .is_err()
    );
    let mut different = current.clone();
    different.input.candidates[1]
        .conditions
        .push("仅适用于冬季".into());
    assert!(
        different
            .coordinate(serde_json::from_value(group.clone()).unwrap(), "demo")
            .is_err()
    );
    let report = fixture
        .drive(1, false, |input| {
            assert_eq!(input["rows"][0][7], input["rows"][1][7]);
            assert_ne!(input["rows"][0][7], input["rows"][2][7]);
            let mut decision = group.clone();
            decision["ticket"] = input["ticket"].clone();
            transport(chat(&decision.to_string()))
        })
        .unwrap();
    assert_eq!(report["concepts"], 2);
    assert_eq!(fixture.audit().unwrap().state.roots[&1][0].0, 2);
}

#[test]
fn sparse_supplement_keeps_original_numbers_and_cannot_replace_an_accepted_claim() {
    let fixture = numbered_fixture();
    fixture
        .drive(1, false, |input| {
            let mut result = review(&input);
            for (index, row) in result["items"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .enumerate()
            {
                row[1][0][6] = json!(if index == 1 { 1 } else { 99 });
            }
            transport(chat(&result.to_string()))
        })
        .unwrap();
    let before = fixture.audit().unwrap().state;
    let note = before.claims[&2].detail.clone();
    assert_eq!(before.risks.keys().copied().collect::<Vec<_>>(), [1, 3]);
    let report = fixture
        .drive(2, false, |input| {
            assert_eq!(input["rows"][0][0], 1);
            assert_eq!(input["rows"][1][0], 3);
            numbered(input)
        })
        .unwrap();
    assert_eq!(report["isolated"], 0);
    assert_eq!(report["budget"]["calls"], 2);
    assert_eq!(fixture.audit().unwrap().state.claims[&2].detail, note);
}

#[test]
fn a_max_timeout_splits_only_pending_rows_and_requires_explicit_resume() {
    let fixture = numbered_fixture();
    fixture.drive(1, false, numbered).unwrap();
    let failure = |_: Value| TransportResult {
        body: Vec::new(),
        status: None,
        attempts: 1,
        complete: false,
        request_id: None,
        failure: Some(ProjectError::new("EXTRACT_TIMEOUT", 3, "模拟超时。")),
    };
    assert!(fixture.drive(1, false, failure).is_err());
    let stopped = fixture.audit().unwrap();
    assert_eq!(stopped.window.unknown_calls, 1);
    assert!(stopped.retry && stopped.window.unknown_tokens > 0);
    assert_eq!(
        stopped.state.support_status(),
        json!({"completed":0,"total":3})
    );
    assert!(fixture.drive(1, false, |_| panic!("不得自动恢复")).is_err());
    let mut seen = Vec::new();
    let result = fixture
        .drive(6, true, |q| {
            let rows = q["rows"].as_array().unwrap();
            assert_eq!(rows.len(), 1);
            let id = rows[0][0].as_u64().unwrap();
            seen.push(id);
            transport(chat(
                &json!({"ticket":q["ticket"],"checks":[[id,""]]}).to_string(),
            ))
        })
        .unwrap();
    assert_eq!(seen, vec![1, 2, 3]);
    assert_eq!(result["budget"]["calls"], 5);
    assert_eq!(
        result["budget"]["unknown_tokens"],
        stopped.window.unknown_tokens
    );
    assert_eq!(result["support_review"], json!({"completed":3,"total":3}));
    let replayed = store::open(&fixture.work).unwrap();
    assert!(replayed.support.complete());
    assert_eq!(fixture.audit().unwrap().state.head, replayed.head);
}
