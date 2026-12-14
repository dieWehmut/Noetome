use super::*;
use crate::domain::LEGACY_PLAIN_TEXT;
use rusqlite::{Connection, OpenFlags, params};
use serde::Deserialize;
use std::{cell::RefCell, collections::BTreeMap, path::PathBuf};

const INDEX_SHA: &str = "8fdcb7c6bb7920c94ad8bded963037ec9d88a8315efd0790f7dc1297641c6364";
const OLD_PROMPT_SHA: &str = "f71c4ec02a6278814658ccddec3d098b2c1401ef89e598e36d16fc1c2c80f0d8";
const OLD_MODEL: &str = "deepseek-flash";

thread_local! {
    static OLD_POLICY: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
}

pub(super) fn apply_historical_policy(request_id: &str, payload: &mut Value) {
    OLD_POLICY.with_borrow(|policy| {
        if let Some((request, instruction)) = policy {
            assert_eq!(request, request_id);
            assert_eq!(sha256(instruction.as_bytes()), OLD_PROMPT_SHA);
            assert_eq!(payload["model"], "DeepSeek-Flash");
            payload["model"] = json!(OLD_MODEL);
            payload["messages"][0]["content"] = json!(instruction);
        }
    });
}

#[derive(Deserialize)]
struct Index {
    scope_sha256: String,
    pages: Vec<Page>,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Page {
    number: u32,
    page_sha256: String,
    units_sha256: String,
}

#[derive(Deserialize)]
struct Case {
    stratum: String,
    unit_id: String,
    request_id: String,
    page: u32,
    ordinal: usize,
    request_sha256: String,
    receipt_sha256: String,
    response_sha256: String,
    response_bytes: u64,
    failure_code: Option<String>,
}

fn pinned(path: &Path, limit: u64, expected: &str) -> Vec<u8> {
    let bytes = read_artifact(path, limit).unwrap();
    assert_eq!(sha256(&bytes), expected, "artifact SHA: {path:?}");
    bytes
}

fn config(root: &Path) -> CompileConfig {
    CompileConfig {
        schema_version: 1,
        endpoint: "https://ai-ext.diesw.tech/v1/chat/completions".into(),
        model: "DeepSeek-Flash".into(),
        credential_env: "NOETOME_DIESW_API_KEY".into(),
        credential_mode: Some("env".into()),
        reasoning_effort: Some("none".into()),
        transport_mode: "live".into(),
        usage_ledger: root.join("synthetic.usage.json"),
        max_chunk_bytes: 768,
        max_output_tokens: 8192,
        request_timeout_ms: 60000,
        request_strategy_version: Some(6),
    }
}

fn isolated_run(project: &Path, config: &CompileConfig, index: &Index) -> (Store, String) {
    let root = project.parent().unwrap();
    let scope: SourceScope = serde_json::from_slice(&pinned(
        &root.join("scope.json"),
        65536,
        &index.scope_sha256,
    ))
    .unwrap();
    let info = project::initialize(project).unwrap();
    let corpus = project.join(".noetome-corpus");
    let source = corpus.join(&scope.source_id);
    fs::create_dir(&corpus).unwrap();
    fs::create_dir(&source).unwrap();
    let original = root.join("source.pdf");
    project::checked_file(&original).unwrap();
    assert_eq!(fs::metadata(&original).unwrap().len(), scope.byte_length);
    fs::rename(original, source.join("raw.pdf")).unwrap();
    let database = Connection::open(corpus.join("corpus.sqlite")).unwrap();
    database.execute_batch("
        CREATE TABLE metadata(singleton INTEGER PRIMARY KEY,project_id TEXT,schema_version INTEGER);
        CREATE TABLE sources(source_id TEXT PRIMARY KEY,display_name TEXT,content_sha256 TEXT,byte_length INTEGER,
                             status TEXT,page_count INTEGER,created_at TEXT,error_code TEXT,error_message TEXT);
        CREATE TABLE pages(source_id TEXT,page_number INTEGER,status TEXT,page_json TEXT,page_sha256 TEXT,
                           PRIMARY KEY(source_id,page_number));
        PRAGMA application_id=1313817424; PRAGMA user_version=1;").unwrap();
    database
        .execute("INSERT INTO metadata VALUES(1,?1,1)", [&info.project_id])
        .unwrap();
    database
        .execute(
            "INSERT INTO sources VALUES(?1,'offline.pdf',?2,?3,'needs_review',?4,?5,NULL,NULL)",
            params![
                scope.source_id,
                scope.source_sha256,
                i64::try_from(scope.byte_length).unwrap(),
                scope.physical_pages,
                info.created_at
            ],
        )
        .unwrap();
    for page in &index.pages {
        let raw = pinned(
            &root.join(format!("{}.page", page.number)),
            4 << 20,
            &page.page_sha256,
        );
        let data: Value = serde_json::from_slice(&raw).unwrap();
        database
            .execute(
                "INSERT INTO pages VALUES(?1,?2,?3,?4,?5)",
                params![
                    scope.source_id,
                    page.number,
                    data["status"].as_str().unwrap(),
                    std::str::from_utf8(&raw).unwrap(),
                    page.page_sha256
                ],
            )
            .unwrap();
    }
    drop(database);
    let store = Store::create(project).unwrap();
    let run = store
        .create_run(config, std::slice::from_ref(&scope))
        .unwrap();
    for page in &index.pages {
        let units: Vec<Unit> = serde_json::from_slice(&pinned(
            &root.join(format!("{}.units", page.number)),
            1 << 20,
            &page.units_sha256,
        ))
        .unwrap();
        for case in index.cases.iter().filter(|case| case.page == page.number) {
            assert_eq!(units[case.ordinal].unit_id, case.unit_id);
        }
        let status = units[0].source_status.clone();
        store
            .save_page(
                &run,
                &scope,
                page.number,
                &page.page_sha256,
                &status,
                units,
                vec![],
            )
            .unwrap();
    }
    (store, run)
}

fn check_request(case: &Case, current: &[u8], saved: &[u8]) -> String {
    let original: Value = serde_json::from_slice(saved).unwrap();
    let mut rebuilt: Value = serde_json::from_slice(current).unwrap();
    assert_eq!(original["model"], OLD_MODEL);
    assert_eq!(rebuilt["model"], "DeepSeek-Flash");
    assert!(OLD_MODEL.eq_ignore_ascii_case(rebuilt["model"].as_str().unwrap()));
    let input = original["messages"][1]["content"].as_str().unwrap();
    assert!(
        rebuilt["messages"][1]["content"] == input,
        "{} user bytes",
        case.unit_id
    );
    let user: Value = serde_json::from_str(input).unwrap();
    assert_eq!(user["request_id"], case.request_id);
    assert!(!user["source_lines"].as_array().unwrap().is_empty());
    let instruction = original["messages"][0]["content"].as_str().unwrap();
    assert_eq!(sha256(instruction.as_bytes()), OLD_PROMPT_SHA);
    assert_eq!(
        rebuilt["messages"][0]["content"],
        compact_evidence::INDEXED_INSTRUCTION
    );
    rebuilt["messages"][0]["content"] = json!(instruction);
    rebuilt["model"] = json!(OLD_MODEL);
    assert!(
        serde_json::to_vec(&rebuilt).unwrap() == saved,
        "{} envelope",
        case.unit_id
    );
    instruction.to_owned()
}

fn check_legacy_decode(case: &Case, response: &[u8], prepared: &provider::Prepared) {
    LEGACY_PLAIN_TEXT.set(true);
    let legacy = provider::decode(response, prepared, &case.request_id);
    LEGACY_PLAIN_TEXT.set(false);
    match case.stratum.as_str() {
        "S3" => assert!(legacy.unwrap().atoms.is_empty()),
        "S6" => assert!(!legacy.unwrap().atoms.is_empty()),
        _ => {
            let failure = legacy.err().expect("legacy decode unexpectedly succeeded");
            assert_eq!(Some(failure.code()), case.failure_code.as_deref());
            if case.stratum == "S5" {
                assert_eq!(failure.code(), "EXTRACT_KNOWLEDGE");
                println!("S5 legacy RED {} {}", case.unit_id, failure.code());
            }
        }
    }
}

struct Replay<'a> {
    project: &'a Path,
    store: Store,
    run: String,
    config: CompileConfig,
    budget: BudgetAuthority,
    database: Connection,
    prompt_drift: usize,
    t02: BTreeMap<String, (usize, String)>,
}

impl Replay<'_> {
    fn t02_preflight(&mut self, case: &Case, unit: &Unit, page: &Value, saved: &[u8]) {
        assert!(
            OLD_POLICY.with_borrow(|policy| policy.is_none()),
            "{} T02 policy order",
            case.unit_id
        );
        let mut config = self.config.clone();
        config.reasoning_effort = Some("max".into());
        config.request_timeout_ms = 300_000;
        let probe = provider::prepare_with_source_page(
            self.store.project_id(),
            &self.run,
            &case.request_id,
            unit,
            &config,
            &[],
            page,
        )
        .unwrap();
        let original: Value = serde_json::from_slice(saved).unwrap();
        let rebuilt: Value = serde_json::from_slice(&probe.body).unwrap();
        let original_user = original["messages"][1]["content"].as_str().unwrap();
        assert!(
            rebuilt["messages"][1]["content"] == original_user,
            "{} T02 user bytes",
            case.unit_id
        );
        assert!(
            rebuilt["max_tokens"].as_u64() == Some(8192),
            "{} T02 max_tokens",
            case.unit_id
        );
        assert!(
            rebuilt["thinking"]["type"] == "enabled",
            "{} T02 thinking",
            case.unit_id
        );
        assert!(
            rebuilt["enable_thinking"].as_bool() == Some(true),
            "{} T02 enable_thinking",
            case.unit_id
        );
        assert!(
            rebuilt["reasoning_effort"] == "max",
            "{} T02 reasoning_effort",
            case.unit_id
        );
        assert!(
            rebuilt["model"] == "DeepSeek-Flash",
            "{} T02 model",
            case.unit_id
        );
        assert!(
            probe.body.len() <= 8455,
            "{} T02 request bytes",
            case.unit_id
        );
        assert!(
            self.t02
                .insert(
                    case.unit_id.clone(),
                    (probe.body.len(), sha256(&probe.body))
                )
                .is_none(),
            "{} T02 duplicate unit",
            case.unit_id
        );
    }

    fn replay(&mut self, case: &Case) {
        let request = &case.request_id;
        let unit = self.store.unit(&self.run, &case.unit_id).unwrap();
        let page = corpus::page_revision(
            self.project,
            &unit.source_id,
            unit.page_number,
            &unit.page_sha256,
        )
        .unwrap();
        let directory = self.project.parent().unwrap().join(request);
        let body = pinned(
            &directory.join("request-body.json"),
            256 << 10,
            &case.request_sha256,
        );
        let raw = pinned(&directory.join("receipt.json"), 65536, &case.receipt_sha256);
        let response = pinned(
            &directory.join("response.bin"),
            1 << 20,
            &case.response_sha256,
        );
        let receipt: provider::Receipt = serde_json::from_slice(&raw).unwrap();
        assert_eq!(receipt.network_attempts, 1);
        assert_eq!(receipt.response_bytes, case.response_bytes);
        assert_eq!(response.len() as u64, case.response_bytes);
        if case.stratum == "S1" {
            assert!(receipt.status.is_none() && !receipt.complete && response.is_empty());
            assert_eq!(receipt.failure_code.as_deref(), Some("EXTRACT_TIMEOUT"));
        } else {
            assert!(receipt.status == Some(200) && receipt.complete && !response.is_empty());
            assert!(receipt.failure_code.is_none());
        }
        self.t02_preflight(case, &unit, &page, &body);
        let prepare = || {
            provider::prepare_with_source_page(
                self.store.project_id(),
                &self.run,
                request,
                &unit,
                &self.config,
                &[],
                &page,
            )
            .unwrap()
        };
        let instruction = check_request(case, &prepare().body, &body);
        self.prompt_drift += usize::from(instruction != compact_evidence::INDEXED_INSTRUCTION);
        if case.stratum == "S4" {
            let anchors = indexed_anchors::build(&unit, &page).unwrap();
            assert_eq!(anchors.len(), 2);
            let content = crate::extraction_api_wire::chat_candidate_value(&response).unwrap();
            let evidence = &content["atoms"][0]["evidence"][0];
            assert_eq!(evidence["first"], 1);
            assert_eq!(evidence["last"], 2);
            let error = indexed_anchors::span(&anchors, 1, 2).unwrap_err();
            assert_eq!(error.code(), "COMPILE_EVIDENCE");
            assert!(error.to_string().contains("覆盖整个片段"));
        }
        let attempt = self
            .store
            .begin_attempt(&self.run, &unit, request, &case.request_sha256)
            .unwrap();
        let path = self.store.root.join(&attempt.directory);
        save_artifact(&path.join("request-body.json"), &body).unwrap();
        save_artifact(&path.join("response.bin"), &response).unwrap();
        save_artifact(&path.join("receipt.json"), &raw).unwrap();
        let key = key(&self.run, &attempt);
        self.budget
            .reserve(&BudgetRequest {
                key: key.clone(),
                request_sha256: case.request_sha256.clone(),
                reserved_tokens: body.len() as u64 + 1024 + self.config.max_output_tokens,
            })
            .unwrap();
        self.budget.mark_sent(&key).unwrap();
        let mut recover = || {
            finish(
                self.project,
                &self.run,
                &self.store,
                &self.config,
                &mut self.budget,
                &unit,
                &attempt,
                "",
            )
        };
        if case.stratum == "S5" {
            let error = recover().unwrap_err();
            assert_eq!(error.code(), "COMPILE_REQUEST_CHANGED");
            println!("S5 current policy {}", error.code());
        }
        OLD_POLICY.set(Some((request.clone(), instruction)));
        let historical = prepare();
        assert!(historical.body == body, "{} historical bytes", case.unit_id);
        if case.stratum != "S1" {
            check_legacy_decode(case, &response, &historical);
        }
        let outcome = recover();
        OLD_POLICY.set(None);
        let (state, status, issue, batches): (String, String, Option<String>, u32) = self.database.query_row(
            "SELECT a.state,u.status,i.code,(SELECT count(*) FROM batches b WHERE b.request_id=a.request_id
                AND b.run_id=u.run_id AND b.unit_id=u.unit_id) FROM attempts a JOIN units u USING(run_id,unit_id)
                LEFT JOIN issues i ON i.run_id=u.run_id AND i.scope='unit:'||u.unit_id
                WHERE a.run_id=?1 AND a.request_id=?2 AND u.unit_id=?3 AND a.receipt_sha256=?4",
            params![self.run,request,case.unit_id,case.receipt_sha256],
            |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?)),
        ).unwrap();
        let expected = match case.stratum.as_str() {
            "S1" => Some("EXTRACT_TIMEOUT"),
            "S2" => Some("EXTRACT_API_INCOMPLETE"),
            "S3" => Some("COMPILE_NO_ATOMS"),
            "S4" => Some("COMPILE_EVIDENCE"),
            "S5" | "S6" => None,
            _ => panic!("unknown stratum"),
        };
        let expected_error = match case.stratum.as_str() {
            "S1" => Some("COMPILE_REQUEST_FAILED"),
            "S2" | "S4" => Some("COMPILE_CANDIDATE_FAILED"),
            _ => None,
        };
        assert_eq!(
            outcome.as_ref().err().map(ProjectError::code),
            expected_error,
            "{request}"
        );
        assert_eq!(issue.as_deref(), expected, "{request}");
        if expected.is_some() {
            assert_eq!(issue, case.failure_code);
            assert!(state == "failed" && status == "failed" && batches == 0);
        } else {
            assert!(state == "accepted" && status == "confirmed" && batches == 1);
        }
        println!(
            "B20_CASE {} {} {} {}",
            case.stratum,
            case.unit_id,
            request,
            issue.unwrap_or(status)
        );
    }
}

#[test]
#[ignore = "run scripts/b20/extract_t01_fixtures.py for pinned inputs and R2/R8 checks"]
fn b20_t01_replay_frozen_samples() {
    let root = PathBuf::from(std::env::var_os("B20_T01_FIXTURES").unwrap());
    assert_eq!(root.canonicalize().unwrap(), root);
    assert_eq!(root.parent(), Some(Path::new("/tmp")));
    assert!(
        root.file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("noetome-b20-")
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        assert_eq!(root.metadata().unwrap().mode() & 0o777, 0o700);
    }
    let index: Index =
        serde_json::from_slice(&pinned(&root.join("index.json"), 128 << 10, INDEX_SHA)).unwrap();
    let project = root.join("project");
    assert!(!project.exists());
    let config = config(&root);
    let (store, run) = isolated_run(&project, &config, &index);
    let database = Connection::open_with_flags(
        store.root.join("compile.sqlite"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let synthetic = json!({"schema_version":1,"approved_total_tokens":1000000,"accounted_tokens":0,
        "pending_reserved_tokens":0,"remaining_tokens":1000000,"model_attempts":0,"records":[],
        "updated_at":"2026-12-12T00:00:00Z"});
    save_artifact(
        &config.usage_ledger,
        &serde_json::to_vec(&synthetic).unwrap(),
    )
    .unwrap();
    let budget = BudgetAuthority::migrate(&config.usage_ledger).unwrap();
    let mut replay = Replay {
        project: &project,
        store,
        run,
        config,
        budget,
        database,
        prompt_drift: 0,
        t02: BTreeMap::new(),
    };
    let mut counts = BTreeMap::new();
    let current = sha256(compact_evidence::INDEXED_INSTRUCTION.as_bytes());
    println!("B20_POLICY saved={OLD_MODEL}/{OLD_PROMPT_SHA} current=DeepSeek-Flash/{current}");
    for case in &index.cases {
        replay.replay(case);
        *counts.entry(case.stratum.as_str()).or_insert(0) += 1;
    }
    assert_eq!(
        counts,
        BTreeMap::from([
            ("S1", 13),
            ("S2", 9),
            ("S3", 1),
            ("S4", 1),
            ("S5", 1),
            ("S6", 23)
        ])
    );
    let total = index.cases.len();
    println!(
        "B20_REPLAY historical_bytes={total} prompt_drift={} alias_case={total} {counts:?}",
        replay.prompt_drift
    );
    let units = replay.t02.len();
    assert!(units == 48, "T02 unique units {units}");
    let manifest: String = replay
        .t02
        .iter()
        .map(|(unit_id, (_, digest))| format!("{unit_id} {digest}\n"))
        .collect();
    let min_bytes = replay.t02.values().map(|(bytes, _)| *bytes).min().unwrap();
    let max_bytes = replay.t02.values().map(|(bytes, _)| *bytes).max().unwrap();
    let sum_reservation_bound: u64 = replay
        .t02
        .values()
        .map(|(bytes, _)| *bytes as u64 + 1024 + 8192)
        .sum();
    println!(
        "B20_T02_PREFLIGHT units={units} min_bytes={min_bytes} max_bytes={max_bytes} sum_reservation_bound={sum_reservation_bound} requests=0 manifest_sha256={}",
        sha256(manifest.as_bytes())
    );
}
