use super::*;
use rusqlite::Connection;
use std::path::PathBuf;

#[test]
#[ignore = "run scripts/b20/replay_r01.py with the original five-page artifacts"]
fn five_pages() {
    let root = PathBuf::from(std::env::var_os("B20_R01_FIXTURES").unwrap());
    assert_eq!(root.canonicalize().unwrap(), root);
    assert_eq!(root.parent(), Some(Path::new("/tmp")));
    assert!(
        root.file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("noetome-b20-r01-")
    );
    let project = root.join("project");
    let info = project::initialize(&project).unwrap();
    let corpus = project.join(".noetome-corpus");
    fs::rename(root.join("corpus"), &corpus).unwrap();
    let database = Connection::open(corpus.join("corpus.sqlite")).unwrap();
    database
        .execute("INSERT INTO metadata VALUES(1,?1,1)", [&info.project_id])
        .unwrap();
    drop(database);
    let index: Value =
        serde_json::from_slice(&read_artifact(&root.join("index.json"), 65536).unwrap()).unwrap();
    let source: SourceScope = serde_json::from_value(index["scope"].clone()).unwrap();
    let config = CompileConfig {
        schema_version: 1,
        endpoint: "https://ai-ext.diesw.tech/v1/chat/completions".into(),
        model: "DeepSeek-Flash".into(),
        credential_env: "NOETOME_DIESW_API_KEY".into(),
        credential_mode: Some("env".into()),
        reasoning_effort: Some("none".into()),
        transport_mode: "live".into(),
        usage_ledger: root.join("synthetic.usage.json"),
        max_chunk_bytes: 6000,
        max_output_tokens: 8192,
        request_timeout_ms: 60000,
        request_strategy_version: Some(6),
    };
    let synthetic = json!({"schema_version":1,"approved_total_tokens":1000000,"accounted_tokens":0,
        "pending_reserved_tokens":0,"remaining_tokens":1000000,"model_attempts":0,"records":[],
        "updated_at":"2026-12-12T00:00:00Z"});
    save_artifact(
        &config.usage_ledger,
        &serde_json::to_vec(&synthetic).unwrap(),
    )
    .unwrap();
    let mut budget = BudgetAuthority::migrate(&config.usage_ledger).unwrap();
    let store = Store::create(&project).unwrap();
    let run = store
        .create_run(&config, std::slice::from_ref(&source))
        .unwrap();
    let mut hold = 0;
    for item in index["attempts"].as_array().unwrap() {
        let number = item["page_number"].as_u64().unwrap() as u32;
        let unit: Unit = serde_json::from_slice(
            &read_artifact(&root.join(format!("{number}.unit")), 65536).unwrap(),
        )
        .unwrap();
        assert_eq!(unit.unit_id, item["unit_id"]);
        let page =
            corpus::page_revision(&project, &source.source_id, number, &unit.page_sha256).unwrap();
        if item["attempt_no"] == 1 {
            store
                .save_page(
                    &run,
                    &source,
                    number,
                    &unit.page_sha256,
                    &unit.source_status,
                    vec![unit.clone()],
                    page["issues"].as_array().unwrap().clone(),
                )
                .unwrap();
        } else {
            store.retry_failed(&run).unwrap();
        }
        let request = item["request_id"].as_str().unwrap();
        assert_eq!(uuid::Uuid::parse_str(request).unwrap().to_string(), request);
        let original = root.join(request);
        let body = read_artifact(&original.join("request-body.json"), 256 << 10).unwrap();
        let prepared = provider::prepare_with_source_page(
            store.project_id(),
            &run,
            request,
            &unit,
            &config,
            &[],
            &page,
        )
        .unwrap();
        assert!(body == prepared.body);
        let request_sha256 = item["request_sha256"].as_str().unwrap();
        assert_eq!(sha256(&body), request_sha256);
        let attempt = store
            .begin_attempt(&run, &unit, request, request_sha256)
            .unwrap();
        assert_eq!(attempt.attempt_no, item["attempt_no"]);
        let directory = store.attempt_directory(&run, &attempt).unwrap();
        save_artifact(&directory.join("request-body.json"), &body).unwrap();
        let reserved_tokens = body.len() as u64 + 1024 + config.max_output_tokens;
        budget
            .reserve(&BudgetRequest {
                key: key(&run, &attempt),
                request_sha256: request_sha256.into(),
                reserved_tokens,
            })
            .unwrap();
        budget.mark_sent(&key(&run, &attempt)).unwrap();
        if item["state"] == "failed" {
            assert!(item["receipt_sha256"].is_null() && item["response_sha256"].is_null());
            assert!(!original.join("receipt.json").try_exists().unwrap());
            assert!(!original.join("response.bin").try_exists().unwrap());
            hold = reserved_tokens;
            recover_without_receipt(&store, &run, &mut budget, &attempt, &directory).unwrap();
            assert_eq!(budget.status().unwrap().pending_reserved_tokens, hold);
            assert_eq!(store.consecutive_failures(&run).unwrap(), 1);
            assert!(store.attempts_needing_recovery(&run).unwrap().is_empty());
            continue;
        }
        for (name, pin) in [
            ("response.bin", "response_sha256"),
            ("receipt.json", "receipt_sha256"),
        ] {
            let bytes = read_artifact(&original.join(name), 1 << 20).unwrap();
            assert_eq!(sha256(&bytes), item[pin]);
            save_artifact(&directory.join(name), &bytes).unwrap();
        }
        finish(
            &project,
            &run,
            &store,
            &config,
            &mut budget,
            &unit,
            &attempt,
            "",
        )
        .unwrap();
    }
    finish_run(&store, &run).unwrap();
    let paid = budget.status().unwrap();
    assert!(hold > 0 && paid.pending_reserved_tokens == hold && paid.model_attempts == 6);
    drop(store);
    let summary = status(&project, &run).unwrap();
    assert_eq!(
        (
            summary.dispositions,
            summary.atoms,
            summary.rejected_candidates
        ),
        (46, 41, 5)
    );
    assert_eq!(
        (
            summary.units_confirmed,
            summary.units_failed,
            summary.ir_revision
        ),
        (5, 0, 5)
    );
    assert_eq!(summary.status, "needs_review");
    assert_eq!(
        query(&project, &run, "issues", 0, 2, "COMPILE_PARTIAL_REJECTION").unwrap()["total"],
        2
    );
    assert_eq!(
        query(&project, &run, "dispositions", 0, 5, "rejected").unwrap()["total"],
        5
    );
    export(&project, &run, &root.join("vault")).unwrap();
    assert_eq!(budget.status().unwrap(), paid);
}
