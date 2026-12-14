//! Synthetic saved receipts only. No HTTP server, current project or product ledger.
use super::*;
use crate::production_compile as compile;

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
