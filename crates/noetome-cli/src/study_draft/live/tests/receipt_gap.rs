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
