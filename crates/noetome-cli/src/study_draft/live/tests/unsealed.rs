use super::*;

#[test]
fn fake_live_unsealed_sent_artifacts_block_resume_and_run() {
    for (response, receipt) in [
        (Some(&b""[..]), None),
        (None, Some(&b"{"[..])),
        (Some(&b""[..]), Some(&b"{}"[..])),
        #[cfg(unix)]
        (None, None),
    ] {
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
        if let Some(bytes) = response {
            fs::write(directory.join("response.bin"), bytes).unwrap();
        }
        if let Some(bytes) = receipt {
            fs::write(directory.join("receipt.json"), bytes).unwrap();
        }
        #[cfg(unix)]
        if response.is_none() && receipt.is_none() {
            std::os::unix::fs::symlink("absent", directory.join("receipt.json")).unwrap();
        }
        assert_eq!(pause(&fixture.work).unwrap()["pause_revision"], 1);
        let paused = fixture.audit().unwrap().report(&fixture.work).unwrap();
        assert_eq!(paused["unsealed_response"], true);
        assert_eq!(paused["blocked"], true);
        assert_eq!(paused["attempts"][0]["result"], "unsealed");
        let head = paused["head"].clone();
        let pause_revision = paused["pause_revision"].clone();
        let reserved = prepared.request.reserved_tokens;
        for resume in [true, false] {
            let error = fixture
                .drive(1, resume, |_| panic!("不得重发"))
                .unwrap_err();
            assert!(error.to_string().contains("未结算"));
        }
        let audit = fixture.audit().unwrap();
        let report = audit.report(&fixture.work).unwrap();
        assert_eq!(report["unsealed_response"], true);
        assert_eq!(report["blocked"], true);
        assert_eq!(report["attempts"][0]["result"], "unsealed");
        assert_eq!(report["head"], head);
        assert_eq!(report["pause_revision"], pause_revision);
        let (window, records) = budget.inspect(&fixture.initial.job).unwrap();
        assert_eq!(window.calls, 1);
        assert_eq!(window.pending_calls, 1);
        assert_eq!(window.pending_tokens, reserved);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].state, BudgetAttemptState::Sent);
        assert!(records[0].settlement.is_none());
        if let Some(bytes) = response {
            assert_eq!(
                fs::read(directory.join("response.bin")).unwrap(),
                bytes.to_vec()
            );
        }
        if let Some(bytes) = receipt {
            assert_eq!(
                fs::read(directory.join("receipt.json")).unwrap(),
                bytes.to_vec()
            );
        }
    }
}

#[test]
fn fake_live_sent_overrun_disconnects_before_first_artifact_and_blocks_reopen() {
    let fixture = Fixture::new();
    let mut sends = 0;
    let mut received = None;
    let error = drive(
        &fixture.work,
        &fixture.initial,
        &mut fixture.budget(),
        1,
        None,
        SYNTHETIC,
        |bytes, start| {
            start(&|| Ok(()))?;
            sends += 1;
            let body: Value = serde_json::from_slice(bytes).unwrap();
            let input: Value =
                serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
            let mut envelope = chat(&review(&input).to_string());
            let completion = body["max_tokens"].as_u64().unwrap() + 1;
            envelope["usage"]["completion_tokens"] = json!(completion);
            envelope["usage"]["total_tokens"] = json!(100 + completion);
            let response = transport(envelope);
            assert_eq!(response.status, Some(200));
            assert_eq!(response.attempts, 1);
            assert!(response.complete && response.failure.is_none());
            // The transport obtained the bytes, but the worker was interrupted
            // before handing them to audit::finish. No files prove what happened.
            received = Some(response.body);
            Err(ProjectError::new(
                "EXTRACT_API_TRANSPORT",
                3,
                "合成回包在响应持久化前断开。",
            ))
        },
    )
    .unwrap_err();
    assert!(error.to_string().contains("响应持久化前断开"));
    assert_eq!(sends, 1);
    let response_bytes = received.expect("synthetic response");
    let response: Value = serde_json::from_slice(&response_bytes).unwrap();
    let usage = BudgetUsage {
        input_tokens: response["usage"]["prompt_tokens"].as_u64().unwrap(),
        output_tokens: response["usage"]["completion_tokens"].as_u64().unwrap(),
        total_tokens: response["usage"]["total_tokens"].as_u64().unwrap(),
    };
    let directory = fixture.attempt(0);
    assert!(!directory.join("response.bin").try_exists().unwrap());
    assert!(!directory.join("receipt.json").try_exists().unwrap());
    let mut budget = fixture.budget();
    let (window, records) = budget.inspect(&fixture.initial.job).unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].state, BudgetAttemptState::Sent);
    assert!(records[0].settlement.is_none());
    assert_eq!(usage.output_tokens, 8193);
    assert!(usage.total_tokens < records[0].request.reserved_tokens);
    assert!(records[0].request.draft_overrun(&usage));
    let prepared = wire::prepare(
        &fixture.work,
        &fixture.initial,
        1,
        &records[0].request.key.request_id,
    )
    .unwrap();
    assert_eq!(&prepared.request, &records[0].request);
    let transfer = wire::Transfer {
        status: Some(200),
        complete: true,
        failure: None,
        provider_request_sha256: None,
    };
    let decision = wire::decide(&fixture.initial, &prepared, &transfer, &response_bytes);
    assert_eq!(decision.code, "usage_overrun");
    assert_eq!(decision.usage.as_ref(), Some(&usage));
    assert!(decision.envelope.is_none());
    assert_eq!(window.calls, 1);
    assert_eq!(window.pending_calls, 1);
    assert_eq!(window.pending_tokens, prepared.request.reserved_tokens);
    assert_eq!(window.available_tokens, 0);
    assert!(window.unsealed_send);
    assert!(!window.request_overrun);
    let head = fixture.initial.head.clone();
    assert_eq!(pause(&fixture.work).unwrap()["pause_revision"], 1);
    let assert_blocked = |report: &Value| {
        assert_eq!(report["blocked"], true);
        assert_eq!(report["unsealed_response"], true);
        assert_eq!(report["attempts"][0]["result"], "unsealed");
        assert_eq!(report["budget"]["calls"], 1);
        assert_eq!(report["budget"]["available_tokens"], 0);
        assert_eq!(
            report["budget"]["remaining_tokens"],
            window.remaining_tokens
        );
        assert_eq!(report["budget"]["pending_tokens"], window.pending_tokens);
        assert!(report["budget"].get("unsealed_send").is_none());
        assert_eq!(report["head"].as_str().unwrap(), head);
        assert_eq!(report["paused"], true);
        assert_eq!(report["pause_revision"], 1);
    };
    let reopened = fixture.audit().unwrap().report(&fixture.work).unwrap();
    assert_blocked(&reopened);
    let recovered = recover(&fixture.work, &fixture.initial, &mut fixture.budget()).unwrap();
    assert_blocked(&recovered);
    assert_eq!(recovered, reopened);
    for resume in [true, false] {
        let error = fixture
            .drive(1, resume, |_| panic!("不得重发"))
            .unwrap_err();
        assert!(error.to_string().contains("未结算"));
    }
    assert_blocked(&fixture.audit().unwrap().report(&fixture.work).unwrap());
    let control = store::pause_state(&fixture.work).unwrap();
    assert!(control.paused);
    assert_eq!(control.revision, 1);
    assert_eq!(store::open(&fixture.work).unwrap().head, head);
    let (after_window, after_records) = fixture.budget().inspect(&fixture.initial.job).unwrap();
    assert_eq!(after_records, records);
    assert_eq!(after_window.calls, 1);
    assert_eq!(after_window.pending_calls, 1);
    assert_eq!(after_window.pending_tokens, window.pending_tokens);
    assert_eq!(after_window.remaining_tokens, window.remaining_tokens);
    assert_eq!(after_window.available_tokens, 0);
    assert!(!directory.join("response.bin").try_exists().unwrap());
    assert!(!directory.join("receipt.json").try_exists().unwrap());
}
