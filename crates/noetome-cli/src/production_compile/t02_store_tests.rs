//! Synthetic saved receipts only. No HTTP server, current project or product ledger.
use super::*;
use crate::production_compile as compile;

#[test]
fn repinning_dispositions_cannot_promote_semantics_or_replace_the_source() {
    let mut fixture = Fixture::new(&[("First sentence.\nSecond sentence.\n", "text_ready")]);
    fixture.config.request_strategy_version = Some(INDEXED_REQUEST_STRATEGY);
    let mut budget = fixture.authority();
    let (store, run) = fixture.run();
    let unit = fixture.prepare_all(&store, &run).remove(0);
    let request = finish_indexed_rejections(&fixture, &store, &run, &mut budget, &unit, 1);
    compile::finish_run(&store, &run).unwrap();
    let saved = store.query(&run, "dispositions", 0, 2, &request).unwrap();
    let original = saved["items"].as_array().unwrap();
    let paid = budget.status().unwrap();
    let mut passed = Vec::new();
    for (position, key, wrong) in [
        (0, "source_sha256", json!(sha256(b"other PDF"))),
        (1, "semantic_status", json!("verified")),
        (1, "evidence_location", json!("invalid")),
        (0, "evidence_location", json!("located")),
        (
            0,
            "rejection",
            json!({"code":"EXTRACT_SUPPORT","reason":"missing"}),
        ),
        (
            1,
            "rejection",
            json!({"code":"EXTRACT_SUPPORT","reason":"missing"}),
        ),
        (0, "schema_version", json!(2)),
    ] {
        let mut rows = original.clone();
        rows[position][key] = wrong;
        let mut pins = String::new();
        for (index, row) in rows.iter().enumerate() {
            let raw = encoded(row).unwrap();
            let digest = sha256(raw.as_bytes());
            pins.push_str(&digest);
            store
                .connection
                .execute(
                    "UPDATE dispositions SET json=?1,sha256=?2 WHERE request_id=?3 AND ordinal=?4",
                    params![raw, digest, request, index as i64 + 1],
                )
                .unwrap();
        }
        store
            .connection
            .execute(
                "UPDATE attempts SET disposition_sha256=?1 WHERE request_id=?2",
                params![sha256(pins.as_bytes()), request],
            )
            .unwrap();
        // Even a query for only the other ordinal has to check the sealed group.
        for result in [
            store.summary(&run).map(|_| ()),
            store
                .query(&run, "dispositions", (1 - position) as u64, 1, &request)
                .map(|_| ()),
        ] {
            match result {
                Ok(()) => passed.push((position, key)),
                Err(err) => assert_eq!(err.code(), "COMPILE_INTEGRITY"),
            }
        }
    }
    assert!(
        passed.is_empty(),
        "accepted inconsistent disposition fields {passed:?}"
    );
    assert_eq!(budget.status().unwrap(), paid);
}

#[test]
fn precise_export_rechecks_every_claim_and_index_after_repinning() {
    let mut accepted = Vec::new();
    for changed in [
        "claim",
        "both",
        "note-title",
        "concept",
        "section",
        "duplicate-link",
    ] {
        let (fixture, output, summary, files) = precise_exported_fixture(changed, "text_ready");
        let validate = |manifest: &[Value]| {
            compile::export::validate_export_bundle_with_project(
                Some(&fixture.project),
                &output,
                &summary.run_id,
                &summary,
                manifest,
            )
        };
        validate(&files).unwrap();
        let mut notes = index_lines(&output, "notes");
        let mut atoms = index_lines(&output, "atoms");
        let mut concepts = index_lines(&output, "concepts");
        let mut blocks = index_lines(&output, "note-blocks");
        let replace = |kind: &str, rows: &[Value]| {
            rewrite_artifact_and_report(
                &output,
                &format!(".noetome-index/{kind}.ndjson"),
                &ndjson_bytes(rows),
            )
        };
        let files = match changed {
            "claim" | "both" => {
                let path = notes[0]["path"].as_str().unwrap();
                let body = fs::read_to_string(output.join(path)).unwrap();
                let claim = atoms[0]["content"].as_str().unwrap();
                assert_eq!(body.matches(claim).count(), 2);
                let revised = body.replacen(claim, "Unsupported replacement.", 1);
                if changed == "both" {
                    atoms[0]["content"] = json!("Unsupported replacement.");
                    replace("atoms", &atoms);
                }
                rewrite_artifact_and_report(&output, path, revised.as_bytes())
            }
            "note-title" => {
                notes[0]["title"] = json!("Other topic");
                replace("notes", &notes)
            }
            "concept" => {
                concepts[0]["aliases"] = json!(["Synthetic alias"]);
                replace("concepts", &concepts)
            }
            "section" => {
                blocks[0]["section"] = json!("Other section");
                replace("note-blocks", &blocks)
            }
            "duplicate-link" => {
                let id = atoms[0]["concept_ids"][0].clone();
                atoms[0]["concept_ids"] = json!([id, id]);
                replace("atoms", &atoms)
            }
            _ => unreachable!(),
        };
        match validate(&files) {
            Ok(()) => accepted.push(changed),
            Err(failure) => assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY"),
        }
    }
    assert!(
        accepted.is_empty(),
        "accepted altered exports: {accepted:?}"
    );
}

#[test]
fn one_persisted_claim_reaches_both_related_notes_without_inflating_ir() {
    let text = "Diffusion and transport.";
    let mut fixture = Fixture::new(&[(text, "text_ready")]);
    fixture.config.request_strategy_version = Some(PRECISE_REQUEST_STRATEGY);
    drop(fixture.authority());
    let (store, run) = fixture.run();
    let unit = fixture.prepare_all(&store, &run).remove(0);
    let (attempt, batch) = fixture.sealed(&store, &run, &unit, &[], |candidates| {
        let mut second = candidates.concepts[0].clone();
        second.concept_id = "local_transport".into();
        second.canonical_name = "Transport".into();
        candidates.atoms[0]
            .atom
            .concept_ids
            .push(second.concept_id.clone());
        candidates.concepts.push(second);
    });
    store.commit_batch(&run, &unit, &attempt, batch).unwrap();
    compile::finish_run(&store, &run).unwrap();
    drop(store);
    let store = Store::open(&fixture.project).unwrap().unwrap();
    let atoms = store.query(&run, "atoms", 0, 10, "").unwrap();
    assert_eq!(atoms["total"], 1);
    let atom = &atoms["items"][0];
    let concepts = atom["concept_ids"].as_array().unwrap();
    assert_eq!(concepts.len(), 2);
    assert_ne!(concepts[0], concepts[1]);
    let output = fixture._temp.path().join("associated");
    compile::export(&fixture.project, &run, &output).unwrap();
    assert_eq!(index_lines(&output, "atoms"), [atom.clone()]);
    let blocks = index_lines(&output, "note-blocks");
    assert_eq!(blocks.len(), 2);
    for id in concepts {
        let block = blocks.iter().find(|row| &row["note_id"] == id).unwrap();
        assert_eq!(block["block_ordinal"], 0);
        assert_eq!(block["atom_id"], atom["atom_id"]);
        assert_eq!(block["evidence_links"], atom["evidence_links"]);
        let body = fs::read_to_string(
            output
                .join("知识")
                .join(format!("{}.md", id.as_str().unwrap())),
        )
        .unwrap();
        assert_eq!(
            body.matches(&format!(
                "atom_id={} -->",
                atom["atom_id"].as_str().unwrap()
            ))
            .count(),
            1
        );
        assert_eq!(body.matches(text).count(), 2); // Claim plus supporting excerpt.
    }
}

#[test]
fn invalid_measurement_after_filtering_does_not_leave_accepted_rows() {
    let mut fixture = Fixture::new(&[("First sentence.\nSecond sentence.\n", "text_ready")]);
    fixture.config.request_strategy_version = Some(INDEXED_REQUEST_STRATEGY);
    let mut budget = fixture.authority();
    let (store, run) = fixture.run();
    let unit = fixture.prepare_all(&store, &run).remove(0);
    let atom = |name: &str, kind: &str, evidence: Value| json!({"concept":name, "kind":kind, "content":name, "qualifiers":[], "evidence":evidence});
    let supports = json!([{"relation":"supports","first":1,"last":1}]);
    let request = finish_indexed_atoms(
        &fixture,
        &store,
        &run,
        &mut budget,
        &unit,
        vec![
            atom("First sentence.", "statement", supports.clone()),
            atom("No support.", "statement", json!([])),
            atom("Incomplete value.", "comparison_value", supports),
        ],
        false,
    );
    compile::finish_run(&store, &run).unwrap();
    drop(store);
    let store = Store::open(&fixture.project).unwrap().unwrap();
    let summary = store.summary(&run).unwrap();
    assert_eq!(
        (
            summary.dispositions,
            summary.rejected_candidates,
            summary.atoms,
            summary.concepts,
            summary.evidence
        ),
        (3, 3, 0, 0, 0)
    );
    let saved = store.query(&run, "dispositions", 0, 3, &request).unwrap();
    let rows = saved["items"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    for (index, row) in rows.iter().enumerate() {
        assert_eq!(row["original_ordinal"], index + 1);
        assert_eq!(row["disposition"], "rejected");
        assert_eq!(row["evidence_location"], "not_confirmed");
        assert!(row["local_id"].is_null() && row["atom_id"].is_null());
        assert_eq!(
            row["rejection"]["code"],
            if index == 1 {
                "EXTRACT_SUPPORT"
            } else {
                "EXTRACT_MEASUREMENT"
            }
        );
    }
    let output = fixture._temp.path().join("batch-rejected");
    compile::export(&fixture.project, &run, &output).unwrap();
    assert_eq!(index_lines(&output, "dispositions"), *rows);
    assert!(index_lines(&output, "note-blocks").is_empty());
}

#[test]
fn missing_support_is_rejected_in_place_and_survives_reopen_and_export() {
    for mixed in [true, false] {
        let mut fixture = Fixture::new(&[("First sentence.\nSecond sentence.\n", "text_ready")]);
        fixture.config.request_strategy_version = Some(INDEXED_REQUEST_STRATEGY);
        let mut budget = fixture.authority();
        let (store, run) = fixture.run();
        let unit = fixture.prepare_all(&store, &run).remove(0);
        let atom = |name: &str, evidence: Value| {
            json!({
                "concept":name, "kind":"statement", "content":format!("{name} sentence."),
                "qualifiers":[], "evidence":evidence
            })
        };
        let qualifies = atom(
            "Qualifier",
            json!([{"relation":"qualifies","first":1,"last":1}]),
        );
        let empty = atom("Empty", json!([]));
        let atoms = if mixed {
            vec![
                atom("First", json!([{"relation":"supports","first":1,"last":1}])),
                qualifies,
                atom(
                    "Invalid",
                    json!([{"relation":"supports","first":1,"last":2}]),
                ),
                empty,
                atom(
                    "Second",
                    json!([{"relation":"supports","first":2,"last":2}]),
                ),
            ]
        } else {
            vec![qualifies, empty]
        };
        let request =
            finish_indexed_atoms(&fixture, &store, &run, &mut budget, &unit, atoms, mixed);
        compile::finish_run(&store, &run).unwrap();
        drop(store);
        let store = Store::open(&fixture.project).unwrap().unwrap();
        let summary = store.summary(&run).unwrap();
        assert_eq!(summary.status, "needs_review");
        assert_eq!(
            (
                summary.dispositions,
                summary.rejected_candidates,
                summary.atoms,
                summary.units_failed
            ),
            if mixed { (5, 3, 2, 0) } else { (2, 2, 0, 1) }
        );
        let saved = store.query(&run, "dispositions", 0, 10, &request).unwrap();
        let rows = saved["items"].as_array().unwrap();
        for (i, row) in rows.iter().enumerate() {
            assert_eq!(row["original_ordinal"], i + 1);
            assert_eq!(row["original_count"], rows.len());
            assert_eq!(row["semantic_status"], "unverified");
            assert_eq!(row["request_id"], request);
            if mixed && matches!(i, 0 | 4) {
                assert_eq!(row["evidence_location"], "located");
                assert_eq!(
                    row["local_id"],
                    if i == 0 {
                        "compact-atom-1"
                    } else {
                        "compact-atom-2"
                    }
                );
                assert!(row["atom_id"].is_string());
                assert!(row["rejection"].is_null());
            } else {
                assert!(row["local_id"].is_null() && row["atom_id"].is_null());
                let (code, location) = if i == 2 {
                    ("COMPILE_EVIDENCE", "invalid")
                } else {
                    ("EXTRACT_SUPPORT", "not_confirmed")
                };
                assert_eq!(row["rejection"]["code"], code);
                assert_eq!(row["evidence_location"], location);
            }
        }
        let output = fixture._temp.path().join("support-test");
        compile::export(&fixture.project, &run, &output).unwrap();
        assert_eq!(index_lines(&output, "dispositions"), *rows);
        let notes = index_lines(&output, "note-blocks");
        if mixed {
            let atoms = index_lines(&output, "atoms");
            assert_eq!(atoms.len(), 2);
            for (index, ordinal) in [0, 4].into_iter().enumerate() {
                assert_eq!(atoms[index]["atom_id"], rows[ordinal]["atom_id"]);
                assert_eq!(
                    atoms[index]["content"],
                    ["First sentence.", "Second sentence."][index]
                );
            }
            let page = &index_lines(&output, "pages")[0];
            assert_eq!(
                page["partial_rejections"][0]["detail"]["rejected_ordinals"],
                json!([2, 3, 4])
            );
            let message = page["partial_rejections"][0]["detail"]["message"]
                .as_str()
                .unwrap();
            let scope = fs::read_to_string(output.join("处理范围.md")).unwrap();
            for reason in [
                "缺少支持证据 2 条",
                "证据定位无效 1 条",
                "已录入候选仍待语义核对",
            ] {
                assert!(message.contains(reason), "{message}");
                assert!(scope.contains(reason), "{reason}");
            }
            assert_eq!(notes.len(), 2);
            for i in [0, 4] {
                assert!(
                    notes
                        .iter()
                        .any(|note| note["atom_id"] == rows[i]["atom_id"])
                );
            }
        } else {
            assert!(notes.is_empty());
        }
    }
}

#[test]
fn recovery_obeys_dispatch_order_before_a_lexically_earlier_success() {
    let (fixture, run, attempts) = saved_recovery_fixture_ordered(
        &[
            "timeout",
            "candidate_failure",
            "empty",
            "request_failure",
            "timeout",
            "success",
        ],
        "local_openai",
        |number| 7 - number,
    );
    for _ in 0..2 {
        let stopped = compile::run(&fixture.project, &run, Default::default()).unwrap();
        assert_eq!(stopped.error.unwrap().code, "COMPILE_UNIT_FAILURES");
        assert_eq!(
            (stopped.units_failed, stopped.atoms, stopped.ir_revision),
            (5, 0, 0)
        );
        let store = Store::open(&fixture.project).unwrap().unwrap();
        let waiting = store.attempts_needing_recovery(&run).unwrap();
        assert_eq!(waiting.len(), 1);
        assert_eq!(waiting[0].request_id, attempts[5].request_id);
        assert_eq!(store.consecutive_failures(&run).unwrap(), 5);
        let mut budget = BudgetAuthority::open(&fixture.config.usage_ledger).unwrap();
        assert_eq!(
            budget
                .attempt(&compile::key(&run, &attempts[5]))
                .unwrap()
                .unwrap()
                .state,
            BudgetAttemptState::Sent
        );
    }
}

fn assert_unsettled_stop(response: &[u8], code: &str) {
    let (fixture, run, attempts) =
        saved_recovery_fixture_with_transport(&["success", "success"], "local_openai");
    let store = Store::open(&fixture.project).unwrap().unwrap();
    let directory = store.root.join(&attempts[0].directory);
    let mut receipt: provider::Receipt =
        serde_json::from_slice(&fs::read(directory.join("receipt.json")).unwrap()).unwrap();
    receipt.response_sha256 = sha256(response);
    receipt.response_bytes = response.len() as u64;
    fs::write(directory.join("response.bin"), response).unwrap();
    fs::write(directory.join("receipt.json"), encoded(&receipt).unwrap()).unwrap();
    for _ in 0..2 {
        let stopped = compile::run(&fixture.project, &run, Default::default()).unwrap();
        assert_eq!(stopped.error.as_ref().map(|e| e.code.as_str()), Some(code));
        assert_eq!(
            (stopped.units_failed, stopped.units_confirmed, stopped.atoms),
            (1, 0, 0)
        );
        let pending = store.attempts_needing_recovery(&run).unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].request_id, attempts[1].request_id);
        let mut budget = BudgetAuthority::open(&fixture.config.usage_ledger).unwrap();
        let paid = budget.status().unwrap();
        assert_eq!(
            (paid.accounted_tokens, paid.pending_reserved_tokens),
            (100, 4000)
        );
        for (attempt, state) in attempts
            .iter()
            .zip([BudgetAttemptState::Unknown, BudgetAttemptState::Sent])
        {
            assert_eq!(
                budget
                    .attempt(&compile::key(&run, attempt))
                    .unwrap()
                    .unwrap()
                    .state,
                state
            );
        }
    }
}

#[test]
fn a_reported_overrun_stops_dispatch_even_if_billing_details_are_incomplete() {
    for usage in [
        json!({"completion_tokens":513}),
        json!({"prompt_tokens": 100, "completion_tokens": 513, "total_tokens": 9}),
        json!({"prompt_tokens": 999999}),
        json!({"total_tokens": 2001}),
    ] {
        let body = serde_json::to_vec(&json!({"usage":usage})).unwrap();
        assert_unsettled_stop(&body, "COMPILE_BUDGET_STOP");
    }
    for body in [
        br#"{"usage":{"completion_tokens":513,"completion_tokens":1}}"#.as_slice(),
        br#"{"usage":{"completion_tokens":513},"usage":{}}"#,
        br#"{"usage":{"completion_tokens":18446744073709551616}}"#,
    ] {
        assert_unsettled_stop(body, "COMPILE_BUDGET_STOP");
    }
}

#[test]
fn exact_limits_and_embedded_examples_are_not_stop_signals() {
    for body in [
        br#"{"usage":{"prompt_tokens":100,"completion_tokens":512,"total_tokens":612}}"#.as_slice(),
        br#"{"choices":[{"message":{"usage":{"completion_tokens":9999},"error":"example"}}]}"#,
        br#"{"error":null,"error":null,"usage":{"example":{"completion_tokens":1000}}}"#,
        br#"{"usage":{"completion_tokens":"9999"}}"#,
        br#"{"usage":{"completion_tokens":513}"#,
    ] {
        assert!(!provider::reported_overrun(body, 100, 512, 612));
        assert!(!provider::service_error(body));
    }
}

#[test]
fn a_trailing_null_cannot_mask_a_top_level_service_error() {
    assert_unsettled_stop(
        br#"{"error":{"code":"insufficient_quota"},"error":null}"#,
        "COMPILE_SERVICE_STOP",
    );
}

#[test]
fn authorized_max_wait_is_scoped_to_the_selected_live_flash_profile() {
    let fixture = Fixture::new(&[("Test.", "text_ready")]);
    let mut config = fixture.config.clone();
    config.transport_mode = "live".into();
    config.credential_env = "NOETOME_DIESW_API_KEY".into();
    config.model = "DeepSeek-Flash".into();
    config.endpoint = "https://ai-ext.diesw.tech/v1/chat/completions".into();
    config.reasoning_effort = Some("max".into());
    config.request_strategy_version = Some(INDEXED_REQUEST_STRATEGY);
    config.request_timeout_ms = 300_000;
    provider::validate_config(&config).unwrap();
    config.request_timeout_ms += 1;
    assert!(provider::validate_config(&config).is_err());
    config.request_timeout_ms = 60_001;
    config.request_strategy_version = Some(ANCHOR_REQUEST_STRATEGY);
    assert!(provider::validate_config(&config).is_err());
    config.request_strategy_version = Some(INDEXED_REQUEST_STRATEGY);
    config.reasoning_effort = Some("high".into());
    assert!(provider::validate_config(&config).is_err());
    config.reasoning_effort = Some("max".into());
    config.max_output_tokens = 8193;
    assert!(provider::validate_config(&config).is_err());
}
