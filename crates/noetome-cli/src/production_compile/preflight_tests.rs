//! Authored preflight fixtures exercise `preflight_run_launch` itself: the
//! stage order, the bind contract, and the lease projection of `store.summary`.
//! No model, network call, credential, or user vault is touched.
use super::*;
use crate::production_budget::BudgetAuthority;
use crate::text::sha256;
use rusqlite::{Connection, params};
use std::path::PathBuf;
use uuid::Uuid;

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("noetome-preflight-{}", Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Fixture {
    _temp: TempDir,
    project: PathBuf,
    scope: SourceScope,
    config: CompileConfig,
}

impl Fixture {
    /// Authored corpus fixture: a sentinel `raw.pdf` plus a corpus database that
    /// matches it. The sentinel is explicitly authored input, not PDF evidence.
    fn new(model: &str) -> Self {
        let temp = TempDir::new();
        let project = temp.path().join("project");
        let info = project::initialize(&project).unwrap();
        let root = project.join(".noetome-corpus");
        fs::create_dir(&root).unwrap();
        let id = Uuid::new_v4().to_string();
        fs::create_dir(root.join(&id)).unwrap();
        let original = b"authored immutable source bytes for preflight tests";
        fs::write(root.join(&id).join("raw.pdf"), original).unwrap();
        let scope = SourceScope {
            source_id: id,
            source_sha256: sha256(original),
            display_name: "authored.pdf".into(),
            byte_length: original.len() as u64,
            physical_pages: 1,
            scope_schema_version: None,
            page_ranges: None,
        };
        let db = Connection::open(root.join("corpus.sqlite")).unwrap();
        db.execute_batch(
            "CREATE TABLE metadata(singleton INTEGER PRIMARY KEY,project_id TEXT,schema_version INTEGER);
             CREATE TABLE sources(source_id TEXT PRIMARY KEY,display_name TEXT,selected_path TEXT,content_sha256 TEXT,byte_length INTEGER,status TEXT,page_count INTEGER,created_at TEXT,pause_requested INTEGER,error_code TEXT,error_message TEXT,preflight_json TEXT);
             CREATE TABLE pages(source_id TEXT,page_number INTEGER,status TEXT,page_json TEXT,page_sha256 TEXT,PRIMARY KEY(source_id,page_number));
             PRAGMA application_id=1313817424;
             PRAGMA user_version=1;",
        )
        .unwrap();
        db.execute("INSERT INTO metadata VALUES(1,?1,1)", [&info.project_id])
            .unwrap();
        db.execute(
            "INSERT INTO sources VALUES(?1,'authored.pdf','explicit-test-selection',?2,?3,'needs_review',?4,'2026-11-16T00:00:00Z',0,NULL,NULL,NULL)",
            params![
                scope.source_id,
                scope.source_sha256,
                scope.byte_length as i64,
                scope.physical_pages
            ],
        )
        .unwrap();
        let page = json!({
            "schema_version": 1,
            "page_number": 1,
            "source_id": scope.source_id,
            "status": "text_ready",
            "text": "authored page text for preflight tests",
            "width_pt": 612.0,
            "height_pt": 792.0,
            "geometry": {},
            "regions": [],
            "issues": []
        });
        let raw = serde_json::to_string(&page).unwrap();
        let page_sha = sha256(raw.as_bytes());
        db.execute(
            "INSERT INTO pages VALUES(?1,?2,?3,?4,?5)",
            params![scope.source_id, 1_i64, "text_ready", raw, page_sha],
        )
        .unwrap();
        let config = CompileConfig {
            schema_version: 1,
            endpoint: "http://127.0.0.1:1/v1/chat/completions".into(),
            model: model.into(),
            credential_mode: None,
            reasoning_effort: None,
            credential_env: "NOETOME_TEST_PREFLIGHT_KEY".into(),
            transport_mode: "local_http_test".into(),
            usage_ledger: temp.path().join("preflight-authority.json"),
            max_chunk_bytes: 1024,
            max_output_tokens: 512,
            request_timeout_ms: 1000,
            request_strategy_version: None,
        };
        Self {
            _temp: temp,
            project,
            scope,
            config,
        }
    }

    fn run(&self) -> (Store, String) {
        let store = Store::create(&self.project).unwrap();
        let run = store
            .create_run(&self.config, std::slice::from_ref(&self.scope))
            .unwrap();
        (store, run)
    }

    /// Explicit one-time migration of an authored legacy ledger. `open` reads
    /// this baseline; no balance is ever created by the preflight itself.
    fn authority(&self) -> BudgetAuthority {
        let original = json!({
            "schema_version": 1,
            "approved_total_tokens": 1000000,
            "accounted_tokens": 100,
            "pending_reserved_tokens": 0,
            "remaining_tokens": 999900,
            "model_attempts": 1,
            "records": [{
                "invocation_id": "authored-history",
                "reservation_tokens": 2000,
                "confirmed_total_tokens": 100,
                "network_attempts": 1,
                "status": "settled_valid_usage_text"
            }],
            "updated_at": "2026-11-16T00:00:00Z"
        });
        fs::write(
            &self.config.usage_ledger,
            serde_json::to_vec(&original).unwrap(),
        )
        .unwrap();
        BudgetAuthority::migrate(&self.config.usage_ledger).unwrap()
    }
}

#[test]
fn preflight_binds_only_after_validation_and_budget_open() {
    let fixture = Fixture::new("noetome-test-preflight");
    drop(fixture.authority());
    let (store, run) = fixture.run();
    let expected = store.config(&run).unwrap();
    let mut bound: Option<CompileConfig> = None;
    let launch = preflight_run_launch(&fixture.project, &run, |config| {
        bound = Some(config.clone());
        Ok::<_, String>("bound-launcher")
    })
    .unwrap();
    assert_eq!(launch, "bound-launcher");
    let bound = bound.expect("bind must receive the pinned configuration");
    assert_eq!(
        serde_json::to_value(&bound).unwrap(),
        serde_json::to_value(&expected).unwrap()
    );
}

#[test]
fn preflight_rejects_invalid_config_before_binding() {
    let fixture = Fixture::new("invalid-model");
    drop(fixture.authority());
    let (_store, run) = fixture.run();
    let mut called = false;
    let error = preflight_run_launch(&fixture.project, &run, |_config| {
        called = true;
        Ok::<_, String>(())
    })
    .unwrap_err();
    assert!(
        error.starts_with("COMPILE_CONFIG："),
        "unexpected error: {error}"
    );
    assert!(!called, "bind must not run when validation fails");
}

#[test]
fn preflight_rejects_unusable_budget_before_binding() {
    let fixture = Fixture::new("noetome-test-preflight");
    let (_store, run) = fixture.run();
    let mut called = false;
    let error = preflight_run_launch(&fixture.project, &run, |_config| {
        called = true;
        Ok::<_, String>(())
    })
    .unwrap_err();
    assert!(
        !error.is_empty(),
        "an unusable ledger must surface a diagnostic"
    );
    assert!(
        !called,
        "bind must not run when the budget cannot be opened"
    );
    assert!(
        !crate::production_budget::authority_marker_path(&fixture.config.usage_ledger).exists(),
        "a rejected preflight must not create a budget authority"
    );
}

#[test]
fn preflight_reports_missing_run_without_binding() {
    let fixture = Fixture::new("noetome-test-preflight");
    drop(fixture.authority());
    let (_store, _run) = fixture.run();
    let missing = Uuid::new_v4().to_string();
    let mut called = false;
    let error = preflight_run_launch(&fixture.project, &missing, |_config| {
        called = true;
        Ok::<_, String>(())
    })
    .unwrap_err();
    assert!(
        error.starts_with("COMPILE_NOT_FOUND："),
        "unexpected error: {error}"
    );
    assert!(!called, "bind must not run for an unknown run");
}

#[test]
fn summary_distinguishes_live_worker_from_lost_lease() {
    let fixture = Fixture::new("noetome-test-preflight");
    let (store, run) = fixture.run();
    store.set_status(&run, "running", "extract").unwrap();
    assert_eq!(
        store.summary(&run).unwrap().status,
        "interrupted",
        "a persisted running status without a live worker is interrupted"
    );
    let lease = store.lease(&run).unwrap();
    assert_eq!(
        store.summary(&run).unwrap().status,
        "running",
        "a held lease proves the worker is still running"
    );
    assert!(store.lease(&run).is_err(), "the lease is exclusive");
    drop(lease);
    assert_eq!(
        store.summary(&run).unwrap().status,
        "interrupted",
        "releasing the lease returns the run to interrupted"
    );
}
