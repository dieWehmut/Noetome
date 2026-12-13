use super::*;

#[test]
fn fake_live_receipt_written_before_settlement_failure_stays_pending() {
    for (expected_result, overrun) in [("accepted", false), ("usage_overrun", true)] {
        let fixture = Fixture::new();
        let empty = Fixture::new();
        let mut budget = fixture.budget();
        let prepared = wire::prepare(
            &fixture.work,
            &fixture.initial,
            1,
            &uuid::Uuid::new_v4().to_string(),
        )
        .unwrap();
        let directory = audit::start(&fixture.work, &prepared, SYNTHETIC).unwrap();
        budget.reserve(&prepared.request).unwrap();
        budget.sent(&prepared.request.key, || Ok(())).unwrap();

        let assert_pending = || {
            let (window, entries) = fixture.budget().inspect(&fixture.initial.job).unwrap();
            assert_eq!(entries.len(), 1);
            assert!(entries[0].settlement.is_none());
            assert_eq!(window.pending_tokens, prepared.request.reserved_tokens);
        };
        assert_pending();

        let body: Value = serde_json::from_slice(&prepared.body).unwrap();
        let input = serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
        let response = if overrun {
            let mut envelope = chat(&review(&input).to_string());
            let completion = prepared.request.reserved_tokens + 1;
            envelope["usage"]["completion_tokens"] = json!(completion);
            envelope["usage"]["total_tokens"] = json!(100 + completion);
            transport(envelope)
        } else {
            success(input)
        };
        let response_bytes = response.body.clone();
        assert!(
            audit::finish(
                &fixture.initial,
                &mut empty.budget(),
                &prepared,
                &directory,
                response,
                SYNTHETIC,
            )
            .is_err()
        );

        assert_eq!(
            fs::read(directory.join("response.bin")).unwrap(),
            response_bytes
        );
        let receipt: Value =
            serde_json::from_slice(&fs::read(directory.join("receipt.json")).unwrap()).unwrap();
        assert_eq!(receipt["result"], expected_result);
        assert_eq!(receipt["response_sha256"], json!(hash(&response_bytes)));
        assert_pending();

        let assert_report = |report: &Value| {
            assert_eq!(report["blocked"], true);
            assert_eq!(report["unsealed_response"], true);
            assert_eq!(report["budget"]["calls"], 1);
            assert_eq!(report["budget"]["known_tokens"], 0);
            assert_eq!(report["revision"], 0);
            assert_pending();
        };

        let recovered = recover(&fixture.work, &fixture.initial, &mut fixture.budget()).unwrap();
        assert_report(&recovered);
        let failure = fixture
            .drive(1, true, |_| panic!("未决回执不得触发新发送"))
            .unwrap_err();
        assert!(failure.to_string().contains("未结算"));
        let reopened = recover(&fixture.work, &fixture.initial, &mut fixture.budget()).unwrap();
        assert_report(&reopened);
    }
}

#[test]
fn fake_live_unconfirmed_attempt_count_keeps_original_reservation_pending() {
    for attempts in [0, 2] {
        let fixture = Fixture::new();
        let mut budget = fixture.budget();
        let prepared = wire::prepare(
            &fixture.work,
            &fixture.initial,
            1,
            &uuid::Uuid::new_v4().to_string(),
        )
        .unwrap();
        let directory = audit::start(&fixture.work, &prepared, SYNTHETIC).unwrap();
        budget.reserve(&prepared.request).unwrap();
        budget.sent(&prepared.request.key, || Ok(())).unwrap();
        let (window, entries) = budget.inspect(&fixture.initial.job).unwrap();
        let projection = json!(window);
        let assert_pending = |budget: &mut DraftBudget| {
            let (window, records) = budget.inspect(&fixture.initial.job).unwrap();
            assert_eq!(json!(window), projection);
            assert_eq!(records, entries);
            assert_eq!(records.len(), 1);
            assert_eq!(records[0].state, BudgetAttemptState::Sent);
            assert!(records[0].settlement.is_none());
            assert_eq!(window.pending_calls, 1);
            assert_eq!(window.pending_tokens, prepared.request.reserved_tokens);
            assert!(!directory.join("receipt.json").try_exists().unwrap());
            assert!(!directory.join("response.bin").try_exists().unwrap());
        };

        let body: Value = serde_json::from_slice(&prepared.body).unwrap();
        let input = serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
        let mut response = success(input);
        response.attempts = attempts;
        let error = audit::finish(
            &fixture.initial,
            &mut budget,
            &prepared,
            &directory,
            response,
            SYNTHETIC,
        )
        .err()
        .expect("ambiguous attempt count");
        assert!(error.to_string().contains("未确认单次发送"));
        assert_pending(&mut budget);

        let mut reopened_budget = fixture.budget();
        let reopened = recover(&fixture.work, &fixture.initial, &mut reopened_budget).unwrap();
        assert_eq!(reopened["budget"], projection);
        assert_eq!(reopened["attempts"].as_array().unwrap().len(), 1);
        assert_eq!(reopened["unsealed_response"], true);
        assert_eq!(reopened["blocked"], true);
        assert_eq!(reopened["budget"]["available_tokens"], 0);
        assert_eq!(reopened["revision"], 0);
        assert_eq!(reopened["head"], fixture.initial.head);
        assert_eq!(reopened["attempts"][0]["result"], "unsealed");
        assert_eq!(
            reopened["attempts"][0].get("settlement"),
            Some(&Value::Null)
        );
        assert_pending(&mut reopened_budget);
        for resume in [false, true] {
            assert!(
                fixture
                    .drive(1, resume, |_| panic!(
                        "ambiguous transmission must not be retried"
                    ))
                    .is_err()
            );
            assert_pending(&mut reopened_budget);
        }

        let other = Fixture::new();
        let unrelated = audit::load(&other.work, &other.initial, &mut reopened_budget).unwrap();
        let report = unrelated.report(&other.work).unwrap();
        assert_eq!(report["attempts"], json!([]));
        assert_eq!(report["blocked"], true);
        assert_eq!(report["unsealed_response"], true);
        assert_eq!(report["budget"], projection);
        let error = drive(
            &other.work,
            &other.initial,
            &mut reopened_budget,
            1,
            None,
            SYNTHETIC,
            |_, _| panic!("a new job cannot bypass the shared stop"),
        )
        .unwrap_err();
        assert!(error.to_string().contains("未结算"));
        assert_pending(&mut reopened_budget);

        if attempts == 2 {
            let error = reopened_budget
                .settle(
                    &prepared.request.key,
                    &crate::production_budget::BudgetSettlement {
                        network_attempts: 2,
                        usage: Some(BudgetUsage {
                            input_tokens: 100,
                            output_tokens: 200,
                            total_tokens: 300,
                        }),
                        receipt_sha256: hash(b"synthetic-receipt"),
                    },
                )
                .unwrap_err();
            assert!(error.to_string().contains("发送次数"));
            assert_pending(&mut reopened_budget);
        }
    }
}
