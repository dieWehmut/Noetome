use super::*;

pub(super) fn prepared_chapter() -> Fixture {
    let fixture = Fixture::custom(|input| {
        let sample = input.candidates[0].clone();
        input.candidates = "甲乙丙丁戊己庚辛壬癸子丑寅卯辰巳午未申酉戌亥甲"
            .chars()
            .enumerate()
            .map(|(index, label)| {
                let mut item = sample.clone();
                item.ordinal = index + 1;
                item.page += if index >= 21 { 15 } else { 0 };
                item.name = format!("{label}类");
                item.concept = item.name.clone();
                item.text = format!("{label}类属于样例类别。");
                item.atom = format!("fake-{index}");
                let proof = &mut item.evidence[0];
                proof.id = item.atom.clone();
                proof.quote = "Example category\nOther words.".into();
                proof.end = proof.quote.len();
                item
            })
            .collect();
    });
    let respond = |input: Value| {
        let mut result = review(&input);
        for row in result["items"].as_array_mut().unwrap() {
            row[1][0][6] = json!(1);
        }
        transport(chat(&result.to_string()))
    };
    fixture.drive(1, false, respond).unwrap();
    let report = fixture.drive(1, false, respond).unwrap();
    assert_eq!(report["support_review"]["total"], 1);
    let report = fixture
        .drive(3, false, |q| {
            let checks: Vec<_> = q["rows"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| json!([r[0], ""]))
                .collect();
            assert_eq!(checks.len(), 23);
            transport(chat(
                &json!({"ticket":q["ticket"],"checks":checks}).to_string(),
            ))
        })
        .unwrap();
    assert_eq!(report["sections"], json!({"completed":0,"total":2}));
    fixture
}

pub(super) fn coordinate_packet(q: Value) -> TransportResult {
    let rows = q["rows"].as_array().unwrap();
    let groups = if rows[0][0] == 1 {
        assert!(rows.iter().any(|r| r[0] == 23));
        json!([[1, [[23, "duplicate", "原始主张与全部限定一致"]]]])
    } else {
        json!([])
    };
    transport(chat(
        &json!({"ticket":q["ticket"],"groups":groups}).to_string(),
    ))
}

fn plan_packet(q: Value) -> TransportResult {
    let ids: Vec<_> = q["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row[0].as_u64().unwrap())
        .collect();
    let after = if ids[0] == 1 {
        assert_eq!(q["prior"], json!([]));
        json!([])
    } else {
        assert_eq!(q["prior"], json!([[1, "甲类", "属于", "样例类别"]]));
        json!([1])
    };
    transport(chat(
        &json!({"ticket":q["ticket"],"topics":[[ids[0],ids,after]]}).to_string(),
    ))
}

#[test]
fn packets_reopen_with_remote_duplicate_and_prior_explanation_context() {
    let fixture = prepared_chapter();
    let report = fixture.drive(1, false, coordinate_packet).unwrap();
    assert_eq!(report["sections"]["completed"], 1);
    let partial = store::open(&fixture.work).unwrap();
    assert!(partial.roots.is_empty());
    assert_eq!(partial.head, fixture.audit().unwrap().state.head);
    let report = fixture.drive(4, false, coordinate_packet).unwrap();
    assert_eq!(report["stage"], "plan");
    assert_eq!(report["concepts"], 22);
    assert_eq!(report["sections"], json!({"completed":0,"total":2}));
    let report = fixture.drive(1, false, plan_packet).unwrap();
    assert_eq!(report["sections"]["completed"], 1);
    assert!(export(&fixture.work, &fixture.root.join("too-early")).is_err());
    let report = fixture.drive(1, false, plan_packet).unwrap();
    assert_eq!(report["stage"], "ready");
    assert_eq!(report["topics"], 2);
    assert!(report["sections"].is_null());
    assert_eq!(report["head"], store::open(&fixture.work).unwrap().head);
    let out = fixture.root.join("complete");
    export(&fixture.work, &out).unwrap();
    verify(&fixture.work, &out).unwrap();
}

#[test]
fn bad_packet_is_never_committed_and_cannot_borrow_a_future_id() {
    let fixture = prepared_chapter();
    let before = fixture.audit().unwrap().state.head;
    for (ticket, groups) in [
        (None, json!([[1, [[20, "complement", "其他组的成员"]]]])),
        (Some("stale"), json!([])),
        (None, json!([])),
    ] {
        let result = fixture.drive(1, fixture.audit().unwrap().retry, |q| {
            let ticket = ticket
                .map(|s| json!(s))
                .unwrap_or_else(|| q["ticket"].clone());
            transport(chat(&json!({"ticket":ticket,"groups":groups}).to_string()))
        });
        assert!(result.is_err());
        assert_eq!(fixture.audit().unwrap().state.head, before);
    }
    fixture.drive(2, true, coordinate_packet).unwrap();
    fixture.drive(1, false, plan_packet).unwrap();
    let before = fixture.audit().unwrap().state.head;
    for after in [json!([]), json!([2]), json!([15]), json!([1, 1])] {
        assert!(fixture.drive(1,fixture.audit().unwrap().retry,|q|{
            transport(chat(&json!({"ticket":q["ticket"],"topics":[[15,(15..=22).collect::<Vec<_>>(),after]]}).to_string()))
        }).is_err());
        assert_eq!(fixture.audit().unwrap().state.head, before);
    }
    assert_eq!(
        fixture.drive(1, true, plan_packet).unwrap()["stage"],
        "ready"
    );
}

#[test]
fn section_timeout_repartitions_only_unsettled_rows_and_replays_both_phases() {
    let fixture = prepared_chapter();
    let timeout = |_: Value| TransportResult {
        body: Vec::new(),
        status: None,
        attempts: 1,
        complete: false,
        request_id: None,
        failure: Some(ProjectError::new("EXTRACT_TIMEOUT", 3, "模拟超时。")),
    };
    assert!(fixture.drive(1, false, timeout).is_err());
    let audit = fixture.audit().unwrap();
    assert!(audit.retry);
    assert_eq!(audit.window.unknown_calls, 1);
    assert_eq!(audit.state.section_status()["completed"], 0);
    assert!(fixture.drive(1, false, |_| panic!()).is_err());
    let mut ids = Vec::new();
    let report = fixture
        .drive(12, true, |q| {
            let rows = q["rows"].as_array().unwrap();
            assert!(rows.len() < 14);
            ids.extend(rows.iter().map(|r| r[0].as_u64().unwrap()));
            coordinate_packet(q)
        })
        .unwrap();
    ids.sort();
    assert_eq!(ids, (1..=23).collect::<Vec<_>>());
    assert_eq!(report["stage"], "plan");
    fixture.drive(1, false, plan_packet).unwrap();
    let head = store::open(&fixture.work).unwrap().head;
    assert!(fixture.drive(1, false, timeout).is_err());
    let audit = fixture.audit().unwrap();
    assert_eq!(audit.window.unknown_calls, 2);
    assert_eq!(audit.state.head, head);
    assert_eq!(
        audit.state.section_status(),
        json!({"completed":1,"total":3})
    );
    let report = fixture
        .drive(2, true, |q| {
            let ids: Vec<_> = q["rows"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| r[0].clone())
                .collect();
            assert_eq!(ids.len(), 4);
            transport(chat(
                &json!({"ticket":q["ticket"],"topics":[[ids[0],ids,[q["prior"][0][0]]]]})
                    .to_string(),
            ))
        })
        .unwrap();
    assert_eq!(report["stage"], "ready");
    assert_eq!(report["head"], store::open(&fixture.work).unwrap().head);
    let out = fixture.root.join("adaptive");
    export(&fixture.work, &out).unwrap();
    verify(&fixture.work, &out).unwrap();
}

#[test]
fn unsplittable_three_row_plan_timeout_stops_even_with_limit_48() {
    let fixture = prepared_chapter();
    let planned = fixture.drive(2, false, coordinate_packet).unwrap();
    assert_eq!(planned["stage"], "plan");
    let head = fixture.audit().unwrap().state.head;
    let mut unknown = 0;
    for (attempt, width) in [14, 7, 3].into_iter().enumerate() {
        let before = fixture.audit().unwrap();
        let mut sent = 0;
        let error = fixture
            .drive(48, attempt > 0, |q| {
                sent += 1;
                assert_eq!(q["rows"].as_array().unwrap().len(), width);
                TransportResult {
                    body: Vec::new(),
                    status: None,
                    attempts: 1,
                    complete: false,
                    request_id: None,
                    failure: Some(ProjectError::new("EXTRACT_TIMEOUT", 3, "模拟超时。")),
                }
            })
            .unwrap_err();
        assert!(error.to_string().contains("已停止"));
        assert_eq!(sent, 1);
        let after = fixture.audit().unwrap();
        assert!(after.retry && after.window.unknown_tokens > unknown);
        assert_eq!(after.window.unknown_calls, before.window.unknown_calls + 1);
        assert_eq!(after.attempts.len(), before.attempts.len() + 1);
        assert_eq!(after.state.head, head);
        if width == 3 {
            assert_eq!(
                before.state.next().unwrap().unwrap().digest,
                after.state.next().unwrap().unwrap().digest
            );
        }
        assert!(
            fixture
                .drive(48, false, |_| panic!("超时后必须明确恢复"))
                .is_err()
        );
        assert_eq!(
            fixture.audit().unwrap().attempts.len(),
            after.attempts.len()
        );
        unknown = after.window.unknown_tokens;
    }
    let resumed = fixture.drive(1, true, plan_packet).unwrap();
    assert_eq!(resumed["sections"]["completed"], 1);
    assert_eq!(resumed["budget"]["unknown_tokens"], unknown);
}

#[test]
fn overrun_only_exposes_a_bound_local_edition_and_never_unlocks_the_budget() {
    let f = prepared_chapter();
    f.drive(1, false, coordinate_packet).unwrap();
    let audit = f.audit().unwrap();
    let bytes = serde_json::to_vec(&json!({
        "version":1,"job":audit.state.job,"head":audit.state.head,
        "groups":[],"hold":[[22,"需要对照图表重新核实"]],
        "topics":[[1,"分类总览",(1..=21).collect::<Vec<_>>(),[]]]
    }))
    .unwrap();
    let path = f.work.join(local::FILE);
    files::write(&path, &bytes).unwrap();
    assert!(audit.local_edition(&f.work).is_err());
    assert!(audit.report(&f.work).unwrap()["local_outline"].is_null());
    assert!(
        f.drive(48, false, |q| {
            let mut body = chat(&json!({"ticket":q["ticket"],"groups":[]}).to_string());
            body["usage"] =
                json!({"prompt_tokens":489,"completion_tokens":8526,"total_tokens":9015});
            transport(body)
        })
        .is_err()
    );
    let stopped = f.audit().unwrap();
    assert!(stopped.window.request_overrun && stopped.retry);
    let report = stopped.report(&f.work).unwrap();
    assert_eq!(report["local_outline"]["digest"], hash(&bytes));
    assert_eq!(report["blocked"], true);
    let edition = stopped.local_edition(&f.work).unwrap();
    assert!(edition.risks.contains_key(&22));
    let out = f.root.join("local-output");
    vault::export(&edition, &f.work, &out).unwrap();
    vault::verify(&edition, &out).unwrap();
    assert!(f.drive(1, true, |_| panic!("不得解锁外发")).is_err());
    let after = f.audit().unwrap();
    assert_eq!(after.window.known_tokens, stopped.window.known_tokens);
    assert_eq!(after.state.head, audit.state.head);
    assert!(after.state.plan.is_none());
    fs::write(path, b"{}").unwrap();
    let stale = after.report(&f.work).unwrap();
    assert_eq!(stale["blocked"], true);
    assert_eq!(stale["local_outline_invalid"], true);
    assert!(stale["local_outline"].is_null());
}

#[test]
fn parallel_formulations_need_an_explicit_member_and_the_same_source_passage() {
    let f = prepared_chapter();
    f.drive(1, false, coordinate_packet).unwrap();
    let mut state = f.audit().unwrap().state;
    let outline = serde_json::to_vec(&json!({
        "version":1,"job":state.job,"head":state.head,
        "groups":[[16,[[22,"condition","同页同段限定表达保留"]]]],"parallel":[22],
        "topics":[[1,"模拟章节",(1..=21).collect::<Vec<_>>(),[]]]
    }))
    .unwrap();
    assert!(local::project(&state, &outline).is_err());
    state.input.candidates[21].run = "overlapping".into();
    assert!(local::project(&state, &outline).is_err());
    state.input.candidates[21].page = state.item(16).page;
    let projected = local::project(&state, &outline).unwrap();
    let out = f.root.join("alternate");
    vault::export(&projected, &f.work, &out).unwrap();
    vault::verify(&projected, &out).unwrap();
    assert!(
        fs::read_to_string(out.join("来源索引.md"))
            .unwrap()
            .contains("同段另一表述")
    );
    state.input.candidates[21].evidence[0].quote = "Unrelated statement".into();
    assert!(local::project(&state, &outline).is_err());

    let set_supports = |state: &mut State, key: usize, quotes: &[&str]| {
        let item = &mut state.input.candidates[key - 1];
        item.evidence = quotes
            .iter()
            .enumerate()
            .map(|(index, quote)| Evidence {
                id: format!("{}-{}", item.atom, index + 1),
                quote: (*quote).into(),
                start: 0,
                end: quote.len(),
                relation: "supports".into(),
            })
            .collect();
        state.claims.get_mut(&key).unwrap().refs = (1..=quotes.len()).collect();
    };

    set_supports(&mut state, 16, &["AlphaCommon", "MarkerOmega"]);
    set_supports(&mut state, 22, &["CommonMarker"]);
    assert!(local::project(&state, &outline).is_err());

    set_supports(
        &mut state,
        16,
        &["Alpha\u{00a0}Common prefix", "Marker\u{3000}Omega"],
    );
    set_supports(
        &mut state,
        22,
        &["Alpha\u{2003}Common", "Marker\u{2028}Omega suffix"],
    );
    assert!(local::project(&state, &outline).is_ok());

    let root_page = state.item(16).page;
    state.input.candidates[21].page = root_page + 1;
    assert!(local::project(&state, &outline).is_err());
    state.input.candidates[21].page = root_page;
    let root_run = state.item(16).run.clone();
    state.input.candidates[21].run = root_run;
    assert!(local::project(&state, &outline).is_err());
    state.input.candidates[21].run = "overlapping".into();

    state.input.candidates[21].evidence[0].relation = "qualifies".into();
    state.claims.get_mut(&22).unwrap().refs.reverse();
    assert!(local::project(&state, &outline).is_ok());
    state.input.candidates[21].evidence[1].quote = "Unrelated statement".into();
    state.input.candidates[21].evidence[1].end = "Unrelated statement".len();
    assert!(local::project(&state, &outline).is_err());

    set_supports(&mut state, 22, &["\u{00a0}\u{3000}", ""]);
    assert!(local::project(&state, &outline).is_err());
}
