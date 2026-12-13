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
