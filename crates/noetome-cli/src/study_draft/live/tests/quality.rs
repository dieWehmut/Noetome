use super::*;

fn two_batches() -> Fixture {
    Fixture::custom(|input| {
        let sample = &input.candidates[0];
        input.candidates = "甲乙丙丁戊己庚辛壬癸子丑寅卯辰巳午未申酉戌亥"
            .chars()
            .enumerate()
            .map(|(index, label)| {
                let mut item = sample.clone();
                item.ordinal = index + 1;
                item.name = format!("{label}类");
                item.text = format!("{label}类属于样例类别。");
                item.atom = format!("fake-{index}");
                item.evidence[0].id = item.atom.clone();
                item
            })
            .collect();
    })
}

fn flawed(reply: &mut Value) {
    let items = reply["items"].as_array_mut().unwrap();
    assert_eq!(items.len(), 21);
    for (index, pair) in items.iter_mut().enumerate() {
        let claim = &mut pair[1][0];
        let name = claim[1].as_str().unwrap();
        match index {
            0..=2 => {
                claim[4] = json!(format!(
                    "对象为{name}，宾语为样例类别，原主张缩写EC example category，与原文一致。"
                ))
            }
            3..=8 => claim[1] = json!("不是原词"),
            9..=14 => claim[3] = json!("改写宾语"),
            15..=19 => {
                claim[4] = json!(format!(
                    "{name}是其中的一个实例，在分类时可以通过名称分辨这些不同的实例。"
                ))
            }
            _ => *claim = json!(["weak", "", "", "", "", [1], "", "仅有部分支持"]),
        }
    }
}

fn seal(
    fixture: &Fixture,
    state: &State,
    prepared: &wire::Prepared,
    change: impl FnOnce(&mut Value),
) -> Vec<u8> {
    let body: Value = serde_json::from_slice(&prepared.body).unwrap();
    let input = serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
    let mut reply = review(&input);
    change(&mut reply);
    let mut raw = chat(&reply.to_string());
    raw["usage"] = json!({"prompt_tokens":1376,"completion_tokens":2000,"total_tokens":3376});
    let mut budget = fixture.budget();
    let directory = audit::start(&fixture.work, prepared, SYNTHETIC).unwrap();
    budget.reserve(&prepared.request).unwrap();
    budget.sent(&prepared.request.key, || Ok(())).unwrap();
    let result = audit::finish(
        state,
        &mut budget,
        prepared,
        &directory,
        transport(raw),
        SYNTHETIC,
    )
    .unwrap();
    let request = state.next().unwrap().unwrap();
    reply["ticket"] = json!(request.ticket);
    let expected = request.envelope(&reply.to_string()).unwrap();
    assert_eq!(result.code, "accepted");
    assert_eq!(result.isolated, 0);
    assert_eq!(result.envelope.as_ref(), Some(&expected));
    expected
}

fn legacy(fixture: &Fixture, change: impl FnOnce(&mut Value)) -> String {
    let id = uuid::Uuid::new_v4().to_string();
    let state = &fixture.initial;
    let old = wire::legacy_trial(&fixture.work, state, &id).unwrap();
    let new = wire::prior(&fixture.work, state, 1, &id).unwrap();
    let mut body: Value = serde_json::from_slice(&old.body).unwrap();
    let system = &mut body["messages"][0]["content"];
    assert_eq!(
        hash(system.as_str().unwrap().as_bytes()),
        "06aefa4633111b50a95183ec556c5df0cf6ce507ee66dcb62f2213d15d6342d4"
    );
    let newer: Value = serde_json::from_slice(&new.body).unwrap();
    *system = newer["messages"][0]["content"].clone();
    assert_eq!(body, newer);
    let max = wire::prepare(&fixture.work, state, 1, &id).unwrap();
    body["thinking"]["type"] = json!("enabled");
    body["reasoning_effort"] = json!("max");
    body["enable_thinking"] = json!(true);
    assert_eq!(body, serde_json::from_slice::<Value>(&max.body).unwrap());
    assert_eq!(old.digest, new.digest);
    assert_eq!(old.ticket, new.ticket);
    assert_ne!(old.request.request_sha256, new.request.request_sha256);
    let bytes = seal(fixture, state, &old, change);
    let head = hash(&[state.head.as_bytes(), b"apply", &bytes].concat());
    let projection = store::append(&fixture.work, "apply", &bytes).unwrap();
    assert_eq!(projection["head"], head);
    head
}

#[test]
fn legacy_trial_replays_exactly_and_replaces_all_slots_once() {
    let fixture = two_batches();
    let first = legacy(&fixture, |reply| {
        flawed(reply);
        let split = reply["items"][20][1].as_array_mut().unwrap();
        split.push(json!(["weak", "", "", "", "", [1], "", "另一个疑点"]));
        split.push(json!(["weak", "", "", "", "", [1], "", "第三个疑点"]));
    });
    let folder = fixture.attempt(0);
    let originals = || {
        ["request-body.json", "response.bin", "receipt.json"]
            .map(|file| fs::read(folder.join(file)).unwrap())
    };
    let saved = originals();
    let db = fixture.work.join("draft.sqlite");
    let before = fs::read(&db).unwrap();
    let report = recover(&fixture.work, &fixture.initial, &mut fixture.budget()).unwrap();
    assert_eq!(fs::read(&db).unwrap(), before);
    assert_eq!(report["head"], first);
    assert_eq!(report["revision"], 1);
    assert_eq!(report["budget"]["calls"], 1);
    assert_eq!(report["budget"]["known_tokens"], 3376);
    assert_eq!(report["attempts"][0]["result"], "accepted");
    assert_eq!(report["claims"], 23);
    assert_eq!(report["isolated"], 23);
    assert_eq!(report["forecast"]["review_batches"], 3);
    let replaced = fixture
        .drive(1, false, |input| {
            assert_eq!(
                input["rows"].as_array().unwrap(),
                &fixture.initial.batches[0].rows
            );
            assert_ne!(input["ticket"], report["attempts"][0]["ticket"]);
            success(input)
        })
        .unwrap();
    let bytes = fs::read(fixture.attempt(1).join("request-body.json")).unwrap();
    assert_eq!(report["next_reservation"], bytes.len() + 1024 + 8192);
    assert_eq!(
        replaced["budget"]["reserved_tokens"],
        saved[0].len() + bytes.len() + 2 * (1024 + 8192)
    );
    assert_eq!(replaced["budget"]["known_tokens"], 3676);
    assert_eq!(replaced["attempts"][0], report["attempts"][0]);
    assert_eq!(replaced["attempts"][1]["request"]["key"]["attempt_no"], 2);
    assert_eq!(replaced["reviewed_batches"], 2);
    assert_eq!(replaced["claims"], 21);
    assert_eq!(replaced["isolated"], 0);
    let after = store::open(&fixture.work).unwrap();
    assert_eq!(after.head, replaced["head"]);
    assert_eq!(
        after.claims.keys().copied().collect::<Vec<_>>(),
        (1..=21).collect::<Vec<_>>()
    );
    assert_eq!(after.batches[after.reviewed].rows[0][0], 22);
    assert!(store::append(&fixture.work, review::REVISIT, b"{}").is_err());
    let mut stage = 0;
    let ready = fixture
        .drive(3, false, |input| {
            stage += 1;
            let ticket = &input["ticket"];
            let reply = match stage {
                1 => {
                    assert_eq!(input["rows"][0][0], 22);
                    return success(input);
                }
                2 => json!({"ticket":ticket,"groups":[]}),
                3 => json!({"ticket":ticket,"topics":[[1,(1..=22).collect::<Vec<_>>(),[]]]}),
                _ => panic!(),
            };
            assert_eq!(input["rows"].as_array().unwrap().len(), 22);
            transport(chat(&reply.to_string()))
        })
        .unwrap();
    assert_eq!(ready["stage"], "ready");
    assert_eq!(ready["budget"]["calls"], 5);
    assert_eq!(originals(), saved);
    let output = fixture.root.join("fake-output");
    export(&fixture.work, &output).unwrap();
    verify(&fixture.work, &output).unwrap();
    let note = fs::read_to_string(output.join(format!("{}.md", vault::topic(&after, 1)))).unwrap();
    assert!(!note.contains("原主张缩写") && !note.contains("另一个疑点"));
}

#[test]
fn only_an_accepted_legacy_trial_with_commentary_can_queue_a_revisit() {
    let clean = two_batches();
    legacy(&clean, |_| {});
    let next = clean.audit().unwrap().state;
    assert_eq!(next.apply_action(), "apply");
    assert_eq!(next.batches[next.reviewed].rows[0][0], 22);

    let fresh = two_batches();
    assert!(fresh.drive(2, false, |_| panic!()).is_err());
    let report = fresh
        .drive(1, false, |input| {
            let mut reply = review(&input);
            flawed(&mut reply);
            transport(chat(&reply.to_string()))
        })
        .unwrap();
    assert_eq!(report["isolated"], 21);
    assert_eq!(report["forecast"]["review_batches"], 2);
    let actual: Value =
        serde_json::from_slice(&fs::read(fresh.attempt(0).join("request-body.json")).unwrap())
            .unwrap();
    let prompt = actual["messages"][0]["content"].as_str().unwrap();
    for term in [
        PREAMBLE,
        "完整支持",
        "逐字包含",
        "至少20个汉字",
        "2至6字",
        "禁止编造英文",
        "月光",
        "完整照抄ticket",
    ] {
        assert!(prompt.contains(term));
    }
    assert!(!prompt.contains("详解含对象、宾语和原主张英文缩写"));
    fresh
        .drive(1, false, |input| {
            assert_eq!(input["rows"][0][0], 22);
            success(input)
        })
        .unwrap();
    assert_eq!(fresh.audit().unwrap().state.index(false).len(), 1);
}

#[test]
fn revisit_recovery_never_repeats_or_charges_again_even_if_still_flawed() {
    let fixture = two_batches();
    let head = legacy(&fixture, flawed);
    let state = fixture.audit().unwrap().state;
    let prepared =
        wire::prepare(&fixture.work, &state, 2, &uuid::Uuid::new_v4().to_string()).unwrap();
    let bytes = seal(&fixture, &state, &prepared, flawed);
    let expected = hash(&[head.as_bytes(), b"revisit", &bytes].concat());
    assert!(fixture.audit().unwrap().missing.is_some());
    assert!(fixture.drive(1, true, |_| panic!()).is_err());
    for _ in 0..2 {
        let report = recover(&fixture.work, &fixture.initial, &mut fixture.budget()).unwrap();
        assert_eq!(report["budget"]["calls"], 2);
        assert_eq!(report["budget"]["known_tokens"], 6752);
        assert_eq!(report["head"], expected);
        assert_eq!(report["isolated"], 21);
    }
    assert!(store::append(&fixture.work, review::REVISIT, &bytes).is_err());
    let state = fixture.audit().unwrap().state;
    assert_eq!(state.batches[state.reviewed].rows[0][0], 22);
    assert!(state.index(false).is_empty());
}

#[test]
fn failed_or_unsealed_revisit_consumes_its_only_attempt_and_keeps_isolation() {
    for unsealed in [true, false] {
        let fixture = two_batches();
        let head = legacy(&fixture, flawed);
        let first = fixture.audit().unwrap();
        if unsealed {
            let prepared = wire::prepare(
                &fixture.work,
                &first.state,
                2,
                &uuid::Uuid::new_v4().to_string(),
            )
            .unwrap();
            audit::start(&fixture.work, &prepared, SYNTHETIC).unwrap();
            fixture.budget().reserve(&prepared.request).unwrap();
            assert_eq!(
                fixture.audit().unwrap().window.pending_tokens,
                prepared.request.reserved_tokens
            );
        } else {
            assert!(
                fixture
                    .drive(3, false, |input| {
                        let mut stale = review(&input);
                        stale["ticket"] = first.attempts[0]["ticket"].clone();
                        transport(chat(&stale.to_string()))
                    })
                    .is_err()
            );
            assert_eq!(
                fixture.audit().unwrap().attempts[1]["result"],
                "ticket_mismatch"
            );
        }
        let failed = fixture.audit().unwrap();
        assert!(failed.retry);
        assert_eq!(failed.state.head, head);
        assert_eq!(failed.window.calls, 2);
        assert!(fixture.drive(1, false, |_| panic!()).is_err());
        fixture
            .drive(1, true, |input| {
                assert_eq!(input["rows"][0][0], 22);
                success(input)
            })
            .unwrap();
        let state = fixture.audit().unwrap().state;
        let rows = state.index(false);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0][0], 22);
        assert_eq!(state.risks.len(), 21);
    }
}

#[test]
fn revisit_must_fit_the_shared_balance_even_after_many_attempts() {
    for exhaust_calls in [false, true] {
        let fixture = two_batches();
        legacy(&fixture, flawed);
        let first = fixture.audit().unwrap();
        let required = first.report(&fixture.work).unwrap()["next_reservation"]
            .as_u64()
            .unwrap();
        assert!(required > first.window.reserved_tokens);
        let mut other = wire::prepare(&fixture.work, &first.state, 1, "other")
            .unwrap()
            .request;
        other.key.unit_id = "other-synthetic-job".into();
        let mut budget = fixture.budget();
        let attempts = if exhaust_calls { 50 } else { 1 };
        for number in 1..=attempts {
            other.reserved_tokens = if number == attempts {
                first.window.available_tokens - required + 1 - u64::from(attempts - 1)
            } else {
                1
            };
            other.key.attempt_no = number;
            other.key.request_id = uuid::Uuid::new_v4().to_string();
            budget.reserve(&other).unwrap();
        }
        drop(budget);
        let capped = fixture.audit().unwrap();
        assert_eq!(capped.report(&fixture.work).unwrap()["blocked"], true);
        assert_eq!(capped.window.calls, attempts + 1);
        assert_eq!(capped.window.available_tokens, required - 1);
        assert!(fixture.drive(1, false, |_| panic!()).is_err());
        assert_eq!(fixture.audit().unwrap().attempts.len(), 1);
    }
}

#[test]
fn replay_rejects_unknown_prompt_even_with_its_own_matching_file_and_reservation() {
    let fixture = Fixture::new();
    let mut prepared = wire::legacy_trial(
        &fixture.work,
        &fixture.initial,
        &uuid::Uuid::new_v4().to_string(),
    )
    .unwrap();
    prepared.body.push(b' ');
    prepared.request.request_sha256 = hash(&prepared.body);
    prepared.request.reserved_tokens += 1;
    audit::start(&fixture.work, &prepared, SYNTHETIC).unwrap();
    fixture.budget().reserve(&prepared.request).unwrap();
    assert!(fixture.audit().is_err());
    assert!(fixture.drive(1, true, |_| panic!()).is_err());
}

#[test]
fn exact_terms_and_support_are_required_even_for_fluent_ok_claims() {
    let fixture = Fixture::custom(|input| {
        for (index, item) in input.candidates.iter_mut().enumerate() {
            item.text = format!("{}属于样例类别 EC。", item.name);
            let evidence = &mut item.evidence[0];
            evidence.quote = if index == 1 {
                "Example category XEC"
            } else {
                "Example category EC"
            }
            .into();
            evidence.end = evidence.quote.len();
        }
    });
    let report = fixture
        .drive(1, false, |input| {
            let mut reply = review(&input);
            for index in 0..2 {
                let name = &input["rows"][index][2];
                reply["items"][index][1][0][4] = json!(format!(
                    "{}属于样例类别 EC，同一类别的成员共享这个类别的名称。",
                    name.as_str().unwrap()
                ));
            }
            transport(chat(&reply.to_string()))
        })
        .unwrap();
    assert_eq!(report["isolated"], 2);
    let state = fixture.audit().unwrap().state;
    assert_eq!(state.index(false)[0][0], 1);
    assert!(state.risks.contains_key(&2) && state.risks.contains_key(&3));

    let fixture = two_batches();
    let report = fixture
        .drive(1, false, |input| {
            let mut reply = review(&input);
            let rows = &mut reply["items"];
            rows[0][1][0][4] =
                json!("对象 为甲类，属于样例类别，这一判断符合教材中描述的具体情况。");
            rows[1][1][0][4] = json!("乙类属于样例类别，通常也会使用 EC 这个名称来表示这一类别。");
            rows[2][1][0][6] = json!("Fabricated quote");
            rows[3][1][0][4] =
                json!("丁类属于样例类别，经核对无误，证据支持这一判断且不存在争议。");
            rows[4][1][0][2] = json!("归入EC");
            rows[5][1][0][4] = json!("己类属于样例类别。");
            let split = rows[6][1].as_array_mut().unwrap();
            let mut invented = split[0].clone();
            invented[4] =
                json!("庚类属于样例类别，这类事物也可统称为 Example Class，具有共同特征。");
            split.push(invented);
            transport(chat(&reply.to_string()))
        })
        .unwrap();
    assert_eq!(report["attempts"][0]["isolated_invalid"], 1);
    let state = fixture.audit().unwrap().state;
    assert_eq!(
        state.risks.keys().copied().collect::<Vec<_>>(),
        [1, 2, 3, 4, 5, 6, 7, 29]
    );
    assert_eq!(state.index(false)[0][0], 8);
}

#[test]
fn same_title_and_triple_cannot_erase_a_distinct_statement() {
    let fixture = Fixture::custom(|input| {
        input.candidates[1].name = "甲类".into();
        input.candidates[1].text = "甲类和乙类都属于样例类别。".into();
    });
    fixture.drive(1, false, success).unwrap();
    let result = fixture.drive(1, false, |input| {
        transport(chat(
            &json!({"ticket":input["ticket"],"groups":[[1,[[2,"duplicate","标题及关系相同"]]]]})
                .to_string(),
        ))
    });
    assert!(result.is_err());
    assert_eq!(
        fixture.audit().unwrap().attempts[1]["result"],
        "projection_rejected"
    );
}

#[test]
fn compact_indexes_fit_a_synthetic_chapter_of_short_terms() {
    let fixture = Fixture::custom(|input| {
        input.candidates.resize(454, input.candidates[0].clone());
    });
    let mut state = fixture.initial.clone();
    assert_eq!(state.batches.len(), 22);
    for _ in 0..22 {
        let request = state.next().unwrap().unwrap();
        let input =
            serde_json::from_str(request.body["messages"][1]["content"].as_str().unwrap()).unwrap();
        state
            .process(
                "apply",
                &request.envelope(&review(&input).to_string()).unwrap(),
            )
            .unwrap();
    }
    for (stage, term) in [("coordinate", "根不列入成员"), ("plan", "更早主题代表")] {
        let prepared =
            wire::prepare(&fixture.work, &state, state.revision + 1, "forecast").unwrap();
        assert_eq!(prepared.stage, stage);
        assert!(prepared.body.len() <= 56_000);
        let body: Value = serde_json::from_slice(&prepared.body).unwrap();
        assert!(
            body["messages"][0]["content"]
                .as_str()
                .unwrap()
                .contains(term)
        );
        let input: Value =
            serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert_eq!(input["rows"].as_array().unwrap().len(), 454);
        if stage == "coordinate" {
            let request = state.next().unwrap().unwrap();
            let reply = json!({"ticket":request.ticket,"groups":[]});
            state
                .process("apply", &request.envelope(&reply.to_string()).unwrap())
                .unwrap();
        }
    }
}

#[test]
fn an_existing_support_receipt_keeps_its_original_queue_and_isolation() {
    let fixture = Fixture::custom(|input| {
        input.candidates[1].name = "甲类".into();
        input.candidates[1].text = input.candidates[0].text.clone();
        let proof = &mut input.candidates[1].evidence[0];
        proof.quote = "Example category\nAn independent mention.".into();
        proof.end = proof.quote.len();
    });
    let short = |input: Value| {
        let mut reply = review(&input);
        for row in reply["items"].as_array_mut().unwrap() {
            row[1][0][6] = json!(1);
            if row[0] == 2 {
                row[1][0][4] = json!("甲类属于样例类别。");
                row[1][0][5] = json!([1, 2]);
            }
        }
        transport(chat(&reply.to_string()))
    };
    assert_eq!(fixture.drive(1, false, short).unwrap()["supplement"], true);
    fixture.drive(1, false, short).unwrap();
    let new = fixture.audit().unwrap().state;
    assert_eq!(new.apply_action(), support::ALTERNATES);
    let req = new.next().unwrap().unwrap();
    let proposed: Value =
        serde_json::from_str(req.body["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(proposed["rows"][1][0], 2);
    assert_eq!(proposed["rows"][1][4], new.claims[&1].detail);
    assert!(
        proposed["rows"][1][5][0]
            .as_str()
            .unwrap()
            .contains("independent mention")
    );
    for reject in [true, false] {
        let mut cloned = new.clone();
        let answer = json!({"ticket":req.ticket, "checks":[[1,""],[2,if reject {"没有直接支持依据"} else {""}],[3,""]]});
        let blob = req.envelope(&answer.to_string()).unwrap();
        cloned.process(support::ALTERNATES, &blob).unwrap();
        assert_eq!(cloned.risks.contains_key(&2), reject);
        assert_eq!(
            cloned.claims[&2].detail == cloned.claims[&1].detail,
            !reject
        );
        assert_eq!(cloned.claims[&2].excerpt, new.claims[&2].excerpt);
        assert!(cloned.coordination.is_none());
    }
    let mut without_alternates = new.clone();
    without_alternates.input.candidates[1].conditions = vec!["仅在特殊情况下".into()];
    assert!(review::alternatives(&without_alternates).is_empty());
    let mut ambiguous = new.clone();
    let other = ambiguous.input.candidates[0].clone();
    ambiguous.input.candidates[2] = other;
    let mut different = ambiguous.claims[&1].clone();
    different.detail.push_str("这里是另一份说明。");
    ambiguous.claims.insert(3, different);
    assert!(review::alternatives(&ambiguous).is_empty());
    let mut split = new.clone();
    split.claims.insert(4, split.claims[&1].clone());
    assert!(review::alternatives(&split).is_empty());
    // Simulate an already committed v1 support response. New versions must
    // re-derive the old request and leave the short row in quarantine.
    let mut old = store::open(&fixture.work).unwrap();
    old.build_support(false).unwrap();
    assert_eq!(old.apply_action(), support::ACTION);
    let id = uuid::Uuid::new_v4().to_string();
    let prepared = wire::prior(&fixture.work, &old, 3, &id).unwrap();
    let previous: Value = serde_json::from_slice(&prepared.body).unwrap();
    assert_eq!(previous["reasoning_effort"], "none");
    assert_eq!(previous["enable_thinking"], false);
    assert_eq!(previous["thinking"]["type"], "disabled");
    assert_ne!(
        prepared.body,
        wire::prepare(&fixture.work, &new, 3, &id).unwrap().body
    );
    let bytes = seal(&fixture, &old, &prepared, |reply| {
        *reply = json!({"ticket":reply["ticket"],"checks":[[1,""],[3,""]]});
    });
    assert!(new.clone().process(support::ALTERNATES, &bytes).is_err());
    store::append(&fixture.work, support::ACTION, &bytes).unwrap();
    let reread = fixture.audit().unwrap();
    assert_eq!(reread.attempts.len(), 3);
    assert!(reread.state.risks.contains_key(&2));
    assert_eq!(reread.state.head, store::open(&fixture.work).unwrap().head);
    assert_eq!(reread.state.claims[&2].detail, "甲类属于样例类别。");
}
