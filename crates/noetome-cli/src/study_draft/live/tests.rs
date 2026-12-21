use super::*;
use crate::production_budget::{BudgetAttemptState, BudgetAuthority};
use import::{Candidate, Evidence};

mod local_outline;
mod local_paths;
mod parallel_flow;
mod quality;
mod receipt_gap;
mod recovery_flow;
mod section_flow;
mod single_send;
mod support_flow;
mod unsealed;

const SYNTHETIC: &str = "synthetic-only-placeholder";

struct Fixture {
    root: PathBuf,
    work: PathBuf,
    ledger: PathBuf,
    initial: State,
}

impl Fixture {
    fn new() -> Self {
        Self::custom(|_| {})
    }

    fn custom(adjust: impl FnOnce(&mut Snapshot)) -> Self {
        let root = std::env::temp_dir().join(format!("draft-live-fake-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let work = root.join("work");
        let ledger = root.join("fake.usage.json");
        let original = json!({"schema_version":1,"approved_total_tokens":800000,"accounted_tokens":0,
            "pending_reserved_tokens":0,"remaining_tokens":800000,"model_attempts":0,
            "records":[],"updated_at":"2026-11-16T00:00:00Z"});
        files::write(&ledger, original.to_string().as_bytes()).unwrap();
        drop(BudgetAuthority::migrate(&ledger).unwrap());
        let mut input = Snapshot::default();
        for (index, name) in ["甲类", "乙类", "丙类"].iter().enumerate() {
            input.candidates.push(Candidate {
                run: "fake".into(),
                page: 34,
                page_sha: hash(b"fake"),
                unit: "fake-unit".into(),
                request: "private-request".into(),
                ordinal: index + 1,
                atom: format!("fake-{index}"),
                concept: name.to_string(),
                name: name.to_string(),
                text: format!("{name}属于样例类别。"),
                kind: "statement".into(),
                conditions: vec![],
                measure: Value::Null,
                evidence: vec![Evidence {
                    id: format!("private-id-{index}"),
                    start: 0,
                    end: 16,
                    quote: "Example category".into(),
                    relation: "supports".into(),
                }],
            });
        }
        adjust(&mut input);
        store::create(&work, &[], input.clone()).unwrap();
        let work = work_root(&work).unwrap();
        let initial = store::authorized(&work, input).unwrap();
        Self {
            root,
            work,
            ledger,
            initial,
        }
    }

    fn budget(&self) -> DraftBudget {
        DraftBudget::artificial(BudgetAuthority::open(&self.ledger).unwrap())
    }

    fn drive(
        &self,
        limit: u32,
        resume: bool,
        mut reply: impl FnMut(Value) -> TransportResult,
    ) -> Result<Value> {
        let resume = resume
            .then(|| store::pause_state(&self.work).map(|control| control.revision))
            .transpose()?;
        drive(
            &self.work,
            &self.initial,
            &mut self.budget(),
            limit,
            resume,
            SYNTHETIC,
            |bytes, start| {
                start(&|| Ok(()))?;
                let body: Value = serde_json::from_slice(bytes).unwrap();
                assert_eq!(body["model"], "DeepSeek-Flash");
                assert_eq!(body["thinking"]["type"], "enabled");
                assert_eq!(body["enable_thinking"], true);
                assert_eq!(body["reasoning_effort"], "max");
                assert_eq!(body["stream"], false);
                assert_eq!(body["max_tokens"], 8192);
                assert_eq!(body["response_format"]["type"], "json_object");
                assert!(!body.to_string().contains("private-"));
                let input: Value =
                    serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
                Ok(reply(input))
            },
        )
    }

    fn audit(&self) -> Result<audit::Audit> {
        audit::load(&self.work, &self.initial, &mut self.budget())
    }

    fn attempt(&self, number: usize) -> PathBuf {
        let entries = self.budget().inspect(&self.initial.job).unwrap().1;
        self.work
            .join(format!("live-{}", entries[number].request.key.request_id))
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        #[cfg(windows)]
        if let Ok(meta) = fs::metadata(&self.ledger) {
            let mut permissions = meta.permissions();
            permissions.set_readonly(false);
            let _ = fs::set_permissions(&self.ledger, permissions);
        }
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn review(input: &Value) -> Value {
    let items: Vec<_> = input["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let name = row[2].as_str().unwrap();
            json!([
                row[0],
                [[
                    "ok",
                    name,
                    "属于",
                    "样例类别",
                    format!("{name}属于样例类别，这是用于离线模拟核对引用和数据结构的详细说明。"),
                    [1],
                    "Example category",
                    ""
                ]]
            ])
        })
        .collect();
    json!({"ticket":input["ticket"], "items":items})
}

fn chat(content: &str) -> Value {
    json!({"id":"synthetic-response","model":"DeepSeek-Flash","object":"chat.completion",
        "choices":[{"index":0,"finish_reason":"stop","message":{"role":"assistant","content":content}}],
        "usage":{"prompt_tokens":100,"completion_tokens":200,"total_tokens":300}})
}

fn transport(value: Value) -> TransportResult {
    TransportResult {
        body: value.to_string().into_bytes(),
        status: Some(200),
        attempts: 1,
        failure: None,
        complete: true,
        request_id: None,
    }
}

fn success(input: Value) -> TransportResult {
    transport(chat(&review(&input).to_string()))
}

#[test]
fn metered_new_draft_ignores_legacy_limits_and_replays_the_actual_body() {
    let fixture = Fixture::new();
    let mut budget = fixture.budget().metered_fixture();
    let before = audit::load(&fixture.work, &fixture.initial, &mut budget)
        .unwrap()
        .report(&fixture.work)
        .unwrap();
    assert!(before["request_timeout_seconds"].is_null());
    assert_eq!(before["budget"]["metered"], true);
    let mut sent = 0;
    let report = drive(
        &fixture.work,
        &fixture.initial,
        &mut budget,
        49,
        None,
        SYNTHETIC,
        |bytes, start| {
            start(&|| Ok(()))?;
            sent += 1;
            let body: Value = serde_json::from_slice(bytes).unwrap();
            assert_eq!(body["reasoning_effort"], "max");
            assert!(body.get("max_tokens").is_none());
            let input: Value =
                serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
            let content = match sent {
                1 => review(&input),
                2 => json!({"ticket":input["ticket"],"groups":[]}),
                3 => json!({"ticket":input["ticket"],"topics":[[1,[1,2,3],[]]]}),
                _ => panic!("unexpected extra send"),
            };
            let mut reply = chat(&content.to_string());
            reply["usage"] =
                json!({"prompt_tokens":100,"completion_tokens":9454,"total_tokens":9554});
            Ok(transport(reply))
        },
    )
    .unwrap();
    assert_eq!(sent, 3);
    assert_eq!(report["stage"], "ready");
    assert_eq!(report["budget"]["known_tokens"], 3 * 9554);
    assert_eq!(report["budget"]["request_overrun"], false);
    let mut reopened = fixture.budget().metered_fixture();
    let audit = audit::load(&fixture.work, &fixture.initial, &mut reopened).unwrap();
    assert_eq!(audit.attempts.len(), 3);
    assert!(!audit.retry);
    assert_eq!(audit.window.known_tokens, 3 * 9554);
}

#[test]
fn fake_live_trial_pause_resume_compact_indexes_and_verify() {
    let fixture = Fixture::new();
    let before = fixture.audit().unwrap().report(&fixture.work).unwrap();
    assert_eq!(before["request_timeout_seconds"], 300);
    assert_eq!(before["budget"]["calls"], 0);
    assert!(fixture.drive(2, false, |_| panic!()).is_err());
    assert!(fixture.drive(0, false, |_| panic!()).is_err());
    let report = fixture
        .drive(1, false, |input| {
            let mut result = review(&input);
            result["items"][1][1][0][6] = json!("not the actual quote");
            transport(chat(&format!("```json\n{result}\n```")))
        })
        .unwrap();
    assert_eq!(report["stage"], "coordinate");
    assert_eq!(report["trial_required"], false);
    assert_eq!(report["isolated"], 1);
    assert_eq!(report["attempts"][0]["isolated_invalid"], 1);
    let body = fs::read(fixture.attempt(0).join("request-body.json")).unwrap();
    assert_eq!(
        report["budget"]["reserved_tokens"],
        body.len() + 1024 + 8192
    );
    assert_eq!(report["budget"]["known_tokens"], 300);
    pause(&fixture.work).unwrap();
    assert!(fixture.drive(1, false, |_| panic!()).is_err());
    let report = fixture
        .drive(3, true, |input| {
            assert_eq!(input["rows"].as_array().unwrap().len(), 2);
            assert!(!input.to_string().contains("乙类"));
            assert!(!input.to_string().contains("Example category"));
            pause(&fixture.work).unwrap();
            transport(chat(
                &json!({"ticket":input["ticket"], "groups":[]}).to_string(),
            ))
        })
        .unwrap();
    assert_eq!(report["stage"], "plan");
    assert_eq!(report["paused"], true);
    let report = fixture
        .drive(3, true, |input| {
            transport(chat(
                &json!({"ticket":input["ticket"], "topics":[[1,[1,3],[]]]}).to_string(),
            ))
        })
        .unwrap();
    assert_eq!(report["stage"], "ready");
    assert_eq!(report["budget"]["calls"], 3);
    assert_eq!(report["budget"]["known_tokens"], 900);
    assert_eq!(
        fixture.drive(1, false, |_| panic!()).unwrap()["head"],
        report["head"]
    );
    let output = fixture.root.join("fake-output");
    export(&fixture.work, &output).unwrap();
    verify(&fixture.work, &output).unwrap();
}

#[test]
fn fake_live_stops_on_failure_unknown_and_stale_ticket() {
    let fixture = Fixture::new();
    let mut old = Value::Null;
    assert!(
        fixture
            .drive(1, false, |input| {
                old = review(&input);
                let mut response = transport(json!(null));
                response.status = Some(429);
                response
            })
            .is_err()
    );
    let window = fixture.audit().unwrap().window;
    assert_eq!(window.unknown_tokens, window.reserved_tokens);
    assert_eq!(window.unknown_calls, 1);
    assert!(fixture.drive(2, false, |_| panic!()).is_err());
    assert!(
        fixture
            .drive(4, true, |_| transport(chat(&old.to_string())))
            .is_err()
    );
    let audit = fixture.audit().unwrap();
    assert_eq!(audit.attempts[1]["result"], "ticket_mismatch");
    assert_eq!(audit.window.known_tokens, 300);
    assert_eq!(audit.window.calls, 2);
    assert_eq!(audit.state.revision, 0);
    let report = fixture.drive(1, true, success).unwrap();
    assert_eq!(report["budget"]["calls"], 3);
    assert_eq!(report["revision"], 1);
}

#[test]
fn fake_live_rejects_bad_chat_even_with_parseable_inner_reply() {
    let fixture = Fixture::new();
    let prepared = wire::prepare(&fixture.work, &fixture.initial, 1, "fake").unwrap();
    let input: Value = serde_json::from_str(
        serde_json::from_slice::<Value>(&prepared.body).unwrap()["messages"][1]["content"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    let transfer = wire::Transfer {
        status: Some(200),
        complete: true,
        failure: None,
        provider_request_sha256: None,
    };
    let valid = chat(&review(&input).to_string());
    for index in 0..15 {
        let mut bad = valid.clone();
        match index {
            0 => bad["choices"][0]["finish_reason"] = json!("length"),
            1 => bad["choices"] = json!([valid["choices"][0], valid["choices"][0]]),
            2 => bad["usage"]["total_tokens"] = json!(1),
            3 => bad["choices"][0]["message"]["tool_calls"] = json!([]),
            4 => bad["error"] = json!({"type":"refused"}),
            5 => bad["model"] = json!("other"),
            6 => {
                bad["choices"][0]["message"]["content"] = json!(
                    review(&input)
                        .to_string()
                        .replacen("\"items\":", "\"items\":[],\"items\":", 1)
                )
            }
            7 => bad["usage"] = Value::Null,
            8 => bad["choices"][0]["message"]["refusal"] = json!("no"),
            9 => {
                bad["usage"] =
                    json!({"prompt_tokens":100,"completion_tokens":8193,"total_tokens":8293})
            }
            10 => {
                bad.as_object_mut().unwrap().remove("model");
            }
            11 => {
                bad.as_object_mut().unwrap().remove("id");
            }
            12 => bad["object"] = json!("invalid"),
            13 => bad["service_tier"] = json!(false),
            _ => bad["choices"][0]["message"]["content"] = json!("broken"),
        }
        let decision = wire::decide(
            &fixture.initial,
            &prepared,
            &transfer,
            bad.to_string().as_bytes(),
        );
        assert!(decision.envelope.is_none());
        assert_eq!(decision.usage.is_none(), matches!(index, 2 | 7));
        if index == 9 {
            assert_eq!(decision.code, "usage_overrun");
            assert_eq!(decision.usage.unwrap().total_tokens, 8293);
        } else if index >= 10 {
            assert_eq!(decision.usage.unwrap().total_tokens, 300);
        }
    }
}

#[test]
fn fake_live_untrusted_usage_holds_full_reservation() {
    let overrun = r#"{"usage":{"prompt_tokens":0,"completion_tokens":8193,"total_tokens":8193}}"#;
    let check_unknown = |body: &str, complete: bool| {
        let fixture = Fixture::new();
        assert!(
            fixture
                .drive(1, false, |_| {
                    let mut response = transport(Value::Null);
                    response.body = body.as_bytes().to_vec();
                    response.complete = complete;
                    response
                })
                .is_err()
        );
        let audit = fixture.audit().unwrap();
        assert_eq!(audit.state.revision, 0);
        assert_eq!(audit.window.unknown_calls, 1);
        assert_eq!(audit.window.unknown_tokens, audit.window.reserved_tokens);
        assert!(!audit.window.request_overrun);
    };
    check_unknown(overrun, false);
    check_unknown(overrun.trim_end_matches('}'), true);
    check_unknown(&format!("{overrun} null"), true);
    check_unknown(
        &overrun.replace("\"usage\":", "\"usage\":{},\"usage\":"),
        true,
    );
    check_unknown(
        &overrun.replace("\"usage\":", r#""other":{"x":0,"x":1},"usage":"#),
        true,
    );
    for usage in [
        json!({"prompt_tokens":-1,"completion_tokens":8193,"total_tokens":8192}),
        json!({"prompt_tokens":0.0,"completion_tokens":8193,"total_tokens":8193}),
        json!({"prompt_tokens":0,"completion_tokens":8193,"total_tokens":8194}),
        json!({"prompt_tokens":0,"completion_tokens":8192,"total_tokens":8192}),
        json!({"prompt_tokens":u64::MAX,"completion_tokens":1,"total_tokens":0}),
        json!({"prompt_tokens":1,"completion_tokens":2,"total_tokens":3,"prompt_tokens_details":false}),
    ] {
        let mut body = chat("broken");
        body["usage"] = usage;
        check_unknown(&body.to_string(), true);
    }
}

#[test]
fn fake_live_http_error_without_id_accounts_only_valid_usage() {
    let fixture = Fixture::new();
    assert!(
        fixture
            .drive(1, false, |_| {
                let mut response = transport(json!({"usage":chat("broken")["usage"]}));
                response.status = Some(500);
                response
            })
            .is_err()
    );
    let audit = fixture.audit().unwrap();
    assert_eq!(audit.state.revision, 0);
    assert_eq!(audit.attempts[0]["result"], "transport_failed");
    assert_eq!(audit.window.known_tokens, 300);
    assert_eq!(audit.window.unknown_calls, 0);
}

#[test]
fn fake_live_http_error_accounts_usage_without_applying_valid_content() {
    let fixture = Fixture::new();
    assert!(
        fixture
            .drive(1, false, |input| {
                let mut response = success(input);
                response.status = Some(500);
                response
            })
            .is_err()
    );
    let report = recover(&fixture.work, &fixture.initial, &mut fixture.budget()).unwrap();
    assert_eq!(report["revision"], 0);
    assert_eq!(report["attempts"][0]["result"], "transport_failed");
    assert!(report["attempts"][0]["apply_sha256"].is_null());
    assert_eq!(report["budget"]["known_tokens"], 300);
    assert_eq!(report["budget"]["unknown_calls"], 0);
    assert_eq!(report["blocked"], false);
    assert_eq!(report["resume_required"], true);
}

#[test]
fn fake_live_http_error_overrun_blocks_resume_and_other_jobs_after_reopen() {
    for missing_id in [false, true] {
        assert_overrun_after_reopen(500, |body, reserved| {
            if missing_id {
                body.as_object_mut().unwrap().remove("id");
            }
            body["error"] = json!({"type":"refused"});
            body["usage"] = json!({"prompt_tokens":reserved - 8192,
                "completion_tokens":8193,"total_tokens":reserved + 1});
        });
    }
}

#[test]
fn fake_live_overrun_survives_missing_model_or_invalid_details() {
    for missing_model in [false, true] {
        assert_overrun_after_reopen(200, |body, _| {
            body["usage"] = json!({"prompt_tokens":1,"completion_tokens":8193,"total_tokens":8194});
            if missing_model {
                body.as_object_mut().unwrap().remove("model");
            } else {
                body["usage"]["completion_tokens_details"] = json!({"reasoning_tokens":8194});
            }
        });
    }
}

#[test]
fn fake_live_zero_input_output_overrun_blocks_other_jobs_after_reopen() {
    assert_overrun_after_reopen(200, |body, _| {
        body["usage"] = json!({"prompt_tokens":0,"completion_tokens":8193,"total_tokens":8193});
    });
}

fn assert_overrun_after_reopen(status: u16, change: impl Fn(&mut Value, u64)) {
    let fixture = Fixture::new();
    let prepared = wire::prepare(&fixture.work, &fixture.initial, 1, "forecast").unwrap();
    let reserved = prepared.request.reserved_tokens;
    let mut usage = Value::Null;
    assert!(
        fixture
            .drive(1, false, |input| {
                let mut body = chat(&review(&input).to_string());
                change(&mut body, reserved);
                usage = body["usage"].clone();
                let mut response = transport(body);
                response.status = Some(status);
                response
            })
            .is_err()
    );
    let report = recover(&fixture.work, &fixture.initial, &mut fixture.budget()).unwrap();
    assert_eq!(report["revision"], 0);
    assert_eq!(report["attempts"][0]["result"], "usage_overrun");
    assert!(report["attempts"][0]["apply_sha256"].is_null());
    let settled = &report["attempts"][0]["settlement"]["usage"];
    assert_eq!(settled["input_tokens"], usage["prompt_tokens"]);
    assert_eq!(settled["output_tokens"], usage["completion_tokens"]);
    assert_eq!(report["budget"]["reserved_tokens"], reserved);
    assert_eq!(report["budget"]["known_tokens"], usage["total_tokens"]);
    assert_eq!(report["budget"]["unknown_calls"], 0);
    assert_eq!(report["budget"]["available_tokens"], 0);
    assert_eq!(report["request_timeout_seconds"], 300);
    assert_eq!(report["blocked"], true);
    assert!(fixture.drive(1, true, |_| panic!()).is_err());

    let other = Fixture::new();
    assert_ne!(other.initial.job, fixture.initial.job);
    let mut budget = fixture.budget();
    let (window, history) = budget.inspect(&other.initial.job).unwrap();
    assert!(history.is_empty());
    assert!(window.request_overrun);
    let request = wire::prepare(
        &other.work,
        &other.initial,
        1,
        &uuid::Uuid::new_v4().to_string(),
    )
    .unwrap();
    assert!(budget.reserve(&request.request).is_err());
    assert_eq!(fixture.audit().unwrap().window.calls, 1);
}

#[test]
fn fake_live_overrun_is_sealed_and_replayed_without_applying_or_retrying() {
    let fixture = Fixture::new();
    let prepared = wire::prepare(&fixture.work, &fixture.initial, 1, "forecast").unwrap();
    let input_tokens = prepared.body.len() + 1025;
    let total = input_tokens + 8192;
    assert!(
        fixture
            .drive(1, false, |input| {
                let mut response = chat(&review(&input).to_string());
                response["usage"] = json!({"prompt_tokens":input_tokens,
                    "completion_tokens":8192,"total_tokens":total});
                transport(response)
            })
            .is_err()
    );
    let report = recover(&fixture.work, &fixture.initial, &mut fixture.budget()).unwrap();
    assert_eq!(report["revision"], 0);
    assert_eq!(report["blocked"], true);
    assert_eq!(report["budget"]["reserved_tokens"], total - 1);
    assert_eq!(report["budget"]["known_tokens"], total);
    assert_eq!(report["budget"]["unknown_calls"], 0);
    assert_eq!(report["attempts"][0]["result"], "usage_overrun");
    assert!(fixture.drive(1, true, |_| panic!()).is_err());
    assert_eq!(fixture.audit().unwrap().window.calls, 1);
}

#[test]
fn fake_live_rejects_resigned_input_and_offline_apply_before_sending() {
    let fixture = Fixture::new();
    let mut forged = fixture.initial.input.clone();
    forged.candidates[0].text = "unapproved private text".into();
    let work = fixture.root.join("other");
    store::create(&work, &[], forged).unwrap();
    let work = work_root(&work).unwrap();
    assert!(store::authorized(&work, fixture.initial.input.clone()).is_err());
    let request = next(&fixture.work).unwrap().unwrap();
    let input =
        serde_json::from_str(request.body["messages"][1]["content"].as_str().unwrap()).unwrap();
    apply(
        &fixture.work,
        &request.envelope(&review(&input).to_string()).unwrap(),
    )
    .unwrap();
    assert!(fixture.drive(1, false, |_| panic!()).is_err());
    assert!(fixture.drive(1, true, |_| panic!()).is_err());
    assert_eq!(
        fixture
            .budget()
            .inspect(&fixture.initial.job)
            .unwrap()
            .0
            .calls,
        0
    );
}

#[test]
fn fake_live_recovers_only_sealed_response_once() {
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
    let pending = fixture.audit().unwrap();
    assert!(pending.retry);
    assert_eq!(
        pending.window.pending_tokens,
        prepared.request.reserved_tokens
    );
    assert!(fixture.drive(5, true, |_| panic!()).is_err());
    let body: Value = serde_json::from_slice(&prepared.body).unwrap();
    let input = serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
    audit::finish(
        &fixture.initial,
        &mut budget,
        &prepared,
        &directory,
        success(input),
        SYNTHETIC,
    )
    .unwrap();
    assert!(fixture.audit().unwrap().missing.is_some());
    assert!(fixture.drive(1, true, |_| panic!()).is_err());
    for _ in 0..2 {
        let report = recover(&fixture.work, &fixture.initial, &mut fixture.budget()).unwrap();
        assert_eq!(report["revision"], 1);
        assert_eq!(report["budget"]["calls"], 1);
        assert_eq!(report["budget"]["known_tokens"], 300);
    }
    for name in ["response.bin", "request-body.json", "receipt.json"] {
        let path = directory.join(name);
        let original = fs::read(&path).unwrap();
        fs::write(&path, b"{}").unwrap();
        assert!(fixture.drive(1, false, |_| panic!()).is_err());
        assert!(recover(&fixture.work, &fixture.initial, &mut budget).is_err());
        fs::write(&path, original).unwrap();
    }
}

#[test]
fn fake_live_echo_never_saves_original_or_grants_a_retry() {
    let fixture = Fixture::new();
    assert!(
        fixture
            .drive(1, false, |_| transport(chat(
                "synthetic-only-\\u0070laceholder"
            )))
            .is_err()
    );
    assert!(!fixture.attempt(0).join("response.bin").exists());
    let audit = fixture.audit().unwrap();
    assert_eq!(audit.window.unknown_calls, 1);
    assert_eq!(audit.attempts[0]["transfer"]["failure"], "credential_echo");
    assert!(fixture.drive(1, false, |_| panic!()).is_err());
    let attempt = wire::prepare(
        &fixture.work,
        &fixture.initial,
        1,
        &uuid::Uuid::new_v4().to_string(),
    )
    .unwrap();
    assert!(audit::start(&fixture.work, &attempt, "Example category").is_err());
}

#[test]
fn fake_live_lock_and_paused_before_permission_preserve_reservation() {
    let fixture = Fixture::new();
    let lock_guard = lock(&fixture.work).unwrap();
    assert!(fixture.drive(1, false, |_| panic!()).is_err());
    drop(lock_guard);
    let mut budget = fixture.budget();
    let result = drive(
        &fixture.work,
        &fixture.initial,
        &mut budget,
        1,
        None,
        SYNTHETIC,
        |_, start| {
            pause(&fixture.work).unwrap();
            start(&|| Ok(()))?;
            panic!("sent after pause")
        },
    );
    assert!(result.is_err());
    let audit = fixture.audit().unwrap();
    assert_eq!(audit.window.pending_calls, 1);
    assert_eq!(audit.window.calls, 1);
    files::write(&fixture.attempt(0).join("receipt.json"), b"{}").unwrap();
    let report = recover(&fixture.work, &fixture.initial, &mut budget).unwrap();
    assert_eq!(report["revision"], 0);
    assert_eq!(report["attempts"][0]["result"], "unsealed");
    assert_eq!(report["trial_required"], true);
    assert_eq!(report["unsealed_response"], false);
    let (pending, before) = budget.inspect(&fixture.initial.job).unwrap();
    assert_eq!(before[0].state, BudgetAttemptState::Reserved);
    assert!(fixture.drive(5, true, |_| panic!()).is_err());
    assert!(paused(&fixture.work).unwrap());
    assert_eq!(fixture.audit().unwrap().window.calls, 1);
    // No permission was committed. Explicit resume may make a fresh
    // reservation, but must neither release nor reuse the original one.
    let resumed = fixture.drive(1, true, success).unwrap();
    assert_eq!(resumed["budget"]["calls"], 2);
    assert_eq!(resumed["trial_required"], false);
    let (window, after) = budget.inspect(&fixture.initial.job).unwrap();
    assert_eq!(after.len(), 2);
    assert_eq!(after[0], before[0]);
    assert_ne!(
        after[1].request.key.request_id,
        after[0].request.key.request_id
    );
    assert_eq!(window.pending_calls, 1);
    assert_eq!(window.pending_tokens, pending.pending_tokens);
}

#[test]
fn fake_live_rechecks_pause_and_deadline_after_permission_commit() {
    for pause_at_commit in [true, false] {
        let fixture = Fixture::new();
        let checks = std::cell::Cell::new(0);
        let mut sends = 0;
        let result = drive(
            &fixture.work,
            &fixture.initial,
            &mut fixture.budget(),
            1,
            None,
            SYNTHETIC,
            |_, start| {
                let failure = start(&|| {
                    checks.set(checks.get() + 1);
                    if pause_at_commit {
                        pause(&fixture.work).unwrap();
                    } else if checks.get() > 1 {
                        return Err(ProjectError::new("EXTRACT_TIMEOUT", 3, "模拟超时。"));
                    }
                    Ok(())
                })
                .err();
                if failure.is_none() {
                    sends += 1;
                }
                Ok(TransportResult {
                    status: None,
                    request_id: None,
                    body: Vec::new(),
                    complete: false,
                    attempts: sends,
                    failure,
                })
            },
        );
        assert_eq!(sends, 0);
        assert_eq!(checks.get(), if pause_at_commit { 1 } else { 2 });
        assert!(result.unwrap_err().to_string().contains("预留保持未决"));
        let audit = fixture.audit().unwrap();
        assert!(audit.retry && audit.trial_required);
        assert_eq!(audit.attempts[0]["result"], "unsealed");
        let (pending, before) = fixture.budget().inspect(&fixture.initial.job).unwrap();
        assert_eq!(before.len(), 1);
        assert_eq!(before[0].state, BudgetAttemptState::Sent);
        assert!(before[0].settlement.is_none());
        assert_eq!(pending.pending_calls, 1);
        assert_eq!(pending.pending_tokens, before[0].request.reserved_tokens);
        // In this test we saw zero sends. After restart the authority only
        // knows that permission was committed and no settlement followed.
        let report = audit.report(&fixture.work).unwrap();
        assert_eq!(report["blocked"], true);
        assert_eq!(report["unsealed_response"], true);
        assert_eq!(report["budget"]["available_tokens"], 0);
        assert!(fixture.drive(2, true, |_| panic!()).is_err());
        let error = fixture
            .drive(1, true, |_| panic!("unexpected send"))
            .unwrap_err();
        assert!(error.to_string().contains("未结算"));
        assert_eq!(
            fixture.audit().unwrap().report(&fixture.work).unwrap(),
            report
        );
        let (window, after) = fixture.budget().inspect(&fixture.initial.job).unwrap();
        assert_eq!(after, before);
        assert_eq!(window.pending_calls, 1);
        assert_eq!(window.pending_tokens, pending.pending_tokens);
    }
}

#[test]
fn fake_live_resume_captures_before_revalidation_even_when_retry_was_not_paused() {
    let fixture = Fixture::new();
    assert!(fixture.drive(1, false, |_| transport(json!(null))).is_err());
    let before = fixture.audit().unwrap().report(&fixture.work).unwrap();
    assert_eq!(before["resume_required"], true);
    assert_eq!(before["paused"], false);
    assert_eq!(before["pause_revision"], 0);
    let (initial, observed) = authorize(&fixture.work, Intent::Resume(None), || {
        assert_eq!(pause(&fixture.work)?["pause_revision"], 1);
        Ok(fixture.initial.input.clone())
    })
    .unwrap();
    assert_eq!(observed, Some(0));
    let error = drive(
        &fixture.work,
        &initial,
        &mut fixture.budget(),
        1,
        observed,
        SYNTHETIC,
        |_, _| panic!("sent after pause during source validation"),
    )
    .unwrap_err();
    assert!(error.to_string().contains("暂停版本"));
    let after = fixture.audit().unwrap().report(&fixture.work).unwrap();
    assert_eq!(after["paused"], true);
    assert_eq!(after["pause_revision"], 1);
    assert_eq!(after["budget"], before["budget"]);
    assert_eq!(after["head"], before["head"]);
}

#[test]
fn fake_live_repeated_pause_while_locked_invalidates_queued_and_observed_resumes() {
    let fixture = Fixture::new();
    assert_eq!(pause(&fixture.work).unwrap()["pause_revision"], 1);
    let guard = lock(&fixture.work).unwrap();
    let (initial, observed) = authorize(&fixture.work, Intent::Resume(Some(1)), || {
        Ok(fixture.initial.input.clone())
    })
    .unwrap();
    assert_eq!(pause(&fixture.work).unwrap()["pause_revision"], 2);
    assert_eq!(pause(&fixture.work).unwrap()["pause_revision"], 3);
    drop(guard);
    assert!(authorize(&fixture.work, Intent::Resume(Some(1)), || panic!()).is_err());
    let error = drive(
        &fixture.work,
        &initial,
        &mut fixture.budget(),
        1,
        observed,
        SYNTHETIC,
        |_, _| panic!("sent after repeated pause"),
    )
    .unwrap_err();
    assert!(error.to_string().contains("暂停版本"));
    let report = fixture.audit().unwrap().report(&fixture.work).unwrap();
    assert_eq!(report["paused"], true);
    assert_eq!(report["pause_revision"], 3);
    assert_eq!(report["revision"], 0);
    assert_eq!(report["budget"]["calls"], 0);
    assert_eq!(report["budget"]["reserved_tokens"], 0);
    let resumed = fixture.drive(1, true, success).unwrap();
    assert_eq!(resumed["paused"], false);
    assert_eq!(resumed["pause_revision"], 4);
    assert_eq!(resumed["budget"]["calls"], 1);
}

#[test]
fn fake_live_legacy_marker_requires_matching_resume_and_conflicts_fail_closed() {
    let fixture = Fixture::new();
    let marker = fixture.work.join("live.pause");
    files::write(&marker, &[]).unwrap();
    assert!(fixture.drive(1, false, |_| panic!()).is_err());
    assert!(authorize(&fixture.work, Intent::Resume(Some(0)), || panic!()).is_err());
    let report = fixture.audit().unwrap().report(&fixture.work).unwrap();
    assert_eq!(report["paused"], true);
    assert_eq!(report["pause_revision"], 1);
    assert_eq!(report["budget"]["calls"], 0);
    let resumed = fixture.drive(1, true, success).unwrap();
    assert_eq!(resumed["pause_revision"], 2);
    assert_eq!(resumed["paused"], false);
    assert!(!marker.exists());
    files::write(&marker, &[]).unwrap();
    assert!(fixture.drive(1, true, |_| panic!()).is_err());
    assert!(marker.exists());
    assert_eq!(pause(&fixture.work).unwrap()["pause_revision"], 3);
    assert!(paused(&fixture.work).unwrap());
    assert!(!marker.exists());
    assert_eq!(fixture.audit().unwrap().window.calls, 1);
}

#[test]
fn fake_live_busy_projection_does_not_delay_initial_resume_observation() {
    let fixture = Fixture::new();
    let db = Connection::open(fixture.work.join("draft.sqlite")).unwrap();
    db.execute_batch("BEGIN EXCLUSIVE").unwrap();
    assert!(authorize(&fixture.work, Intent::Resume(None), || panic!()).is_err());
    db.execute_batch("ROLLBACK").unwrap();
    assert_eq!(fixture.audit().unwrap().window.calls, 0);
}

#[test]
fn fake_live_copied_job_cannot_fork_authorized_history() {
    let fixture = Fixture::new();
    fixture.drive(1, false, success).unwrap();
    let copy = fixture.root.join("second-work");
    fs::create_dir(&copy).unwrap();
    for name in ["draft.sqlite", "draft.v1"] {
        fs::copy(fixture.work.join(name), copy.join(name)).unwrap();
    }
    let attempt = fixture.attempt(0);
    let destination = copy.join(attempt.file_name().unwrap());
    fs::create_dir(&destination).unwrap();
    for name in ["request-body.json", "response.bin", "receipt.json"] {
        fs::copy(attempt.join(name), destination.join(name)).unwrap();
    }
    let copy = work_root(&copy).unwrap();
    let initial = store::authorized(&copy, fixture.initial.input.clone()).unwrap();
    assert!(audit::load(&copy, &initial, &mut fixture.budget()).is_err());
    assert_eq!(fixture.audit().unwrap().window.calls, 1);
}

#[test]
fn fake_live_does_not_accept_generic_commands_or_call_a_service() {
    assert!(
        execute(&[
            "run".into(),
            "work".into(),
            "1".into(),
            "request.json".into()
        ])
        .is_err()
    );
    assert!(execute(&["extract".into()]).is_err());
    let with_revision = |action: &str, revision: &str| {
        execute(&[
            action.into(),
            "work".into(),
            "1".into(),
            "main".into(),
            "overlap".into(),
            "--pause-revision".into(),
            revision.into(),
        ])
        .unwrap_err()
        .to_string()
    };
    assert_eq!(with_revision("resume", "0"), "仅允许 Windows 原生生产通道");
    assert_eq!(with_revision("run", "0"), HELP);
    for revision in ["", "-1", "+1", "1.2", "9223372036854775808"] {
        assert_eq!(with_revision("resume", revision), "暂停版本无效");
    }
    assert!(
        execute(&[
            "run".into(),
            "work".into(),
            "1".into(),
            "main".into(),
            "overlap".into()
        ])
        .is_err()
    );
    let script = include_str!("../../../../../scripts/invoke_compile_credential.ps1");
    assert!(script.contains("@($Binary,'compile','run',$selectedProject,$RunId)"));
    assert!(script.contains("@($Binary,'draft','live',$DraftLive.ToLowerInvariant(),$selectedProject,[string]$Limit,$main,$overlap)"));
    assert!(script.contains("[ValidateSet('run','resume')]"));
    assert!(script.contains("[ValidateRange(1,48)]"));
    assert!(script.contains("[Parameter(ParameterSetName='Draft')][string]$PauseRevision"));
    assert!(script.contains("$DraftLive -ne 'resume'"));
    assert!(script.contains("@('--pause-revision',[string][long]$PauseRevision)"));
}

#[test]
#[ignore = "requires the two explicitly authorized read-only B20 historical projects"]
fn approved_sources_offline_only() {
    let main = PathBuf::from(std::env::var_os("B20_MAIN_PROJECT").unwrap());
    let overlap = PathBuf::from(std::env::var_os("B20_OVERLAP_PROJECT").unwrap());
    let snapshot = Snapshot::approved(&main, &overlap).unwrap();
    assert!(snapshot.physical_pages().unwrap().into_iter().eq(34..=56));
    let batches = review::batches(&snapshot).unwrap();
    assert_eq!(
        batches.iter().map(|batch| batch.rows.len()).sum::<usize>(),
        454
    );
    assert!(batches.len() + 2 <= DRAFT_BATCH_LIMIT as usize);
    println!(
        "pinned counts={} review_batches={}",
        snapshot.counts(),
        batches.len()
    );
}
