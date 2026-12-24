//! Authored corpus and Chat fixtures verify persistence; no PDF parser or model is run.
use super::*;
use crate::production_budget::{
    BudgetAttemptState, BudgetAuthority, BudgetRequest, BudgetSettlement,
};
use crate::production_compile::provider;
#[path = "publish_tests.rs"]
mod publish;
#[path = "t02_store_tests.rs"]
mod t02;
struct TempDir(PathBuf);
impl TempDir {
    fn new() -> Self {
        let path =
            std::env::temp_dir().join(format!("noetome-production-store-{}", Uuid::new_v4()));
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
    pages: Vec<(String, String, String)>,
    config: CompileConfig,
}
impl Fixture {
    fn new(texts: &[(&str, &str)]) -> Self {
        let temp = TempDir::new();
        let project = temp.path().join("project");
        let info = project::initialize(&project).unwrap();
        let root = project.join(".noetome-corpus");
        fs::create_dir(&root).unwrap();
        let id = Uuid::new_v4().to_string();
        fs::create_dir(root.join(&id)).unwrap();
        // This sentinel is explicitly authored input, not evidence of PDF processing.
        let original = b"authored immutable source bytes for Store transaction tests";
        fs::write(root.join(&id).join("raw.pdf"), original).unwrap();
        let scope = SourceScope {
            source_id: id,
            source_sha256: sha256(original),
            display_name: "authored.pdf".into(),
            byte_length: original.len() as u64,
            physical_pages: texts.len() as u32,
            scope_schema_version: None,
            page_ranges: None,
        };
        let db = Connection::open(root.join("corpus.sqlite")).unwrap();
        db.execute_batch("CREATE TABLE metadata(singleton INTEGER PRIMARY KEY,project_id TEXT,schema_version INTEGER); CREATE TABLE sources(source_id TEXT PRIMARY KEY,display_name TEXT,selected_path TEXT,content_sha256 TEXT,byte_length INTEGER,status TEXT,page_count INTEGER,created_at TEXT,pause_requested INTEGER,error_code TEXT,error_message TEXT,preflight_json TEXT); CREATE TABLE pages(source_id TEXT,page_number INTEGER,status TEXT,page_json TEXT,page_sha256 TEXT,PRIMARY KEY(source_id,page_number)); PRAGMA application_id=1313817424; PRAGMA user_version=1;").unwrap();
        db.execute("INSERT INTO metadata VALUES(1,?1,1)", [&info.project_id])
            .unwrap();
        db.execute("INSERT INTO sources VALUES(?1,'authored.pdf','explicit-test-selection',?2,?3,'needs_review',?4,'2026-11-16T00:00:00Z',0,NULL,NULL,NULL)", params![scope.source_id,scope.source_sha256,scope.byte_length as i64,scope.physical_pages]).unwrap();
        let mut pages = vec![];
        for (ordinal, (text, status)) in texts.iter().enumerate() {
            let page = json!({"schema_version":1,"page_number":ordinal+1,"source_id":scope.source_id,"status":status,"text":text,"width_pt":612.0,"height_pt":792.0,"geometry":{},"regions":[],"issues":[]});
            let raw = encoded(&page).unwrap();
            let sha = sha256(raw.as_bytes());
            db.execute(
                "INSERT INTO pages VALUES(?1,?2,?3,?4,?5)",
                params![scope.source_id, ordinal as i64 + 1, status, raw, sha],
            )
            .unwrap();
            pages.push((text.to_string(), status.to_string(), sha));
        }
        let config = CompileConfig {
            schema_version: 1,
            endpoint: "http://127.0.0.1:1/v1/chat/completions".into(),
            model: "noetome-test-store".into(),
            credential_mode: None,
            reasoning_effort: None,
            credential_env: "NOETOME_TEST_STORE_KEY".into(),
            transport_mode: "local_http_test".into(),
            usage_ledger: temp.path().join("unused-authority.json"),
            max_chunk_bytes: 1024,
            max_output_tokens: 512,
            request_timeout_ms: 1000,
            request_strategy_version: None,
        };
        Self {
            _temp: temp,
            project,
            scope,
            pages,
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
    fn use_local_openai(&mut self) {
        self.config.transport_mode = "local_openai".into();
        self.config.credential_mode = Some("none".into());
        self.config.credential_env.clear();
        self.config.usage_ledger = self
            .config
            .usage_ledger
            .with_file_name("local-openai.usage.json");
    }
    fn authority(&self) -> BudgetAuthority {
        // An artificial cumulative history proves recovery preserves the opening balance.
        let original = json!({"schema_version":1,"approved_total_tokens":1000000,"accounted_tokens":100,"pending_reserved_tokens":0,"remaining_tokens":999900,"model_attempts":1,"records":[{"invocation_id":"authored-history","reservation_tokens":2000,"confirmed_total_tokens":100,"network_attempts":1,"status":"settled_valid_usage_text"}],"updated_at":"2026-11-16T00:00:00Z"});
        fs::write(
            &self.config.usage_ledger,
            serde_json::to_vec(&original).unwrap(),
        )
        .unwrap();
        BudgetAuthority::migrate(&self.config.usage_ledger).unwrap()
    }
    fn reserve_sent(&self, budget: &mut BudgetAuthority, run: &str, attempt: &Attempt) {
        let key = super::super::key(run, attempt);
        budget
            .reserve(&BudgetRequest {
                key: key.clone(),
                request_sha256: attempt.request_sha256.clone(),
                reserved_tokens: 2000,
            })
            .unwrap();
        budget.mark_sent(&key).unwrap();
    }
    fn unit(&self, number: u32) -> Unit {
        let (text, status, sha) = &self.pages[number as usize - 1];
        Unit {
            unit_id: Uuid::new_v4().to_string(),
            source_id: self.scope.source_id.clone(),
            source_sha256: self.scope.source_sha256.clone(),
            page_number: number,
            page_sha256: sha.clone(),
            bbox: [0.0, 0.0, 612.0, 792.0],
            source_status: status.clone(),
            start_byte: 0,
            end_byte: text.len(),
            text: text.clone(),
            issue_codes: vec![],
        }
    }
    fn prepare_all(&self, store: &Store, run: &str) -> Vec<Unit> {
        self.pages
            .iter()
            .enumerate()
            .filter_map(|(ordinal, (_, status, sha))| {
                let number = ordinal as u32 + 1;
                let units = if matches!(status.as_str(), "text_ready" | "ocr_ready") {
                    vec![self.unit(number)]
                } else {
                    vec![]
                };
                store
                    .save_page(run, &self.scope, number, sha, status, units.clone(), vec![])
                    .unwrap();
                units.into_iter().next()
            })
            .collect()
    }
    fn candidate(
        &self,
        store: &Store,
        run: &str,
        unit: &Unit,
        request: &str,
        contexts: &[ConceptContext],
    ) -> crate::extraction_api_wire::ApiCandidates {
        let prepared = provider::prepare(
            store.project_id(),
            run,
            request,
            unit,
            &self.config,
            contexts,
        )
        .unwrap();
        let concept=contexts.first().map(|c|serde_json::to_value(&c.concept).unwrap()).unwrap_or_else(||json!({"concept_id":"local_concept","revision":1,"canonical_name":"Diffusion","aliases":[],"needs_full_explanation":true}));
        serde_json::from_value(json!({"schema_version":1,"request_id":request,"binding":prepared.binding,"concepts":[concept.clone()],"evidence":[{"evidence_id":"local_evidence","unit_id":unit.unit_id,"excerpt_start_byte":unit.start_byte,"excerpt_end_byte":unit.end_byte,"excerpt_sha256":sha256(unit.text.as_bytes()),"quote":unit.text}],"atoms":[{"atom":{"atom_id":"local_atom","revision":1,"kind":"definition","concept_ids":[concept["concept_id"]],"content":unit.text,"qualifiers":[],"evidence_links":[{"evidence_id":"local_evidence","relation":"supports"}],"required":false,"verification":"unverified","value_status":"not_applicable"},"measurement":null}]})).unwrap()
    }
    fn sealed(
        &self,
        store: &Store,
        run: &str,
        unit: &Unit,
        contexts: &[ConceptContext],
        mutate: impl FnOnce(&mut crate::extraction_api_wire::ApiCandidates),
    ) -> (Attempt, AcceptedBatch) {
        self.originals(store, run, unit, contexts, true, mutate)
    }
    fn originals(
        &self,
        store: &Store,
        run: &str,
        unit: &Unit,
        contexts: &[ConceptContext],
        seal: bool,
        mutate: impl FnOnce(&mut crate::extraction_api_wire::ApiCandidates),
    ) -> (Attempt, AcceptedBatch) {
        let request = Uuid::new_v4().to_string();
        let prepared = provider::prepare(
            store.project_id(),
            run,
            &request,
            unit,
            &self.config,
            contexts,
        )
        .unwrap();
        let mut candidate = self.candidate(store, run, unit, &request, contexts);
        mutate(&mut candidate);
        let content = if prepared.strategy_version == ANCHOR_REQUEST_STRATEGY {
            // Author the v3 wire response with whole-unit anchors. Keep the
            // independently authored exact slices for commit_batch to compare.
            let mut anchored = candidate.clone();
            for evidence in &mut anchored.evidence {
                evidence.excerpt_start_byte = unit.start_byte;
                evidence.excerpt_end_byte = unit.end_byte;
                evidence.excerpt_sha256.clear();
            }
            encoded(&anchored).unwrap()
        } else {
            encoded(&candidate).unwrap()
        };
        let response = serde_json::to_vec(&json!({
            "id":"chatcmpl-authored","object":"chat.completion","model":self.config.model,
            "choices":[{"index":0,"finish_reason":"stop",
                "message":{"role":"assistant","content":content}}],
            "usage":{"prompt_tokens":100,"completion_tokens":50,"total_tokens":150}
        }))
        .unwrap();
        let mut attempt = store
            .begin_attempt(run, unit, &request, &sha256(&prepared.body))
            .unwrap();
        let directory = store.root.join(&attempt.directory);
        fs::write(directory.join("request-body.json"), &prepared.body).unwrap();
        fs::write(directory.join("response.bin"), &response).unwrap();
        let receipt = provider::Receipt {
            schema_version: 1,
            request_id: request,
            request_sha256: attempt.request_sha256.clone(),
            status: Some(200),
            network_attempts: 1,
            complete: true,
            response_sha256: sha256(&response),
            response_bytes: response.len() as u64,
            failure_code: None,
        };
        let receipt = serde_json::to_vec(&receipt).unwrap();
        fs::write(directory.join("receipt.json"), &receipt).unwrap();
        attempt.state = if seal { "response_saved" } else { "sent" }.into();
        if seal {
            attempt.response_sha256 = Some(sha256(&response));
            attempt.receipt_sha256 = Some(sha256(&receipt));
        }
        store.update_attempt(run, &attempt).unwrap();
        (
            attempt,
            AcceptedBatch {
                candidates: candidate,
                allowed_existing_concepts: contexts.iter().map(|c| c.concept.clone()).collect(),
            },
        )
    }
}

// Preserve unsealed originals to reproduce a crash after receipt persistence.
fn rewrite_authored_receipt(
    store: &Store,
    attempt: &Attempt,
    input: u64,
    output: u64,
    status: u16,
    complete: bool,
    failure: Option<&str>,
) {
    let directory = store.root.join(&attempt.directory);
    let mut response: Value =
        serde_json::from_slice(&fs::read(directory.join("response.bin")).unwrap()).unwrap();
    response["usage"] = json!({
        "prompt_tokens": input,
        "completion_tokens": output,
        "total_tokens": input + output,
    });
    let bytes = serde_json::to_vec(&response).unwrap();
    fs::write(directory.join("response.bin"), &bytes).unwrap();
    let mut receipt: provider::Receipt =
        serde_json::from_slice(&fs::read(directory.join("receipt.json")).unwrap()).unwrap();
    receipt.status = Some(status);
    receipt.complete = complete;
    receipt.failure_code = failure.map(str::to_string);
    receipt.response_sha256 = sha256(&bytes);
    receipt.response_bytes = bytes.len() as u64;
    fs::write(
        directory.join("receipt.json"),
        serde_json::to_vec(&receipt).unwrap(),
    )
    .unwrap();
}

fn saved_recovery_fixture(outcomes: &[&str]) -> (Fixture, String, Vec<Attempt>) {
    saved_recovery_fixture_with_transport(outcomes, "local_http_test")
}

fn saved_recovery_fixture_with_transport(
    outcomes: &[&str],
    transport_mode: &str,
) -> (Fixture, String, Vec<Attempt>) {
    saved_recovery_fixture_ordered(outcomes, transport_mode, |page| page)
}

fn saved_recovery_fixture_ordered(
    outcomes: &[&str],
    transport_mode: &str,
    unit_number: impl Fn(u32) -> u32,
) -> (Fixture, String, Vec<Attempt>) {
    let texts = vec![
        (
            "Diffusion retains authored recovery evidence.",
            "text_ready"
        );
        outcomes.len()
    ];
    let mut fixture = Fixture::new(&texts);
    if transport_mode == "local_openai" {
        fixture.use_local_openai();
    } else {
        fixture.config.transport_mode = transport_mode.into();
    }
    let mut budget = fixture.authority();
    let (store, run) = fixture.run();
    let mut attempts = Vec::new();
    for (ordinal, outcome) in outcomes.iter().enumerate() {
        let number = ordinal as u32 + 1;
        let mut unit = fixture.unit(number);
        // Unit IDs are opaque. Their lexical order need not match dispatch order.
        unit.unit_id = format!("00000000-0000-4000-8000-{:012}", unit_number(number));
        store
            .save_page(
                &run,
                &fixture.scope,
                number,
                &fixture.pages[ordinal].2,
                "text_ready",
                vec![unit.clone()],
                vec![],
            )
            .unwrap();
        if *outcome == "pending" {
            continue;
        }
        let (attempt, _) = fixture.originals(&store, &run, &unit, &[], false, |candidate| {
            if *outcome == "candidate_failure" {
                candidate.atoms[0].atom.required = true;
            } else if *outcome == "empty" {
                candidate.atoms.clear();
                candidate.concepts.clear();
                candidate.evidence.clear();
            }
        });
        match *outcome {
            "400" | "401" | "403" | "408" | "429" | "503" => rewrite_authored_receipt(
                &store,
                &attempt,
                100,
                50,
                outcome.parse().unwrap(),
                true,
                None,
            ),
            "timeout" => rewrite_authored_receipt(
                &store,
                &attempt,
                100,
                50,
                200,
                false,
                Some("EXTRACT_TIMEOUT"),
            ),
            "request_failure" => rewrite_authored_receipt(
                &store,
                &attempt,
                100,
                50,
                500,
                true,
                Some("EXTRACT_API_SERVER"),
            ),
            "budget_failure" => {
                rewrite_authored_receipt(&store, &attempt, 100, 513, 200, true, None)
            }
            "paused" => rewrite_authored_receipt(
                &store,
                &attempt,
                100,
                50,
                200,
                false,
                Some("COMPILE_PAUSED"),
            ),
            "changed_receipt" => {
                fs::write(
                    store.root.join(&attempt.directory).join("response.bin"),
                    b"authored response changed after receipt persistence",
                )
                .unwrap();
            }
            "candidate_failure" | "success" | "empty" => {}
            other => panic!("unknown authored recovery outcome: {other}"),
        }
        fixture.reserve_sent(&mut budget, &run, &attempt);
        attempts.push(attempt);
    }
    drop(store);
    drop(budget);
    (fixture, run, attempts)
}

#[test]
fn page_cursor_preserves_fixed_inputs_and_distinguishes_ocr_and_unprepared() {
    let fixture = Fixture::new(&[
        ("Diffusion follows a concentration gradient.", "text_ready"),
        ("", "needs_ocr"),
        ("另一个固定段落。", "ocr_ready"),
    ]);
    let (store, run) = fixture.run();
    assert_eq!(store.summary(&run).unwrap().unresolved_pages, 3);
    assert_eq!(store.next_unprepared_page(&run).unwrap().unwrap().1, 1);
    let unit = fixture.unit(1);
    let sha = &fixture.pages[0].2;
    store
        .save_page(
            &run,
            &fixture.scope,
            1,
            sha,
            "text_ready",
            vec![unit.clone()],
            vec![],
        )
        .unwrap();
    store
        .save_page(
            &run,
            &fixture.scope,
            1,
            sha,
            "text_ready",
            vec![unit.clone()],
            vec![],
        )
        .unwrap();
    let mut changed = unit.clone();
    changed.text.push('x');
    assert!(
        store
            .save_page(
                &run,
                &fixture.scope,
                1,
                sha,
                "text_ready",
                vec![changed],
                vec![]
            )
            .is_err()
    );
    assert_eq!(store.next_unprepared_page(&run).unwrap().unwrap().1, 2);
    store
        .save_page(
            &run,
            &fixture.scope,
            2,
            &fixture.pages[1].2,
            "needs_ocr",
            vec![],
            vec![json!({"code":"NEEDS_OCR"})],
        )
        .unwrap();
    let unit3 = fixture.unit(3);
    let mut truncated = unit3.clone();
    truncated.end_byte -= 3;
    truncated.text.truncate(truncated.end_byte);
    assert!(
        store
            .save_page(
                &run,
                &fixture.scope,
                3,
                &fixture.pages[2].2,
                "ocr_ready",
                vec![truncated],
                vec![]
            )
            .is_err()
    );
    let mut wrong_box = unit3.clone();
    wrong_box.bbox = [0.0; 4];
    assert!(
        store
            .save_page(
                &run,
                &fixture.scope,
                3,
                &fixture.pages[2].2,
                "ocr_ready",
                vec![wrong_box],
                vec![]
            )
            .is_err()
    );
    store
        .save_page(
            &run,
            &fixture.scope,
            3,
            &fixture.pages[2].2,
            "ocr_ready",
            vec![unit3],
            vec![],
        )
        .unwrap();
    assert!(store.next_unprepared_page(&run).unwrap().is_none());
    let summary = store.summary(&run).unwrap();
    assert_eq!(
        (
            summary.prepared_pages,
            summary.pending_ocr_pages,
            summary.unresolved_pages,
            summary.units_total
        ),
        (3, 1, 3, 2)
    );
    assert_eq!(
        store.next_unit(&run).unwrap().unwrap().unit_id,
        unit.unit_id
    );
    assert_eq!(
        corpus::verify_source(&fixture.project, &fixture.scope.source_id)
            .unwrap()
            .content_sha256,
        Some(fixture.scope.source_sha256.clone())
    );
}

#[test]
fn confirmed_batch_maps_ids_atomically_and_reopens_without_duplicates() {
    let fixture = Fixture::new(&[("Diffusion follows a concentration gradient.", "text_ready")]);
    let (store, run) = fixture.run();
    let unit = fixture.prepare_all(&store, &run).remove(0);
    let (attempt, batch) = fixture.sealed(&store, &run, &unit, &[], |_| {});
    let repeat = AcceptedBatch {
        candidates: batch.candidates.clone(),
        allowed_existing_concepts: vec![],
    };
    store.commit_batch(&run, &unit, &attempt, batch).unwrap();
    store.commit_batch(&run, &unit, &attempt, repeat).unwrap();
    let concepts = store.query(&run, "concepts", 0, 50, "").unwrap();
    let atoms = store.query(&run, "atoms", 0, 50, "").unwrap();
    let evidence = store.query(&run, "evidence", 0, 50, "").unwrap();
    for (kind, field) in [
        (&concepts, "concept_id"),
        (&atoms, "atom_id"),
        (&evidence, "evidence_id"),
    ] {
        assert_eq!(kind["total"], 1);
        uuid(kind["items"][0][field].as_str().unwrap()).unwrap();
    }
    assert_eq!(
        atoms["items"][0]["concept_ids"][0],
        concepts["items"][0]["concept_id"]
    );
    assert_eq!(
        atoms["items"][0]["evidence_links"][0]["evidence_id"],
        evidence["items"][0]["evidence_id"]
    );
    assert_eq!(atoms["items"][0]["verification"], "unverified");
    assert_eq!(evidence["items"][0]["page_sha256"], unit.page_sha256);
    assert_eq!(evidence["items"][0]["quote"], unit.text);
    assert_eq!(
        evidence["items"][0]["bbox"],
        json!([0.0, 0.0, 612.0, 792.0])
    );
    assert_eq!(store.summary(&run).unwrap().ir_revision, 1);
    assert!(store.next_unit(&run).unwrap().is_none());
    assert!(store.attempts_needing_recovery(&run).unwrap().is_empty());
    store
        .mark_unit_failed(
            &run,
            &unit.unit_id,
            "LATE_ERROR",
            "must not undo accepted knowledge",
        )
        .unwrap();
    assert_eq!(store.attempts(&run).unwrap()[0].state, "accepted");
    assert_eq!(store.summary(&run).unwrap().units_confirmed, 1);
    let id = evidence["items"][0]["evidence_id"].as_str().unwrap();
    assert_eq!(store.evidence(&run, id).unwrap(), evidence["items"][0]);
    drop(store);
    let reopened = Store::open(&fixture.project).unwrap().unwrap();
    assert_eq!(
        reopened.query(&run, "concepts", 0, 50, "").unwrap(),
        concepts
    );
    assert_eq!(reopened.query(&run, "atoms", 0, 50, "").unwrap(), atoms);
    assert_eq!(reopened.summary(&run).unwrap().units_confirmed, 1);
}

fn authored_excerpt(
    unit: &Unit,
    id: &str,
    quote: &str,
) -> crate::extraction_model::CandidateEvidence {
    let start = unit.start_byte + unit.text.find(quote).unwrap();
    crate::extraction_model::CandidateEvidence {
        evidence_id: id.into(),
        unit_id: unit.unit_id.clone(),
        excerpt_start_byte: start,
        excerpt_end_byte: start + quote.len(),
        excerpt_sha256: sha256(quote.as_bytes()),
        quote: quote.into(),
    }
}

// Reassign the UUIDs produced by the real commit, keeping row identity and all
// other data fixed. This makes the comparison to UUID sorting deterministic.
fn reverse_atom_uuids(store: &Store, run: &str, receiver_order: &[String]) -> Vec<String> {
    let tx = store.transaction().unwrap();
    let atoms: BTreeMap<String, domain::KnowledgeAtom> = {
        let mut statement = tx
            .prepare("SELECT json FROM atoms WHERE run_id=?1")
            .unwrap();
        let rows = statement
            .query_map([run], |row| row.get::<_, String>(0))
            .unwrap();
        rows.map(|raw| {
            let atom: domain::KnowledgeAtom = decode(&raw.unwrap()).unwrap();
            (atom.content.clone(), atom)
        })
        .collect()
    };
    assert_eq!(atoms.len(), receiver_order.len());
    let mut ids = atoms
        .values()
        .map(|atom| atom.atom_id.clone())
        .collect::<Vec<_>>();
    ids.sort_unstable_by(|left, right| right.cmp(left));
    assert!(ids.windows(2).all(|pair| pair[0] > pair[1]));
    tx.execute_batch("PRAGMA defer_foreign_keys=ON").unwrap();
    tx.execute(
        "UPDATE atoms SET atom_id='fixture:' || atom_id WHERE run_id=?1",
        [run],
    )
    .unwrap();
    tx.execute(
        "UPDATE atom_concepts SET atom_id='fixture:' || atom_id WHERE run_id=?1",
        [run],
    )
    .unwrap();
    for (content, id) in receiver_order.iter().zip(&ids) {
        let mut atom = atoms[content].clone();
        let temporary = format!("fixture:{}", atom.atom_id);
        atom.atom_id = id.clone();
        let raw = encoded(&atom).unwrap();
        assert_eq!(
            tx.execute(
                "UPDATE atoms SET atom_id=?1,json=?2,sha256=?3 WHERE run_id=?4 AND atom_id=?5",
                params![id, raw, sha256(raw.as_bytes()), run, temporary],
            )
            .unwrap(),
            1
        );
        assert_eq!(
            tx.execute(
                "UPDATE atom_concepts SET atom_id=?1 WHERE run_id=?2 AND atom_id=?3",
                params![id, run, temporary],
            )
            .unwrap(),
            1
        );
    }
    tx.commit().unwrap();
    ids
}

fn authored_ordered_batch(
    fixture: &Fixture,
    store: &Store,
    run: &str,
    unit: &Unit,
    contexts: &[ConceptContext],
    contents: &[String],
) -> (Attempt, AcceptedBatch) {
    fixture.sealed(store, run, unit, contexts, |candidates| {
        let template = candidates.atoms[0].clone();
        candidates.evidence = contents
            .iter()
            .enumerate()
            .map(|(index, content)| {
                authored_excerpt(unit, &format!("local_excerpt_{index}"), content)
            })
            .collect();
        candidates.atoms = contents
            .iter()
            .enumerate()
            .map(|(index, content)| {
                let mut candidate = template.clone();
                candidate.atom.atom_id = format!("local_atom_{:02}", contents.len() - index);
                candidate.atom.kind = if index % 2 == 0 {
                    domain::AtomKind::Statement
                } else {
                    domain::AtomKind::Definition
                };
                candidate.atom.content = content.clone();
                candidate.atom.evidence_links[0].evidence_id = format!("local_excerpt_{index}");
                candidate
            })
            .collect();
    })
}

#[test]
fn precise_atom_order_survives_retry_reopen_and_paginated_mixed_kind_export() {
    assert_atom_order_survives_retry_reopen_and_paginated_export(PRECISE_REQUEST_STRATEGY);
}

#[test]
fn anchor_atom_order_survives_retry_reopen_and_paginated_mixed_kind_export() {
    assert_atom_order_survives_retry_reopen_and_paginated_export(ANCHOR_REQUEST_STRATEGY);
}

fn assert_atom_order_survives_retry_reopen_and_paginated_export(strategy: u32) {
    // Make the export cross its 50-item boundary and commit the three units
    // out of physical order, including a second attempt on the first page.
    let contents = (1..=52)
        .map(|step| {
            let tag = if step % 2 == 0 { 'A' } else { 'Z' };
            format!("Diffusion step {tag}{step:02}.")
        })
        .collect::<Vec<_>>();
    let first_page = contents[..2].concat();
    let middle_unit = contents[2..49].concat();
    let last_unit = contents[49..].concat();
    let second_page = format!("{middle_unit}{last_unit}");
    let mut fixture = Fixture::new(&[(&first_page, "text_ready"), (&second_page, "text_ready")]);
    fixture.config.request_strategy_version = Some(strategy);
    drop(fixture.authority());
    let (store, run) = fixture.run();
    let first = fixture.unit(1);
    let mut middle = fixture.unit(2);
    middle.text = middle_unit;
    middle.end_byte = middle.text.len();
    let mut last = fixture.unit(2);
    last.start_byte = middle.end_byte;
    last.text = last_unit;
    for units in [vec![first.clone()], vec![middle.clone(), last.clone()]] {
        let unit = &units[0];
        store
            .save_page(
                &run,
                &fixture.scope,
                unit.page_number,
                &unit.page_sha256,
                "text_ready",
                units.clone(),
                vec![],
            )
            .unwrap();
    }
    store
        .begin_attempt(&run, &first, &Uuid::new_v4().to_string(), &"a".repeat(64))
        .unwrap();
    store
        .mark_unit_failed(
            &run,
            &first.unit_id,
            "AUTHORED_FAILURE",
            "fixture request failed",
        )
        .unwrap();
    let (attempt, batch) =
        authored_ordered_batch(&fixture, &store, &run, &last, &[], &contents[49..]);
    store.commit_batch(&run, &last, &attempt, batch).unwrap();
    let contexts = store.context_concepts(&run, "Diffusion", 1).unwrap();
    assert_eq!(contexts.len(), 1);
    let concept = &contexts[0].concept.concept_id;
    let (attempt, batch) =
        authored_ordered_batch(&fixture, &store, &run, &middle, &contexts, &contents[2..49]);
    store.commit_batch(&run, &middle, &attempt, batch).unwrap();
    store.retry_failed(&run).unwrap();
    let (attempt, batch) =
        authored_ordered_batch(&fixture, &store, &run, &first, &contexts, &contents[..2]);
    assert_eq!(attempt.attempt_no, 2);
    store.commit_batch(&run, &first, &attempt, batch).unwrap();
    let ids = reverse_atom_uuids(&store, &run, &contents);
    drop(store);

    let reopened = Store::open(&fixture.project).unwrap().unwrap();
    let summary = reopened.summary(&run).unwrap();
    assert_eq!(
        (
            summary.request_strategy_version,
            summary.units_confirmed,
            summary.atoms
        ),
        (strategy, 3, 52)
    );
    for (offset, end) in [(0, 50), (50, 52), (52, 52)] {
        let result = reopened
            .query(&run, "atoms", offset as u64, 50, concept)
            .unwrap();
        assert_eq!(result["total"], 52);
        let items = result["items"].as_array().unwrap();
        assert_eq!(items.len(), end - offset);
        for (row, position) in items.iter().zip(offset..end) {
            assert_eq!(row["content"], contents[position]);
            assert_eq!(row["atom_id"], ids[position]);
        }
    }
    drop(reopened);

    let vault = fixture._temp.path().join("ordered-export");
    super::super::export(&fixture.project, &run, &vault).unwrap();
    let note = fs::read_to_string(vault.join("知识").join(format!("{concept}.md"))).unwrap();
    let paragraphs = note
        .lines()
        .filter(|line| line.starts_with("Diffusion step "))
        .collect::<Vec<_>>();
    assert_eq!(
        paragraphs,
        contents.iter().map(String::as_str).collect::<Vec<_>>()
    );
    let blocks = fs::read_to_string(vault.join(".noetome-index/note-blocks.ndjson")).unwrap();
    assert_eq!(blocks.lines().count(), ids.len());
    for (ordinal, line) in blocks.lines().enumerate() {
        let block: Value = serde_json::from_str(line).unwrap();
        assert_eq!(block["atom_id"], ids[ordinal]);
        assert_eq!(block["block_ordinal"], ordinal);
    }
}

#[test]
fn precise_measurement_and_evidence_relations_survive_ir_and_markdown() {
    assert_measurement_and_evidence_relations_survive_ir_and_markdown(PRECISE_REQUEST_STRATEGY);
}

#[test]
fn anchor_measurement_and_evidence_relations_survive_ir_and_markdown() {
    assert_measurement_and_evidence_relations_survive_ir_and_markdown(ANCHOR_REQUEST_STRATEGY);
}

fn assert_measurement_and_evidence_relations_survive_ir_and_markdown(strategy: u32) {
    const SUPPORT: &str = "在 20 °C、避光时，校准读数 $x_i$ 为 2.5 mmol·L⁻¹。";
    const QUALIFY: &str = "本量程只适用于透明样品。";
    const REFUTE: &str = "另一组在相同条件下测得 3.1 mmol·L⁻¹。";
    let original = format!("合成记录。{SUPPORT}{QUALIFY}{REFUTE}记录完毕。");
    let mut fixture = Fixture::new(&[
        ("Other authored page.", "text_ready"),
        (&original, "text_ready"),
    ]);
    fixture.config.request_strategy_version = Some(strategy);
    drop(fixture.authority());
    let (store, run) = fixture.run();
    let units = fixture.prepare_all(&store, &run);
    let unit = &units[1];
    let evidence = [
        ("local_support", "supports", SUPPORT),
        ("local_limit", "qualifies", QUALIFY),
        ("local_counter", "refutes", REFUTE),
    ];
    let qualifiers = ["mmol·L⁻¹", "20 °C", "避光", "透明样品"];
    let measurement = json!({"value_status":"known", "value":"2.5", "unit":"mmol·L⁻¹",
        "conditions":["20 °C", "避光"]});
    let (attempt, batch) = fixture.sealed(&store, &run, unit, &[], |candidates| {
        candidates.evidence = evidence
            .iter()
            .map(|&(id, _, quote)| authored_excerpt(unit, id, quote))
            .collect();
        let candidate = &mut candidates.atoms[0];
        candidate.atom.kind = domain::AtomKind::ComparisonValue;
        candidate.atom.value_status = domain::ValueStatus::Known;
        candidate.atom.content = SUPPORT.into();
        candidate.atom.qualifiers = qualifiers.iter().map(|value| (*value).into()).collect();
        candidate.atom.evidence_links = serde_json::from_value(json!(
            evidence
                .iter()
                .map(|&(id, relation, _)| json!({"evidence_id":id,"relation":relation}))
                .collect::<Vec<_>>()
        ))
        .unwrap();
        candidate.measurement = Some(serde_json::from_value(measurement.clone()).unwrap());
    });
    store.commit_batch(&run, unit, &attempt, batch).unwrap();
    drop(store);

    let reopened = Store::open(&fixture.project).unwrap().unwrap();
    let atoms = reopened.query(&run, "atoms", 0, 1, "").unwrap();
    assert_eq!(atoms["total"], 1);
    let atom = &atoms["items"][0];
    assert_eq!(atom["content"], SUPPORT);
    assert_eq!(atom["qualifiers"], json!(qualifiers));
    assert_eq!(atom["measurement"], measurement);
    assert_eq!(atom["verification"], "unverified");
    let links = atom["evidence_links"].as_array().unwrap();
    assert_eq!(links.len(), evidence.len());
    let mut ids = BTreeSet::new();
    for (link, (_, relation, quote)) in links.iter().zip(evidence) {
        assert_eq!(link["relation"], relation);
        let id = link["evidence_id"].as_str().unwrap();
        assert!(ids.insert(id));
        let row = reopened.evidence(&run, id).unwrap();
        let start = original.find(quote).unwrap();
        assert_eq!(row["source_id"], fixture.scope.source_id);
        assert_eq!(row["page_number"], 2);
        assert_eq!(row["page_sha256"], unit.page_sha256);
        assert_eq!(row["start_byte"], start);
        assert_eq!(row["end_byte"], start + quote.len());
        assert_eq!(row["quote"], quote);
        assert_eq!(row["excerpt_sha256"], sha256(quote.as_bytes()));
    }
    let issues = reopened
        .query(&run, "issues", 0, 50, "ATOM_REFUTATION_UNRESOLVED")
        .unwrap();
    assert_eq!(issues["total"], 1);
    let issue = &issues["items"][0];
    assert_eq!(issue["code"], "ATOM_REFUTATION_UNRESOLVED");
    assert_eq!(
        issue["scope"],
        format!("atom:{}", atom["atom_id"].as_str().unwrap())
    );
    assert_eq!(issue["resolution"], "pending");
    let summary = reopened.summary(&run).unwrap();
    assert_eq!(summary.request_strategy_version, strategy);
    assert_eq!(summary.scientific_quality, "not_run");
    drop(reopened);

    let concept = atom["concept_ids"][0].as_str().unwrap();
    let vault = fixture._temp.path().join("relations-export");
    super::super::export(&fixture.project, &run, &vault).unwrap();
    let note = fs::read_to_string(vault.join("知识").join(format!("{concept}.md"))).unwrap();
    for expected in [
        r"在 20 °C、避光时，校准读数 \$x\_i\$ 为 2.5 mmol·L⁻¹。".to_string(),
        "数值：2.5 mmol·L⁻¹。".into(),
        "测量条件：20 °C；避光。".into(),
        format!(r"来源支持（物理页 2）：在 20 °C、避光时，校准读数 \$x\_i\$ 为 2.5 mmol·L⁻¹。"),
        format!("限定依据（物理页 2）：{QUALIFY}"),
        format!("反证依据，尚待核对（物理页 2）：{REFUTE}"),
    ] {
        assert!(
            note.lines().any(|line| line == expected),
            "Missing note line {expected:?}"
        );
    }
    let blocks = fs::read_to_string(vault.join(".noetome-index/note-blocks.ndjson")).unwrap();
    let block: Value = serde_json::from_str(blocks.trim()).unwrap();
    assert_eq!(block["atom_id"], atom["atom_id"]);
    assert_eq!(block["evidence_links"], atom["evidence_links"]);
}

#[test]
fn precise_export_keeps_source_and_candidate_markdown_literal() {
    assert_export_keeps_source_and_candidate_markdown_literal(PRECISE_REQUEST_STRATEGY);
}

#[test]
fn anchor_export_keeps_source_and_candidate_markdown_literal() {
    assert_export_keeps_source_and_candidate_markdown_literal(ANCHOR_REQUEST_STRATEGY);
}

fn assert_export_keeps_source_and_candidate_markdown_literal(precise_strategy: u32) {
    const QUOTE: &str = "源%%保留%% &amp; $x_i$\n---\n1. 引文\n# 原页";
    const TITLE: &str = "标题 &amp;\n---\n+ 续行";
    const ALIAS: &str = "别名 &amp;\n# 别名续行";
    const CONTENT: &str = "正文 &amp; $x_i$ (p) | ~条件~\n---\n1. 第一项\n====\n- 第二项\n# 段落\n    四个空格\n\t制表符";
    const QUALIFIER: &str = "限定 &amp; (原样)\n+ 适用条件\n2) 顺序";
    let original = format!("页首：{QUOTE}\n页尾。");
    let mut fixture = Fixture::new(&[(&original, "text_ready")]);
    drop(fixture.authority());

    for (strategy, directory) in [
        (Some(precise_strategy), "precise-literal"),
        (None, "legacy-literal"),
    ] {
        fixture.config.request_strategy_version = strategy;
        let (store, run) = fixture.run();
        let units = fixture.prepare_all(&store, &run);
        let unit = &units[0];
        let precise = strategy.is_some();
        let (attempt, batch) = fixture.sealed(&store, &run, unit, &[], |candidates| {
            candidates.concepts[0].canonical_name = TITLE.into();
            candidates.concepts[0].aliases = vec![ALIAS.into()];
            candidates.atoms[0].atom.content = CONTENT.into();
            candidates.atoms[0].atom.qualifiers = vec![QUALIFIER.into()];
            if precise {
                candidates.evidence[0] = authored_excerpt(unit, "local_evidence", QUOTE);
            }
        });
        store.commit_batch(&run, unit, &attempt, batch).unwrap();
        drop(store);

        let output = fixture._temp.path().join(directory);
        let report = super::super::export(&fixture.project, &run, &output).unwrap();
        assert_eq!(
            report["summary"]["request_strategy_version"],
            strategy.unwrap_or(1)
        );
        let read_index = |name: &str| -> Value {
            let raw = fs::read_to_string(output.join(".noetome-index").join(name)).unwrap();
            serde_json::from_str(&raw).unwrap()
        };
        let entry = read_index("notes.ndjson");
        let id = entry["note_id"].as_str().unwrap();
        assert_eq!(entry["title"], TITLE);
        let atom = read_index("atoms.ndjson");
        let atom_id = atom["atom_id"].as_str().unwrap();
        assert_eq!(atom["content"], CONTENT);
        assert_eq!(atom["qualifiers"], json!([QUALIFIER]));
        let evidence = read_index("evidence.ndjson");
        let quote = if precise { QUOTE } else { original.as_str() };
        assert_eq!(evidence["quote"], quote);
        assert_eq!(evidence["excerpt_sha256"], sha256(quote.as_bytes()));
        assert_eq!(evidence["page_sha256"], fixture.pages[0].2);

        let (title, alias, content, qualifier, section, source) = if precise {
            (
                "标题 \\&amp;  \n\\---  \n\\+ 续行",
                "别名 \\&amp;  \n\\# 别名续行",
                concat!(
                    "正文 \\&amp; \\$x\\_i\\$ \\(p\\) \\| \\~条件\\~  \n",
                    "\\---  \n1\\. 第一项  \n\\====  \n\\- 第二项  \n\\# 段落  \n",
                    "&#32;   四个空格  \n&#9;制表符"
                ),
                "限定 \\&amp; \\(原样\\)  \n\\+ 适用条件  \n2\\) 顺序",
                "知识与过程",
                concat!(
                    "来源支持（物理页 1）：源\\%\\%保留\\%\\% \\&amp; \\$x\\_i\\$  \n",
                    "\\---  \n1\\. 引文  \n\\# 原页\n\n"
                ),
            )
        } else {
            (
                TITLE,
                "别名 &amp;\n\\# 别名续行",
                concat!(
                    "正文 &amp; $x\\_i$ (p) | ~条件~\n---\n1. 第一项\n====\n- 第二项\n",
                    "\\# 段落\n    四个空格\n\t制表符"
                ),
                QUALIFIER,
                "概念与定义",
                "",
            )
        };
        let note = fs::read_to_string(output.join("知识").join(format!("{id}.md"))).unwrap();
        assert_eq!(
            note,
            format!(
                "# {title}\n\n候选草稿，语义未核验。证据位置不代表主张得到支持。\n\n相关称谓：{alias}。\n\n## {section}\n\n<!-- noetome-block ordinal=0 atom_id={atom_id} -->\n{content}\n\n适用条件、单位与例外：{qualifier}。\n\n{source}"
            )
        );
        let overview = fs::read_to_string(output.join("学习笔记.md")).unwrap();
        assert!(overview.ends_with(&format!("- [{title}](知识/{id}.md)\n")));
    }
}

#[test]
fn precise_export_pins_needs_review_page_without_source_issues() {
    let mut fixture = Fixture::new(&[("", "needs_review")]);
    fixture.config.request_strategy_version = Some(2);
    drop(fixture.authority());
    let (store, run) = fixture.run();
    assert!(fixture.prepare_all(&store, &run).is_empty());
    drop(store);

    let output = fixture._temp.path().join("empty-issues-location");
    super::super::export(&fixture.project, &run, &output).unwrap();
    let raw = fs::read_to_string(output.join(".noetome-index/source-locations.ndjson")).unwrap();
    let record: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(record["run_id"], run);
    assert_eq!(record["source_id"], fixture.scope.source_id);
    assert_eq!(record["source_sha256"], fixture.scope.source_sha256);
    assert_eq!(record["page_number"], 1);
    assert_eq!(record["page_sha256"], fixture.pages[0].2);
    assert_eq!(record["status"], "needs_review");
    assert_eq!(record["units_failed"], 0);
    assert_eq!(record["units_pending"], 0);
    assert_eq!(record["source_issues"], json!([]));
    assert_eq!(record["regions"], json!([]));
    assert_eq!(record["localization"], "page_only");
    assert_eq!(record["issue_region_mapping"], "unresolved");

    let report = fs::read_to_string(output.join("处理范围.md")).unwrap();
    let (_, page) = report.split_once("\n### 物理页 1\n").unwrap();
    assert!(page.contains(&fixture.pages[0].2));
    assert!(page.contains(r"页状态：needs\_review"));
    assert!(page.contains("未提供逐项问题代码"));
    assert!(page.contains("只固定到整页"));
    assert!(!page.contains("SOURCE_REVIEW"));
    assert!(!page.contains("- 原图区域 "));
}

#[test]
fn precise_export_preserves_unresolved_source_locations_and_legacy_output() {
    assert_export_preserves_unresolved_source_locations_and_legacy_output(PRECISE_REQUEST_STRATEGY);
}

#[test]
fn anchor_export_preserves_unresolved_source_locations_and_legacy_output() {
    assert_export_preserves_unresolved_source_locations_and_legacy_output(ANCHOR_REQUEST_STRATEGY);
}

fn assert_export_preserves_unresolved_source_locations_and_legacy_output(strategy: u32) {
    const INDEX: &str = ".noetome-index/source-locations.ndjson";
    let mut fixture = Fixture::new(&[("", "needs_ocr"); 4]);
    fixture.scope.scope_schema_version = Some(1);
    fixture.scope.page_ranges = Some(vec![PageRange {
        start_page: 2,
        end_page: 4,
    }]);
    fixture.config.request_strategy_version = Some(strategy);
    let source_id = &fixture.scope.source_id;
    let geometry = json!({"coordinate_space":"pdf-display-pt","crop_box":[0,0,792,612]});
    let image = json!({"ordinal":0,"kind":"image","text":"","bbox":[10,20,200,100],"assets":[]});
    let equation = json!({"ordinal":2,"region_id":"saved-equation-2","kind":"equation",
        "text":"","bbox":[25,140,380,190],"bbox_scope":"region","assets":[]});
    let text_region = |ordinal| {
        json!({"ordinal":ordinal,"kind":"text","text":"",
        "bbox":[20,110,310,130]})
    };
    let source_issues = [
        json!([{"code":"OUTSIDE-PAGE","message":"范围外的候选图。"}]),
        json!([{"code":"VISUAL-REVIEW","message":"图义尚待核对。"},
               {"code":"FORMULA-REVIEW","message":"公式符号尚待核对。"}]),
        json!([{"code":"PAGE-ONLY","message":"没有可靠的局部坐标。"}]),
    ];
    let regions = [
        json!([image.clone()]),
        json!([image.clone(), text_region(1), equation.clone()]),
        json!([text_region(0)]),
    ];
    // Author the saved source pages before either compile run pins their hashes.
    let corpus_db =
        Connection::open(fixture.project.join(".noetome-corpus/corpus.sqlite")).unwrap();
    for (index, (regions, issues)) in regions.iter().zip(&source_issues).enumerate() {
        let number = index + 1;
        let page = json!({"schema_version":1,"source_id":source_id,"page_number":number,
            "status":"needs_ocr","text":"","width_pt":612,"height_pt":792,"rotation":90,
            "geometry":geometry,"regions":regions,"issues":issues});
        let raw = encoded(&page).unwrap();
        let sha = sha256(raw.as_bytes());
        assert_eq!(
            corpus_db.execute(
                "UPDATE pages SET page_json=?1,page_sha256=?2 WHERE source_id=?3 AND page_number=?4",
                params![raw, sha, source_id, number as u32],
            ).unwrap(),
            1
        );
        fixture.pages[index].2 = sha;
    }
    drop(corpus_db);

    drop(fixture.authority());
    let (store, precise_run) = fixture.run();
    let mut legacy_config = fixture.config.clone();
    legacy_config.request_strategy_version = None;
    let legacy_run = store
        .create_run(&legacy_config, std::slice::from_ref(&fixture.scope))
        .unwrap();
    for run in [&precise_run, &legacy_run] {
        for number in 2..=3 {
            store
                .save_page(
                    run,
                    &fixture.scope,
                    number,
                    &fixture.pages[number as usize - 1].2,
                    "needs_ocr",
                    vec![],
                    source_issues[number as usize - 1]
                        .as_array()
                        .unwrap()
                        .clone(),
                )
                .unwrap();
        }
    }
    drop(store);

    let output = fixture._temp.path().join("precise-source-locations");
    let report = super::super::export(&fixture.project, &precise_run, &output).unwrap();
    assert_eq!(report["summary"]["request_strategy_version"], strategy);
    assert_eq!(report["summary"]["selected_pages"], 3);
    assert_eq!(report["summary"]["out_of_scope_pages"], 1);
    assert!(
        report["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["path"] == INDEX)
    );
    let records = fs::read_to_string(output.join(INDEX))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(records.len(), 2);
    let note = fs::read_to_string(output.join("处理范围.md")).unwrap();
    let (_, unresolved) = note.split_once("\n### 物理页 2\n").unwrap();
    let (with_candidates, page_only) = unresolved.split_once("\n### 物理页 3\n").unwrap();
    for (record, (number, markdown)) in records
        .iter()
        .zip([(2usize, with_candidates), (3, page_only)])
    {
        let sha = &fixture.pages[number - 1].2;
        assert_eq!(record["schema_version"], 1);
        assert_eq!(record["run_id"], precise_run);
        assert_eq!(record["source_id"], *source_id);
        assert_eq!(record["source_sha256"], fixture.scope.source_sha256);
        assert_eq!(record["page_number"], number);
        assert_eq!(record["page_sha256"], *sha);
        assert_eq!(record["status"], "needs_ocr");
        assert_eq!(
            record["geometry"],
            json!({"width_pt":612,"height_pt":792,"rotation":90,"geometry":geometry})
        );
        assert_eq!(record["source_issues"], source_issues[number - 1]);
        assert_eq!(record["issue_region_mapping"], "unresolved");
        assert_eq!(record["note_path"], "处理范围.md");
        for text in [
            source_id.as_str(),
            fixture.scope.source_sha256.as_str(),
            sha.as_str(),
            "pdf-display-pt",
        ] {
            assert!(
                markdown.contains(text),
                "Page {number} report missing {text:?}"
            );
        }
    }
    assert_eq!(records[0]["localization"], "page_with_candidate_regions");
    let mut expected_image = image.clone();
    expected_image["region_id"] = json!(format!("{}:r0", fixture.pages[1].2));
    assert_eq!(records[0]["regions"], json!([expected_image, equation]));
    assert!(with_candidates.contains("页级问题尚未逐项对应到区域"));
    assert!(with_candidates.contains("VISUAL-REVIEW：图义尚待核对。"));
    assert!(with_candidates.contains("FORMULA-REVIEW：公式符号尚待核对。"));
    assert!(with_candidates.contains(&format!("{}:r0", fixture.pages[1].2)));
    assert!(with_candidates.contains("saved-equation-2"));
    assert!(with_candidates.contains(r"\[25,140,380,190\]"));
    assert_eq!(records[1]["localization"], "page_only");
    assert_eq!(records[1]["regions"], json!([]));
    assert!(page_only.contains("PAGE-ONLY：没有可靠的局部坐标。"));
    assert!(page_only.contains("该问题目前只固定到整页"));
    assert!(!page_only.contains("- 原图区域 "));
    assert!(!note.contains("OUTSIDE-PAGE"));
    assert!(!note.contains("物理页 1"));
    assert!(note.contains(&format!("物理页 4（来源 {source_id}）：尚未准备")));

    let output = fixture._temp.path().join("legacy-source-locations");
    let legacy = super::super::export(&fixture.project, &legacy_run, &output).unwrap();
    assert_eq!(legacy["summary"]["request_strategy_version"], 1);
    assert!(!output.join(INDEX).exists());
    assert!(
        !legacy["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["path"] == INDEX)
    );
    let note = fs::read_to_string(output.join("处理范围.md")).unwrap();
    assert!(!note.contains("尚未解决的页与原图定位"));
}

#[test]
fn missing_strategy_still_pages_legacy_atoms_by_uuid() {
    let contents = [
        "Diffusion first claim.".to_string(),
        "Diffusion second claim.".to_string(),
    ];
    let original = contents.concat();
    let fixture = Fixture::new(&[(&original, "text_ready")]);
    let (store, run) = fixture.run();
    let unit = fixture.prepare_all(&store, &run).remove(0);
    let (attempt, batch) = fixture.sealed(&store, &run, &unit, &[], |candidates| {
        let template = candidates.atoms[0].clone();
        candidates.atoms = contents
            .iter()
            .enumerate()
            .map(|(index, text)| {
                let mut candidate = template.clone();
                candidate.atom.atom_id = format!("local_atom_{index}");
                candidate.atom.content = text.clone();
                candidate
            })
            .collect();
    });
    store.commit_batch(&run, &unit, &attempt, batch).unwrap();
    let ids = reverse_atom_uuids(&store, &run, &contents);
    drop(store);
    let reopened = Store::open(&fixture.project).unwrap().unwrap();
    assert_eq!(
        reopened.config(&run).unwrap().request_strategy_version,
        None
    );
    assert_eq!(reopened.summary(&run).unwrap().request_strategy_version, 1);
    for (offset, original) in [1, 0].into_iter().enumerate() {
        let result = reopened.query(&run, "atoms", offset as u64, 1, "").unwrap();
        assert_eq!(result["total"], 2);
        assert_eq!(result["items"].as_array().unwrap().len(), 1);
        assert_eq!(result["items"][0]["atom_id"], ids[original]);
        assert_eq!(result["items"][0]["content"], contents[original]);
    }
}

#[test]
fn same_name_is_independent_unless_request_explicitly_supplies_existing_semantics() {
    let fixture = Fixture::new(&[
        ("Diffusion first meaning.", "text_ready"),
        ("Diffusion second meaning.", "text_ready"),
        ("Diffusion explicit same meaning.", "text_ready"),
    ]);
    let (store, run) = fixture.run();
    let units = fixture.prepare_all(&store, &run);
    for unit in &units[..2] {
        let (a, b) = fixture.sealed(&store, &run, unit, &[], |_| {});
        store.commit_batch(&run, unit, &a, b).unwrap();
    }
    assert_eq!(
        store.query(&run, "concepts", 0, 50, "").unwrap()["total"],
        2
    );
    assert_eq!(
        store
            .query(&run, "issues", 0, 50, "CONCEPT_IDENTITY_UNRESOLVED")
            .unwrap()["total"],
        1
    );
    let contexts = store.context_concepts(&run, "Diffusion", 1).unwrap();
    assert_eq!(contexts.len(), 1);
    assert_eq!(contexts[0].sample_atoms.len(), 1);
    let (a, b) = fixture.sealed(&store, &run, &units[2], &contexts, |_| {});
    store.commit_batch(&run, &units[2], &a, b).unwrap();
    assert_eq!(
        store.query(&run, "concepts", 0, 50, "").unwrap()["total"],
        2
    );
    assert_eq!(store.summary(&run).unwrap().atoms, 3);
    assert_eq!(
        store.context_concepts(&run, "Diffusion", 1).unwrap()[0]
            .sample_atoms
            .len(),
        2
    );
    assert!(store.context_concepts(&run, "Diffusion", 17).is_err());
    assert_eq!(
        store.query(&run, "atoms", 1, 1, "Diffusion").unwrap()["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    for limit in [0, 51] {
        assert!(store.query(&run, "atoms", 0, limit, "").is_err());
    }
    assert!(store.query(&run, "runs", 0, 1, "").is_err());
}

#[test]
fn malformed_late_atom_and_edited_originals_do_not_leave_partial_ir() {
    for defect in ["atom", "request", "response", "receipt", "context"] {
        let fixture =
            Fixture::new(&[("Diffusion follows its documented conditions.", "text_ready")]);
        let (store, run) = fixture.run();
        let unit = fixture.prepare_all(&store, &run).remove(0);
        let (a, mut b) = fixture.sealed(&store, &run, &unit, &[], |c| {
            if defect == "atom" {
                let mut late = c.atoms[0].clone();
                late.atom.atom_id = "bad_late".into();
                late.atom.verification = domain::Verification::FixtureReviewed;
                c.atoms.push(late);
            }
        });
        if matches!(defect, "request" | "response" | "receipt") {
            let name = match defect {
                "request" => "request-body.json",
                "response" => "response.bin",
                _ => "receipt.json",
            };
            let path = store.root.join(&a.directory).join(name);
            let mut bytes = fs::read(&path).unwrap();
            bytes.push(b' ');
            fs::write(path, bytes).unwrap();
        }
        if defect == "context" {
            b.allowed_existing_concepts = b.candidates.concepts.clone();
        }
        assert!(store.commit_batch(&run, &unit, &a, b).is_err(), "{defect}");
        let s = store.summary(&run).unwrap();
        assert_eq!(
            (
                s.ir_revision,
                s.concepts,
                s.atoms,
                s.evidence,
                s.units_confirmed
            ),
            (0, 0, 0, 0, 0),
            "{defect}"
        );
        assert_eq!(store.attempts_needing_recovery(&run).unwrap().len(), 1);
    }
}

#[test]
fn selective_retry_requires_a_current_pair_and_only_queues_that_unit() {
    let mut fixture = Fixture::new(&[
        ("First authored unit.", "text_ready"),
        ("Second authored unit.", "text_ready"),
    ]);
    fixture.config = fixture.config.with_metering();
    let (store, run) = fixture.run();
    let units = fixture.prepare_all(&store, &run);
    let _budget = fixture.authority();
    let fail = |unit: &Unit| {
        let request = Uuid::new_v4().to_string();
        store
            .begin_attempt(&run, unit, &request, &"a".repeat(64))
            .unwrap();
        store
            .mark_unit_failed(&run, &unit.unit_id, "COMPILE_NO_ATOMS", "empty response")
            .unwrap();
        request
    };
    let first = fail(&units[0]);
    let other = fail(&units[1]);
    let action = |u: &Unit, r: &str| {
        super::super::control(&fixture.project, &run, &format!("retry:{}:{r}", u.unit_id))
    };
    assert!(action(&units[0], &first).is_err());
    super::super::finish_run(&store, &run).unwrap();
    let list = store.query(&run, "failed_units", 0, 10, "").unwrap();
    assert_eq!(list["items"][0]["request_id"], first);
    assert!(action(&units[0], &other).is_err());
    let queued = action(&units[0], &first).unwrap();
    assert_eq!(
        (queued.units_failed, queued.attempts, queued.units_confirmed),
        (1, 2, 0)
    );
    assert_eq!(queued.status, "queued");
    assert!(action(&units[0], &first).is_err());
    assert_eq!(
        store.next_unit(&run).unwrap().unwrap().unit_id,
        units[0].unit_id
    );
    let latest = fail(&units[0]);
    super::super::finish_run(&store, &run).unwrap();
    assert!(action(&units[0], &first).is_err());
    let guard = store.lease(&run).unwrap();
    assert!(action(&units[0], &latest).is_err());
    drop(guard);
    store
        .set_error(&run, "COMPILE_SERVICE_STOP", "stop")
        .unwrap();
    assert!(action(&units[0], &latest).is_err());
    store.cancel(&run).unwrap();
    assert!(action(&units[0], &latest).is_err());
}

#[test]
fn failed_units_follow_the_latest_attempt_and_never_expose_response_text() {
    let mut fixture = Fixture::new(&[("Diffusion text.", "text_ready")]);
    fixture.config = fixture.config.clone().with_metering();
    let (store, run) = fixture.run();
    let unit = fixture.prepare_all(&store, &run).remove(0);
    let _authority = fixture.authority();
    for (i, code) in ["COMPILE_NO_ATOMS", "COMPILE_RESPONSE", "COMPILE_NO_ATOMS"]
        .iter()
        .enumerate()
    {
        let request = Uuid::new_v4().to_string();
        let attempt = store
            .begin_attempt(&run, &unit, &request, &"a".repeat(64))
            .unwrap();
        assert_eq!(attempt.attempt_no, (i + 1) as u32);
        store
            .mark_unit_failed(&run, &unit.unit_id, code, "private-response-text")
            .unwrap();
        let result = store.query(&run, "failed_units", 0, 1, "").unwrap();
        assert_eq!(result["total"], 1);
        assert_eq!(result["items"][0]["page_number"], 1);
        assert_eq!(result["items"][0]["source_id"], unit.source_id);
        assert_eq!(result["items"][0]["codes"], json!([code]));
        assert!(!result.to_string().contains("private-response-text"));
        assert!(
            store.query(&run, "failed_units", 1, 1, "").unwrap()["items"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert!(store.query(&run, "failed_units", 0, 1, "text").is_err());
        store.retry_failed(&run).unwrap();
        assert_eq!(
            store.query(&run, "failed_units", 0, 1, "").unwrap()["total"],
            0
        );
    }
}

#[test]
fn controls_and_attempt_limit_keep_unknown_history_and_cancel_is_terminal() {
    let fixture = Fixture::new(&[("Diffusion text.", "text_ready")]);
    let (store, run) = fixture.run();
    let unit = fixture.prepare_all(&store, &run).remove(0);
    store.set_status(&run, "running", "extract").unwrap();
    assert_eq!(store.summary(&run).unwrap().status, "interrupted");
    let lease = store.lease(&run).unwrap();
    assert_eq!(store.summary(&run).unwrap().status, "running");
    assert!(store.lease(&run).is_err());
    store.pause(&run).unwrap();
    assert!(store.should_stop(&run).unwrap());
    assert_eq!(store.summary(&run).unwrap().status, "paused");
    store.set_status(&run, "running", "extracting").unwrap();
    assert!(
        store.should_stop(&run).unwrap(),
        "stage updates must not erase a concurrent pause"
    );
    store.resume(&run).unwrap();
    assert!(!store.should_stop(&run).unwrap());
    let mut first = store
        .begin_attempt(&run, &unit, &Uuid::new_v4().to_string(), &"a".repeat(64))
        .unwrap();
    first.state = "unknown".into();
    store.update_attempt(&run, &first).unwrap();
    assert_eq!(
        store
            .begin_attempt(&run, &unit, &Uuid::new_v4().to_string(), &"b".repeat(64))
            .unwrap_err()
            .code(),
        "COMPILE_ATTEMPT_RECOVERY_REQUIRED"
    );
    store
        .mark_unit_failed(&run, &unit.unit_id, "AUTHORED_FAILURE", "known failure")
        .unwrap();
    assert!(store.attempts_needing_recovery(&run).unwrap().is_empty());
    assert_eq!(store.attempts(&run).unwrap()[0].state, "failed");
    store.retry_failed(&run).unwrap();
    let mut second = store
        .begin_attempt(&run, &unit, &Uuid::new_v4().to_string(), &"b".repeat(64))
        .unwrap();
    assert_eq!(second.attempt_no, 2);
    second.state = "failed".into();
    store.update_attempt(&run, &second).unwrap();
    store
        .mark_unit_failed(
            &run,
            &unit.unit_id,
            "SECOND_FAILURE",
            "known second failure",
        )
        .unwrap();
    store.retry_failed(&run).unwrap();
    assert!(store.next_unit(&run).unwrap().is_none());
    assert_eq!(store.attempts(&run).unwrap().len(), 2);
    store.cancel(&run).unwrap();
    assert!(store.resume(&run).is_err());
    assert!(store.should_stop(&run).unwrap());
    drop(lease);
}

#[test]
fn database_abort_after_first_atom_rolls_back_entities_batch_and_revision_together() {
    let fixture = Fixture::new(&[("Diffusion follows its documented conditions.", "text_ready")]);
    let (store, run) = fixture.run();
    let unit = fixture.prepare_all(&store, &run).remove(0);
    let (attempt, batch) = fixture.sealed(&store, &run, &unit, &[], |c| {
        let mut second = c.atoms[0].clone();
        second.atom.atom_id = "second_local_atom".into();
        c.atoms.push(second);
    });
    store.connection.execute_batch("CREATE TRIGGER authored_abort BEFORE INSERT ON atoms WHEN (SELECT count(*) FROM atoms)=1 BEGIN SELECT RAISE(ABORT,'authored late storage failure'); END;").unwrap();
    assert!(store.commit_batch(&run, &unit, &attempt, batch).is_err());
    let s = store.summary(&run).unwrap();
    assert_eq!(
        (
            s.ir_revision,
            s.concepts,
            s.atoms,
            s.evidence,
            s.units_confirmed
        ),
        (0, 0, 0, 0, 0)
    );
    assert_eq!(
        store
            .connection
            .query_row("SELECT count(*) FROM batches", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(
        store.attempts_needing_recovery(&run).unwrap()[0].state,
        "response_saved"
    );
}

#[test]
fn changed_saved_semantics_are_rejected_for_queries_and_reuse() {
    let fixture = Fixture::new(&[
        ("Diffusion first meaning.", "text_ready"),
        ("Diffusion reused meaning.", "text_ready"),
    ]);
    let (store, run) = fixture.run();
    let units = fixture.prepare_all(&store, &run);
    let (a, b) = fixture.sealed(&store, &run, &units[0], &[], |_| {});
    store.commit_batch(&run, &units[0], &a, b).unwrap();
    let context = store.context_concepts(&run, "Diffusion", 1).unwrap();
    let (a, b) = fixture.sealed(&store, &run, &units[1], &context, |_| {});
    store
        .connection
        .execute(
            "UPDATE concepts SET sha256=?1 WHERE run_id=?2",
            params!["0".repeat(64), run],
        )
        .unwrap();
    assert!(store.query(&run, "concepts", 0, 50, "").is_err());
    assert!(store.context_concepts(&run, "Diffusion", 1).is_err());
    assert!(store.commit_batch(&run, &units[1], &a, b).is_err());
    assert_eq!(store.summary(&run).unwrap().units_confirmed, 1);
}

#[test]
fn stored_configuration_scope_and_measurement_bytes_are_pinned() {
    for field in ["config", "scope", "measurement"] {
        let fixture = Fixture::new(&[("Diffusion first meaning.", "text_ready")]);
        let (store, run) = fixture.run();
        let unit = fixture.prepare_all(&store, &run).remove(0);
        match field {
            "config" => {
                store
                    .connection
                    .execute(
                        "UPDATE runs SET config_json=config_json||' ' WHERE run_id=?1",
                        [&run],
                    )
                    .unwrap();
                assert!(store.config(&run).is_err());
            }
            "scope" => {
                store
                    .connection
                    .execute(
                        "UPDATE sources SET scope_json=scope_json||' ' WHERE run_id=?1",
                        [&run],
                    )
                    .unwrap();
                assert!(store.summary(&run).is_err());
                assert!(store.next_unprepared_page(&run).is_err());
            }
            _ => {
                let (a, b) = fixture.sealed(&store, &run, &unit, &[], |_| {});
                store.commit_batch(&run, &unit, &a, b).unwrap();
                store
                    .connection
                    .execute(
                        "UPDATE atoms SET measurement_json='null ' WHERE run_id=?1",
                        [&run],
                    )
                    .unwrap();
                assert!(store.query(&run, "atoms", 0, 50, "").is_err());
            }
        }
    }
}

#[test]
fn compact_saved_response_recovers_once_and_exports_exact_evidence() {
    exact_saved_response_recovery(COMPACT_REQUEST_STRATEGY);
}

#[test]
fn indexed_saved_response_recovers_the_selected_repeat_without_new_request() {
    exact_saved_response_recovery(INDEXED_REQUEST_STRATEGY);
}

fn exact_saved_response_recovery(version: u32) {
    const PREFIX: &str = "固定条件。";
    const QUOTE: &str = "扩散沿浓度梯度发生";
    let (source, expected_start, expected_quote, response_evidence) =
        if version == INDEXED_REQUEST_STRATEGY {
            let repeated = format!("{QUOTE}。\n");
            (
                format!("{PREFIX}\n{repeated}{repeated}另有独立段落。"),
                PREFIX.len() + 1 + repeated.len(),
                repeated,
                json!({"relation":"supports","first":3,"last":3}),
            )
        } else {
            (
                format!("{PREFIX}{QUOTE}。另有独立段落。"),
                PREFIX.len(),
                QUOTE.to_owned(),
                json!({"relation":"supports","quote":QUOTE}),
            )
        };
    let mut fixture = Fixture::new(&[(&source, "text_ready")]);
    fixture.config.request_strategy_version = Some(version);
    let (store, run) = fixture.run();
    let unit = fixture.prepare_all(&store, &run).remove(0);
    let request = Uuid::new_v4().to_string();
    let page = corpus::page_revision(
        &fixture.project,
        &unit.source_id,
        unit.page_number,
        &unit.page_sha256,
    )
    .unwrap();
    let prepared = provider::prepare_with_source_page(
        store.project_id(),
        &run,
        &request,
        &unit,
        &fixture.config,
        &[],
        &page,
    )
    .unwrap();
    let content = encoded(&json!({"request_id":request,"atoms":[{
        "concept":"扩散", "kind":"definition", "content":"扩散沿浓度梯度发生。",
        "qualifiers":["固定条件"],"evidence":[response_evidence],
        "measurement":null
    }]}))
    .unwrap();
    let response = serde_json::to_vec(&json!({
        "id":"chatcmpl-authored-compact", "object":"chat.completion", "model":fixture.config.model,
        "choices":[{"index":0,"finish_reason":"stop","message":{"role":"assistant","content":content}}],
        "usage":{"prompt_tokens":100,"completion_tokens":50,"total_tokens":150}
    })).unwrap();
    let request_pin = sha256(&prepared.body);
    let mut attempt = store
        .begin_attempt(&run, &unit, &request, &request_pin)
        .unwrap();
    let original_dir = store.root.join(&attempt.directory);
    let receipt = serde_json::to_vec(&provider::Receipt {
        schema_version: 1,
        request_id: request,
        request_sha256: request_pin,
        status: Some(200),
        network_attempts: 1,
        complete: true,
        response_sha256: sha256(&response),
        response_bytes: response.len() as u64,
        failure_code: None,
    })
    .unwrap();
    fs::write(original_dir.join("request-body.json"), &prepared.body).unwrap();
    fs::write(original_dir.join("response.bin"), &response).unwrap();
    fs::write(original_dir.join("receipt.json"), &receipt).unwrap();
    attempt.state = "sent".into();
    store.update_attempt(&run, &attempt).unwrap();
    let mut budget = fixture.authority();
    fixture.reserve_sent(&mut budget, &run, &attempt);
    assert_eq!(store.summary(&run).unwrap().ir_revision, 0);
    assert_eq!(budget.status().unwrap().pending_reserved_tokens, 2000);
    drop(store);
    drop(budget);

    let store = Store::open(&fixture.project).unwrap().unwrap();
    let config = store.config(&run).unwrap();
    let mut budget = BudgetAuthority::open(&config.usage_ledger).unwrap();
    assert_eq!(config.strategy_version().unwrap(), version);
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    for _ in 0..2 {
        super::super::execute(
            &fixture.project,
            &run,
            &store,
            &config,
            "noetome-test-artificial-credential-never-in-source",
            &mut budget,
            &cancel,
        )
        .unwrap();
        let summary = store.summary(&run).unwrap();
        assert_eq!(
            (
                summary.ir_revision,
                summary.units_confirmed,
                summary.atoms,
                summary.evidence
            ),
            (1, 1, 1, 1)
        );
        let status = budget.status().unwrap();
        assert_eq!(
            (
                status.accounted_tokens,
                status.pending_reserved_tokens,
                status.model_attempts
            ),
            (250, 0, 2)
        );
        let attempts = store.attempts(&run).unwrap();
        assert_eq!(attempts.len(), 1);
        assert_eq!(attempts[0].state, "accepted");
        assert!(store.attempts_needing_recovery(&run).unwrap().is_empty());
    }
    drop(store);
    drop(budget);
    assert_eq!(
        fs::read(original_dir.join("request-body.json")).unwrap(),
        prepared.body
    );
    assert_eq!(
        fs::read(original_dir.join("response.bin")).unwrap(),
        response
    );
    assert_eq!(
        fs::read(original_dir.join("receipt.json")).unwrap(),
        receipt
    );

    let output = fixture._temp.path().join("compact-recovered-vault");
    let exported = super::super::export(&fixture.project, &run, &output).unwrap();
    assert_eq!(exported["summary"]["request_strategy_version"], version);
    let read_index = |name: &str| -> Value {
        let raw = fs::read_to_string(output.join(".noetome-index").join(name)).unwrap();
        serde_json::from_str(&raw).unwrap()
    };
    let atom = read_index("atoms.ndjson");
    let excerpt = read_index("evidence.ndjson");
    assert_eq!(atom["verification"], "unverified");
    assert_eq!(
        atom["evidence_links"],
        json!([{"evidence_id":excerpt["evidence_id"],"relation":"supports"}])
    );
    assert_eq!(excerpt["page_sha256"], unit.page_sha256);
    assert_eq!(excerpt["start_byte"], expected_start);
    assert_eq!(excerpt["end_byte"], expected_start + expected_quote.len());
    assert_eq!(excerpt["quote"], expected_quote);
    assert_eq!(excerpt["excerpt_sha256"], sha256(expected_quote.as_bytes()));
    let note_id = read_index("notes.ndjson")["note_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let note = fs::read_to_string(output.join("知识").join(format!("{note_id}.md"))).unwrap();
    assert!(note.contains("来源支持（物理页 1）：扩散沿浓度梯度发生"));
}

#[test]
fn same_named_source_issue_does_not_become_a_compile_cut() {
    let text = format!("{}。另一句。", "甲".repeat(100));
    let mut fixture = Fixture::new(&[(&text, "text_ready")]);
    let original_issue =
        json!({"code":FRAGMENT_BOUNDARY_CODE,"message":"来源作者标记的解析问题。","cut_byte":999});
    let mut page = corpus::page_revision(
        &fixture.project,
        &fixture.scope.source_id,
        1,
        &fixture.pages[0].2,
    )
    .unwrap();
    page["issues"] = json!([original_issue]);
    let raw = encoded(&page).unwrap();
    let page_sha = sha256(raw.as_bytes());
    let corpus_db =
        Connection::open(fixture.project.join(".noetome-corpus/corpus.sqlite")).unwrap();
    corpus_db
        .execute(
            "UPDATE pages SET page_json=?2,page_sha256=?3 WHERE source_id=?1 AND page_number=1",
            params![fixture.scope.source_id, raw, page_sha],
        )
        .unwrap();
    drop(corpus_db);
    fixture.pages[0].2 = page_sha.clone();
    drop(fixture.authority());
    let store = Store::create(&fixture.project).unwrap();
    for version in LEGACY_REQUEST_STRATEGY..=INDEXED_REQUEST_STRATEGY {
        fixture.config.request_strategy_version = Some(version);
        fixture.config.max_chunk_bytes = 256;
        let run = store
            .create_run(&fixture.config, std::slice::from_ref(&fixture.scope))
            .unwrap();
        let (units, cuts) =
            super::super::chunks(&fixture.scope, &page, &page_sha, 256, version).unwrap();
        store
            .save_prepared_page(
                &run,
                &fixture.scope,
                1,
                &page_sha,
                "text_ready",
                units,
                vec![original_issue.clone()],
                &cuts,
            )
            .unwrap();
        let stored: String = store
            .connection
            .query_row(
                "SELECT issues_json FROM pages WHERE run_id=?1",
                [&run],
                |row| row.get(0),
            )
            .unwrap();
        let rows = store.query(&run, "pages", 0, 50, "").unwrap();
        let item = &rows["items"][0];
        let issues = store.query(&run, "issues", 0, 50, "").unwrap();
        assert_eq!(issues["total"], 1 + cuts.len());
        if uses_sentence_boundaries(version) {
            assert_eq!(cuts.len(), 1);
            assert_eq!(cuts[0]["cut_byte"], 255);
            assert_eq!(item["compile_issues"], json!(cuts));
            assert_eq!(
                stored,
                encoded(&json!({"source_issues":[original_issue],"compile_issues":cuts})).unwrap()
            );
            let output = fixture
                ._temp
                .path()
                .join(format!("same-named-source-and-cut-vault-{version}"));
            super::super::export(&fixture.project, &run, &output).unwrap();
            let locations =
                fs::read_to_string(output.join(".noetome-index/source-locations.ndjson")).unwrap();
            let location: Value = serde_json::from_str(&locations).unwrap();
            assert_eq!(location["source_issues"], json!([original_issue]));
            assert_eq!(location["compile_issues"], json!(cuts));
            assert!(issues["items"].as_array().unwrap().iter().any(|issue| {
                issue["scope"]
                    .as_str()
                    .is_some_and(|scope| scope.ends_with(":cut:255"))
                    && issue["detail"] == cuts[0]
            }));
        } else {
            assert!(cuts.is_empty());
            assert!(item.get("compile_issues").is_none());
            assert_eq!(stored, encoded(&[&original_issue]).unwrap());
        }
    }
}

#[test]
fn forced_sentence_cut_remains_visible_after_saved_responses_recover() {
    let text = format!("{}。另一句。", "甲".repeat(100));
    let mut fixture = Fixture::new(&[(&text, "text_ready")]);
    fixture.config.max_chunk_bytes = 256;
    fixture.config.request_strategy_version = Some(SENTENCE_REQUEST_STRATEGY);
    let (store, run) = fixture.run();
    let page_sha = &fixture.pages[0].2;
    let page =
        corpus::page_revision(&fixture.project, &fixture.scope.source_id, 1, page_sha).unwrap();
    let (units, cuts) = super::super::chunks(
        &fixture.scope,
        &page,
        page_sha,
        fixture.config.max_chunk_bytes,
        SENTENCE_REQUEST_STRATEGY,
    )
    .unwrap();
    assert_eq!((units.len(), cuts.len()), (2, 1));
    let cut = units[0].end_byte;
    assert_eq!(cut, 255);
    assert_eq!(cuts[0]["cut_byte"], cut);
    let mut bad_cuts = cuts.clone();
    bad_cuts[0]["cut_byte"] = json!(cut - 3);
    assert!(
        store
            .save_prepared_page(
                &run,
                &fixture.scope,
                1,
                page_sha,
                "text_ready",
                units.clone(),
                vec![],
                &bad_cuts
            )
            .is_err()
    );
    store
        .save_prepared_page(
            &run,
            &fixture.scope,
            1,
            page_sha,
            "text_ready",
            units.clone(),
            vec![],
            &cuts,
        )
        .unwrap();

    let mut budget = fixture.authority();
    let mut original_artifacts = Vec::new();
    for unit in &units {
        let request_id = Uuid::new_v4().to_string();
        let prepared = provider::prepare(
            store.project_id(),
            &run,
            &request_id,
            unit,
            &fixture.config,
            &[],
        )
        .unwrap();
        let request_pin = sha256(&prepared.body);
        let content = encoded(&json!({"request_id":request_id,"atoms":[{
            "concept":"合成测试概念","kind":"statement","content":"合成测试陈述。",
            "qualifiers":[],"evidence":[{"relation":"supports","quote":unit.text}]
        }]}))
        .unwrap();
        let response = serde_json::to_vec(&json!({
            "id":"chatcmpl-authored-sentence","object":"chat.completion","model":fixture.config.model,
            "choices":[{"index":0,"finish_reason":"stop","message":{"role":"assistant","content":content}}],
            "usage":{"prompt_tokens":100,"completion_tokens":50,"total_tokens":150}
        })).unwrap();
        let receipt = serde_json::to_vec(&provider::Receipt {
            schema_version: 1,
            request_id: request_id.clone(),
            request_sha256: request_pin.clone(),
            status: Some(200),
            network_attempts: 1,
            complete: true,
            response_sha256: sha256(&response),
            response_bytes: response.len() as u64,
            failure_code: None,
        })
        .unwrap();
        let mut attempt = store
            .begin_attempt(&run, unit, &request_id, &request_pin)
            .unwrap();
        let attempt_path = store.root.join(&attempt.directory);
        for (name, data) in [
            ("request-body.json", prepared.body),
            ("response.bin", response),
            ("receipt.json", receipt),
        ] {
            let path = attempt_path.join(name);
            fs::write(&path, &data).unwrap();
            original_artifacts.push((path, data));
        }
        attempt.state = "sent".into();
        store.update_attempt(&run, &attempt).unwrap();
        fixture.reserve_sent(&mut budget, &run, &attempt);
    }
    assert_eq!(budget.status().unwrap().pending_reserved_tokens, 4000);
    drop(budget);
    drop(store);

    let store = Store::open(&fixture.project).unwrap().unwrap();
    let config = store.config(&run).unwrap();
    let mut budget = BudgetAuthority::open(&config.usage_ledger).unwrap();
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    assert_eq!(
        config.strategy_version().unwrap(),
        SENTENCE_REQUEST_STRATEGY
    );
    for _ in 0..2 {
        super::super::execute(
            &fixture.project,
            &run,
            &store,
            &config,
            "noetome-test-artificial-credential-never-in-source",
            &mut budget,
            &cancel,
        )
        .unwrap();
        let summary = store.summary(&run).unwrap();
        assert_eq!(
            (
                summary.attempts,
                summary.units_confirmed,
                summary.units_failed,
                summary.atoms,
                summary.ir_revision
            ),
            (2, 2, 0, 2, 2)
        );
        assert_eq!(summary.unresolved_pages, 1);
        assert_eq!(summary.status, "needs_review");
        let usage = budget.status().unwrap();
        assert_eq!(
            (
                usage.accounted_tokens,
                usage.pending_reserved_tokens,
                usage.model_attempts
            ),
            (400, 0, 3)
        );
    }
    let result = store.query(&run, "pages", 0, 50, "").unwrap();
    assert_eq!(result["items"][0]["status"], "text_ready");
    assert_eq!(result["items"][0]["compile_issues"], json!(cuts));
    drop(budget);
    drop(store);
    for (path, original) in original_artifacts {
        assert_eq!(fs::read(path).unwrap(), original);
    }

    let output = fixture._temp.path().join("sentence-recovered-vault");
    super::super::export(&fixture.project, &run, &output).unwrap();
    let locations =
        fs::read_to_string(output.join(".noetome-index/source-locations.ndjson")).unwrap();
    let location: Value = serde_json::from_str(&locations).unwrap();
    assert_eq!(location["source_issues"], json!([]));
    assert_eq!(location["compile_issues"], json!(cuts));
    assert_eq!(location["page_sha256"], page_sha.as_str());
    let note = fs::read_to_string(output.join("处理范围.md")).unwrap();
    assert!(note.contains("### 物理页 1"));
    assert!(note.contains(page_sha));
    assert!(note.contains("UTF-8 字节切点 255"));
}

#[test]
fn completed_receipt_without_saved_pins_recovers_budget_and_one_stable_batch() {
    let fixture = Fixture::new(&[("Diffusion recovered original meaning.", "text_ready")]);
    let (store, run) = fixture.run();
    let unit = fixture.prepare_all(&store, &run).remove(0);
    let mut budget = fixture.authority();
    let (attempt, _) = fixture.originals(&store, &run, &unit, &[], false, |_| {});
    fixture.reserve_sent(&mut budget, &run, &attempt);
    assert!(attempt.response_sha256.is_none());
    assert!(attempt.receipt_sha256.is_none());
    assert_eq!(budget.status().unwrap().pending_reserved_tokens, 2000);
    super::super::finish(
        &fixture.project,
        &run,
        &store,
        &fixture.config,
        &mut budget,
        &unit,
        &attempt,
        "noetome-test-artificial-credential-never-in-source",
    )
    .unwrap();
    let summary = store.summary(&run).unwrap();
    assert_eq!(
        (
            summary.ir_revision,
            summary.units_confirmed,
            summary.concepts,
            summary.atoms,
            summary.evidence
        ),
        (1, 1, 1, 1, 1)
    );
    let status = budget.status().unwrap();
    assert_eq!(
        (
            status.accounted_tokens,
            status.pending_reserved_tokens,
            status.model_attempts
        ),
        (250, 0, 2)
    );
    let saved = store.attempts(&run).unwrap().remove(0);
    assert_eq!(saved.state, "accepted");
    assert!(saved.response_sha256.is_some());
    assert!(saved.receipt_sha256.is_some());
    let concepts = store.query(&run, "concepts", 0, 50, "").unwrap();
    let balance = encoded(&status).unwrap();
    // Accepted requests are absent from ordinary resume; a private duplicate cannot demote them.
    assert!(store.attempts_needing_recovery(&run).unwrap().is_empty());
    assert!(
        super::super::finish(
            &fixture.project,
            &run,
            &store,
            &fixture.config,
            &mut budget,
            &unit,
            &saved,
            "noetome-test-artificial-credential-never-in-source"
        )
        .is_err()
    );
    assert_eq!(store.query(&run, "concepts", 0, 50, "").unwrap(), concepts);
    assert_eq!(encoded(&budget.status().unwrap()).unwrap(), balance);
    drop(store);
    drop(budget);
    let reopened = Store::open(&fixture.project).unwrap().unwrap();
    let mut authority = BudgetAuthority::open(&fixture.config.usage_ledger).unwrap();
    assert!(reopened.attempts_needing_recovery(&run).unwrap().is_empty());
    assert_eq!(
        reopened.query(&run, "concepts", 0, 50, "").unwrap(),
        concepts
    );
    assert_eq!(encoded(&authority.status().unwrap()).unwrap(), balance);
}

#[test]
fn already_settled_receipt_before_ir_commit_replays_without_second_charge() {
    let fixture = Fixture::new(&[("Diffusion replayed original meaning.", "text_ready")]);
    let (store, run) = fixture.run();
    let unit = fixture.prepare_all(&store, &run).remove(0);
    let mut budget = fixture.authority();
    let (attempt, _) = fixture.sealed(&store, &run, &unit, &[], |_| {});
    fixture.reserve_sent(&mut budget, &run, &attempt);
    let response = fs::read(store.root.join(&attempt.directory).join("response.bin")).unwrap();
    let settlement = BudgetSettlement {
        network_attempts: 1,
        usage: provider::usage(&response),
        receipt_sha256: attempt.receipt_sha256.clone().unwrap(),
    };
    let key = super::super::key(&run, &attempt);
    budget.settle(&key, &settlement).unwrap();
    let paid = encoded(&budget.status().unwrap()).unwrap();
    assert_eq!(store.summary(&run).unwrap().ir_revision, 0);
    drop(store);
    drop(budget);
    // Restart after the ledger commit, before the knowledge transaction.
    let store = Store::open(&fixture.project).unwrap().unwrap();
    let mut budget = BudgetAuthority::open(&fixture.config.usage_ledger).unwrap();
    let recover = store.attempts_needing_recovery(&run).unwrap().remove(0);
    super::super::finish(
        &fixture.project,
        &run,
        &store,
        &fixture.config,
        &mut budget,
        &unit,
        &recover,
        "noetome-test-artificial-credential-never-in-source",
    )
    .unwrap();
    assert_eq!(encoded(&budget.status().unwrap()).unwrap(), paid);
    assert_eq!(store.summary(&run).unwrap().ir_revision, 1);
    assert_eq!(
        budget.attempt(&key).unwrap().unwrap().state,
        BudgetAttemptState::Known
    );
    budget.settle(&key, &settlement).unwrap();
    assert_eq!(encoded(&budget.status().unwrap()).unwrap(), paid);
    assert!(store.attempts_needing_recovery(&run).unwrap().is_empty());
    assert_eq!(store.query(&run, "atoms", 0, 50, "").unwrap()["total"], 1);
}

#[test]
fn pausing_global_failure_preserves_stop_and_only_explicit_retry_clears_it() {
    let fixture = Fixture::new(&[(
        "Diffusion retained after authentication failure.",
        "text_ready",
    )]);
    let (store, run) = fixture.run();
    let unit = fixture.prepare_all(&store, &run).remove(0);
    store
        .mark_unit_failed(
            &run,
            &unit.unit_id,
            "COMPILE_REQUEST_FAILED",
            "authored auth failure",
        )
        .unwrap();
    store
        .set_error(&run, "COMPILE_REQUEST_FAILED", "authored auth failure")
        .unwrap();
    store.set_status(&run, "failed", "extracting").unwrap();
    store.pause(&run).unwrap();
    let stopped = store.summary(&run).unwrap();
    assert_eq!(stopped.status, "failed");
    assert_eq!(stopped.error.unwrap().code, "COMPILE_REQUEST_FAILED");
    assert!(store.should_stop(&run).unwrap());
    let mut authority = fixture.authority();
    let before = encoded(&authority.status().unwrap()).unwrap();
    let resumed = super::super::run(
        &fixture.project,
        &run,
        std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    )
    .unwrap();
    assert_eq!(resumed.status, "failed");
    assert_eq!(resumed.error.unwrap().code, "COMPILE_REQUEST_FAILED");
    assert_eq!(encoded(&authority.status().unwrap()).unwrap(), before);
    assert_eq!(
        store.summary(&run).unwrap().error.unwrap().message,
        "authored auth failure"
    );
    store.retry_failed(&run).unwrap();
    let retry = store.summary(&run).unwrap();
    assert_eq!(retry.status, "queued");
    assert!(retry.error.is_none());
    assert!(!store.should_stop(&run).unwrap());
    store
        .set_error(&run, "COMPILE_BUDGET", "authored budget stop")
        .unwrap();
    store.set_status(&run, "budget_stop", "extracting").unwrap();
    store.pause(&run).unwrap();
    assert_eq!(store.summary(&run).unwrap().status, "budget_stop");
    store.cancel(&run).unwrap();
    assert_eq!(store.summary(&run).unwrap().status, "cancelled");
}

#[test]
fn second_store_watchers_close_without_losing_first_connection_controls_or_writes() {
    let fixture = Fixture::new(&[(
        "Diffusion controlled across live connections.",
        "text_ready",
    )]);
    let (store, run) = fixture.run();
    fixture.prepare_all(&store, &run);
    let _lease = store.lease(&run).unwrap();
    let project = fixture.project.clone();
    let observed_run = run.clone();
    std::thread::spawn(move || {
        for _ in 0..5 {
            let watcher = Store::open(&project).unwrap().unwrap();
            assert!(!watcher.should_stop(&observed_run).unwrap());
        }
        let control = Store::open(&project).unwrap().unwrap();
        control.pause(&observed_run).unwrap();
    })
    .join()
    .unwrap();
    assert!(store.should_stop(&run).unwrap());
    for index in 0..5 {
        store.resume(&run).unwrap();
        store
            .set_error(
                &run,
                "AUTHORED_WATCHER_WRITE",
                &format!("persistent write {index}"),
            )
            .unwrap();
        let project = fixture.project.clone();
        let observed_run = run.clone();
        let value = std::thread::spawn(move || {
            Store::open(&project)
                .unwrap()
                .unwrap()
                .summary(&observed_run)
                .unwrap()
                .error
                .unwrap()
                .message
        })
        .join()
        .unwrap();
        assert_eq!(value, format!("persistent write {index}"));
    }
    assert!(store.root.join("compile.sqlite-wal").is_file());
    assert!(store.root.join("compile.sqlite-shm").is_file());
}

#[test]
fn external_sqlite_control_keeps_live_wal_mapping_and_first_connection_sees_flags() {
    let fixture = Fixture::new(&[(
        "Diffusion controlled from an independent process.",
        "text_ready",
    )]);
    let (store, run) = fixture.run();
    fixture.prepare_all(&store, &run);
    let _lease = store.lease(&run).unwrap();
    let wal = store.root.join("compile.sqlite-wal");
    let shm = store.root.join("compile.sqlite-shm");
    let wal_identity = sqlite_identity(&wal).unwrap();
    let shm_identity = sqlite_identity(&shm).unwrap();
    // Repeated status checks previously opened/closed live DB and SHM files,
    // releasing POSIX locks and letting this controller delete the worker's WAL.
    for _ in 0..3 {
        assert!(!store.should_stop(&run).unwrap());
    }
    let python = std::env::var_os("NOETOME_TEST_PYTHON").unwrap_or_else(|| "python".into());
    let controller=std::process::Command::new(python).args(["-I","-B","-c","import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); c.execute('UPDATE runs SET pause_requested=1 WHERE run_id=?',(sys.argv[2],)); c.commit(); c.close()"]).arg(store.root.join("compile.sqlite")).arg(&run).output().unwrap();
    assert!(
        controller.status.success(),
        "independent SQLite controller: {}",
        String::from_utf8_lossy(&controller.stderr)
    );
    assert!(
        store.should_stop(&run).unwrap(),
        "live worker must see the controller's committed flag"
    );
    assert_eq!(sqlite_identity(&wal).unwrap(), wal_identity);
    assert_eq!(sqlite_identity(&shm).unwrap(), shm_identity);
    store.resume(&run).unwrap();
    assert!(!store.should_stop(&run).unwrap());
    store
        .set_error(
            &run,
            "AFTER_EXTERNAL_CONTROL",
            "first connection still writes same database",
        )
        .unwrap();
    assert_eq!(
        Store::open(&fixture.project)
            .unwrap()
            .unwrap()
            .summary(&run)
            .unwrap()
            .error
            .unwrap()
            .code,
        "AFTER_EXTERNAL_CONTROL"
    );
}

#[cfg(unix)]
#[test]
fn held_guard_rejects_wrong_kind_and_nonordinary_socket_before_opening() {
    let temp = TempDir::new();
    let file = temp.path().join("ordinary");
    fs::write(&file, b"ordinary").unwrap();
    let directory = temp.path().join("directory");
    fs::create_dir(&directory).unwrap();
    assert_eq!(
        guarded(&file, false, true).unwrap_err().code(),
        "PROJECT_UNSAFE_PATH"
    );
    assert_eq!(
        guarded(&directory, false, false).unwrap_err().code(),
        "PROJECT_UNSAFE_PATH"
    );
    let socket = temp.path().join("socket");
    let _listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    assert_eq!(
        guarded(&socket, false, false).unwrap_err().code(),
        "PROJECT_UNSAFE_PATH"
    );
}

#[test]
fn scope_queries_include_unprepared_pages_and_count_pending_or_failed_page_once() {
    let fixture = Fixture::new(&[
        ("Diffusion first meaning.", "text_ready"),
        ("Diffusion second meaning.", "needs_review"),
        ("", "blank"),
    ]);
    let (store, run) = fixture.run();
    let initial = store.query(&run, "pages", 0, 2, "").unwrap();
    assert_eq!(initial["total"], 3);
    assert_eq!(initial["items"].as_array().unwrap().len(), 2);
    assert_eq!(initial["items"][0]["status"], "unprepared");
    assert!(initial["items"][0]["page_sha256"].is_null());
    let initial_summary = store.summary(&run).unwrap();
    assert_eq!(
        (
            initial_summary.selected_pages,
            initial_summary.prepared_pages,
            initial_summary.unprepared_pages,
            initial_summary.failed_pages
        ),
        (3, 0, 3, 0)
    );
    let first = fixture.unit(1);
    let mut second = fixture.unit(2);
    second.issue_codes.push("SOURCE_REVIEW".into());
    store
        .save_page(
            &run,
            &fixture.scope,
            1,
            &fixture.pages[0].2,
            "text_ready",
            vec![first.clone()],
            vec![],
        )
        .unwrap();
    store
        .save_page(
            &run,
            &fixture.scope,
            2,
            &fixture.pages[1].2,
            "needs_review",
            vec![second.clone()],
            vec![json!({"code":"SOURCE_REVIEW"})],
        )
        .unwrap();
    store
        .save_page(
            &run,
            &fixture.scope,
            3,
            &fixture.pages[2].2,
            "blank",
            vec![],
            vec![],
        )
        .unwrap();
    assert_eq!(store.summary(&run).unwrap().unresolved_pages, 2);
    let (a, b) = fixture.sealed(&store, &run, &first, &[], |_| {});
    store.commit_batch(&run, &first, &a, b).unwrap();
    store
        .mark_unit_failed(
            &run,
            &second.unit_id,
            "AUTHORED_FAILURE",
            "failed comparison",
        )
        .unwrap();
    assert_eq!(
        store.summary(&run).unwrap().unresolved_pages,
        1,
        "source review and failed unit describe the same page"
    );
    let final_summary = store.summary(&run).unwrap();
    assert_eq!(
        (
            final_summary.prepared_pages,
            final_summary.unprepared_pages,
            final_summary.failed_pages
        ),
        (3, 0, 1)
    );
    let pages = store.query(&run, "pages", 1, 50, "").unwrap();
    assert_eq!(pages["items"][0]["page_number"], 2);
    assert_eq!(pages["items"][0]["units_failed"], 1);
    assert_eq!(pages["items"][1]["status"], "blank");
    let units = store.query(&run, "units", 0, 50, "").unwrap();
    assert_eq!(units["total"], 2);
    assert_eq!(units["items"][0]["status"], "confirmed");
    assert_eq!(units["items"][1]["status"], "failed");
    assert!(units["items"][0].get("text").is_none());
    assert_eq!(units["items"][1]["issue_codes"], json!(["SOURCE_REVIEW"]));
    assert_eq!(
        units["items"][0]["excerpt_sha256"],
        sha256(first.text.as_bytes())
    );
    assert!(store.query(&run, "pages", 0, 1, "Diffusion").is_err());
}

#[test]
fn foreign_root_database_and_attempt_replacements_are_rejected() {
    let fixture = Fixture::new(&[("Diffusion text.", "text_ready")]);
    let rogue = fixture.project.join(".noetome-compile");
    fs::create_dir(&rogue).unwrap();
    fs::write(rogue.join("valuable.txt"), b"preserve").unwrap();
    assert!(Store::create(&fixture.project).is_err());
    assert_eq!(fs::read(rogue.join("valuable.txt")).unwrap(), b"preserve");
    fs::remove_file(rogue.join("valuable.txt")).unwrap();
    fs::remove_dir(rogue).unwrap();
    let (store, run) = fixture.run();
    let unit = fixture.prepare_all(&store, &run).remove(0);
    let a = store
        .begin_attempt(&run, &unit, &Uuid::new_v4().to_string(), &"a".repeat(64))
        .unwrap();
    let path = store.root.join(&a.directory);
    fs::rename(&path, path.with_extension("retained")).unwrap();
    fs::create_dir(&path).unwrap();
    assert!(store.update_attempt(&run, &a).is_err());
    drop(store);
    let db = fixture.project.join(".noetome-compile/compile.sqlite");
    let saved = db.with_extension("retained");
    fs::rename(&db, &saved).unwrap();
    fs::copy(&saved, &db).unwrap();
    assert!(Store::open(&fixture.project).is_err());
}

#[cfg(unix)]
#[test]
fn real_symlinks_hardlinks_and_wal_redirection_reject_without_target_writes() {
    use std::os::unix::fs::symlink;
    for alias in ["root", "database", "wal"] {
        let fixture = Fixture::new(&[("Diffusion text.", "text_ready")]);
        let outside = fixture._temp.path().join("outside");
        fs::create_dir(&outside).unwrap();
        let valuable = outside.join("valuable");
        fs::write(&valuable, b"do not touch").unwrap();
        if alias == "root" {
            symlink(&outside, fixture.project.join(".noetome-compile")).unwrap();
        } else {
            let (store, _) = fixture.run();
            drop(store);
            let root = fixture.project.join(".noetome-compile");
            if alias == "database" {
                fs::remove_file(root.join("compile.sqlite")).unwrap();
                fs::hard_link(&valuable, root.join("compile.sqlite")).unwrap();
            } else {
                symlink(&valuable, root.join("compile.sqlite-wal")).unwrap();
            }
        }
        assert!(Store::create(&fixture.project).is_err(), "{alias}");
        assert_eq!(fs::read(&valuable).unwrap(), b"do not touch");
    }
}

#[cfg(windows)]
#[test]
fn native_directory_junction_and_database_hardlink_reject_without_target_writes() {
    for alias in ["junction", "hardlink"] {
        let fixture = Fixture::new(&[("Diffusion text.", "text_ready")]);
        let outside = fixture._temp.path().join("outside");
        fs::create_dir(&outside).unwrap();
        let valuable = outside.join("valuable");
        fs::write(&valuable, b"do not touch").unwrap();
        let root = fixture.project.join(".noetome-compile");
        if alias == "junction" {
            let result = std::process::Command::new("cmd.exe")
                .args(["/D", "/C", "mklink", "/J"])
                .arg(&root)
                .arg(&outside)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "actual native junction setup: {}",
                String::from_utf8_lossy(&result.stderr)
            );
        } else {
            let (store, _) = fixture.run();
            drop(store);
            fs::remove_file(root.join("compile.sqlite")).unwrap();
            fs::hard_link(&valuable, root.join("compile.sqlite")).unwrap();
        }
        assert!(Store::create(&fixture.project).is_err(), "{alias}");
        assert_eq!(fs::read(&valuable).unwrap(), b"do not touch");
        if alias == "junction" {
            fs::remove_dir(&root).unwrap();
        }
    }
}

#[test]
fn local_openai_fake_http_smoke() {
    local_http_smoke(false);
}

#[test]
fn metered_execute_round_trips_http_without_output_cap() {
    local_http_smoke(true);
}

fn local_http_smoke(metered: bool) {
    use std::io::{Read, Write};
    let mut fixture = Fixture::new(&[("Authored local smoke text.", "text_ready")]);
    fixture.config.transport_mode = "local_openai".into();
    fixture.config.credential_mode = Some("none".into());
    fixture.config.credential_env.clear();
    fixture.config.model = "authored-local-model".into();
    if metered {
        fixture.config = fixture.config.with_metering();
    }
    fixture.config.usage_ledger = fixture._temp.path().join("local-openai.usage.json");
    let budget = fixture.authority();
    drop(budget);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    fixture.config.endpoint = format!(
        "http://{}/v1/chat/completions",
        listener.local_addr().unwrap()
    );
    let server = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(std::time::Duration::from_secs(10)))
            .unwrap();
        let mut raw = Vec::new();
        let (offset, length) = loop {
            let mut buf = [0; 4096];
            let n = socket.read(&mut buf).unwrap();
            assert!(n > 0);
            raw.extend_from_slice(&buf[..n]);
            if let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                let headers = String::from_utf8_lossy(&raw[..i]).to_lowercase();
                assert!(!headers.contains("authorization:"));
                let length: usize = headers
                    .lines()
                    .find_map(|l| {
                        l.strip_prefix("content-length:")
                            .map(|v| v.trim().parse().unwrap())
                    })
                    .unwrap();
                if raw.len() >= i + 4 + length {
                    break (i + 4, length);
                }
            }
        };
        let body: Value = serde_json::from_slice(&raw[offset..offset + length]).unwrap();
        if metered {
            assert!(
                body.get("max_tokens").is_none() && body.get("max_completion_tokens").is_none()
            );
        } else {
            assert_eq!(body["max_tokens"], 512);
        }
        let input: Value =
            serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
        let candidates = json!({"schema_version":1,"request_id":input["request"]["request_id"],"binding":input["request"]["binding"],"concepts":[],"evidence":[],"atoms":[]});
        let response=json!({"id":"fake-local-response","model":"authored-local-model","object":"chat.completion","choices":[{"index":0,"finish_reason":"stop","message":{"role":"assistant","content":candidates.to_string()}}],"usage":{"prompt_tokens":12,"completion_tokens":8,"total_tokens":20,"completion_tokens_details":{"reasoning_tokens":3}}}).to_string();
        write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",response.len(),response).unwrap();
    });
    let (_store, run) = fixture.run();
    super::super::run(
        &fixture.project,
        &run,
        std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    )
    .unwrap();
    server.join().unwrap();
    assert_eq!(
        BudgetAuthority::open(&fixture.config.usage_ledger)
            .unwrap()
            .status()
            .unwrap()
            .accounted_tokens,
        120
    );
}

#[test]
fn local_http_test_credential_rejects_non_test_values() {
    let fixture = Fixture::new(&[("Authored credential validation.", "text_ready")]);
    let config = &fixture.config;
    super::super::validate_credential(config, "noetome-test-authored-credential").unwrap();
    for credential in [
        "sk-authored-non-test-credential",
        "",
        "noetome-test-has space",
        "noetome-test-has\nnewline",
    ] {
        let failure = super::super::validate_credential(config, credential).unwrap_err();
        assert_eq!(failure.code(), "COMPILE_CREDENTIAL", "{credential:?}");
    }
    let overlong = format!("noetome-test-{}", "x".repeat(8192));
    assert_eq!(
        super::super::validate_credential(config, &overlong)
            .unwrap_err()
            .code(),
        "COMPILE_CREDENTIAL"
    );
}

#[test]
fn metered_receipt_keeps_content_and_accounts_above_legacy_limits() {
    let mut fixture = Fixture::new(&[("Diffusion has authored budget evidence.", "text_ready")]);
    fixture.config = fixture.config.clone().with_metering();
    let (store, run) = fixture.run();
    let unit = fixture.prepare_all(&store, &run).remove(0);
    let (attempt, _) = fixture.originals(&store, &run, &unit, &[], false, |_| {});
    let body: Value = serde_json::from_slice(
        &fs::read(
            store
                .root
                .join(&attempt.directory)
                .join("request-body.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(body.get("max_tokens").is_none());
    assert!(body.get("max_completion_tokens").is_none());
    rewrite_authored_receipt(&store, &attempt, 1397, 9454, 200, true, None);
    let mut budget = fixture.authority();
    let key = super::super::key(&run, &attempt);
    let request = BudgetRequest {
        key: key.clone(),
        request_sha256: attempt.request_sha256.clone(),
        reserved_tokens: 1_000_001,
    };
    assert_eq!(
        budget.reserve(&request).unwrap_err().code(),
        "PRODUCTION_BUDGET_STOP"
    );
    budget.reserve_metered(&request).unwrap();
    assert!(budget.status().unwrap().overrun_tokens > 0);
    budget.mark_metered_sent_if(&key, || Ok(())).unwrap();
    assert_eq!(
        budget
            .mark_metered_sent_if(&key, || Ok(()))
            .unwrap_err()
            .code(),
        "PRODUCTION_BUDGET_ALREADY_SENT"
    );
    super::super::finish(
        &fixture.project,
        &run,
        &store,
        &fixture.config,
        &mut budget,
        &unit,
        &attempt,
        "noetome-test-artificial-credential-never-in-source",
    )
    .unwrap();
    let summary = store.summary(&run).unwrap();
    assert_eq!(summary.bound_provider.unwrap()["metered"], true);
    assert_eq!((summary.units_confirmed, summary.atoms), (1, 1));
    let paid = budget.status().unwrap();
    assert_eq!(
        (
            paid.accounted_tokens,
            paid.pending_reserved_tokens,
            paid.model_attempts
        ),
        (10_951, 0, 2)
    );
}

#[test]
fn metered_retries_still_record_unknown_usage_and_never_reuse_a_send() {
    let fixture = Fixture::new(&[("Diffusion has authored budget evidence.", "text_ready")]);
    let mut budget = fixture.authority();
    let run_id = Uuid::new_v4().to_string();
    let unit_id = Uuid::new_v4().to_string();
    for attempt_no in 1..=3 {
        let key = crate::production_budget::BudgetAttemptKey {
            run_id: run_id.clone(),
            unit_id: unit_id.clone(),
            request_id: Uuid::new_v4().to_string(),
            attempt_no,
        };
        let request = BudgetRequest {
            key: key.clone(),
            request_sha256: "b".repeat(64),
            reserved_tokens: 600_000,
        };
        budget.reserve_metered(&request).unwrap();
        budget.mark_metered_sent_if(&key, || Ok(())).unwrap();
        budget
            .settle(
                &key,
                &BudgetSettlement {
                    network_attempts: 1,
                    usage: None,
                    receipt_sha256: "a".repeat(64),
                },
            )
            .unwrap();
        assert!(budget.mark_metered_sent_if(&key, || Ok(())).is_err());
    }
    let record = budget.status().unwrap();
    assert_eq!(
        (
            record.accounted_tokens,
            record.pending_reserved_tokens,
            record.model_attempts
        ),
        (100, 1_800_000, 4)
    );
    assert!(record.overrun_tokens > 0);
}

#[test]
fn finish_rejects_usage_over_request_limits_after_accounting() {
    for case in [
        "exact_limits",
        "input_over_limit",
        "output_over_limit",
        "total_over_reservation",
        "large_output_over_limit",
    ] {
        let fixture = Fixture::new(&[("Diffusion has authored budget evidence.", "text_ready")]);
        let (store, run) = fixture.run();
        let unit = fixture.prepare_all(&store, &run).remove(0);
        let (attempt, _) = fixture.originals(&store, &run, &unit, &[], false, |_| {});
        let input_limit = fs::read(
            store
                .root
                .join(&attempt.directory)
                .join("request-body.json"),
        )
        .unwrap()
        .len() as u64
            + 1024;
        let output_limit = fixture.config.max_output_tokens;
        let (input, output, reserved) = match case {
            "exact_limits" => (input_limit, output_limit, input_limit + output_limit),
            "input_over_limit" => (input_limit + 1, 0, input_limit + output_limit),
            "output_over_limit" => (12, output_limit + 1, input_limit + output_limit),
            "total_over_reservation" => (12, 8, 19),
            "large_output_over_limit" => (12, 100000, input_limit + output_limit),
            _ => unreachable!(),
        };
        rewrite_authored_receipt(&store, &attempt, input, output, 200, true, None);
        let mut budget = fixture.authority();
        let key = super::super::key(&run, &attempt);
        budget
            .reserve(&BudgetRequest {
                key: key.clone(),
                request_sha256: attempt.request_sha256.clone(),
                reserved_tokens: reserved,
            })
            .unwrap();
        budget.mark_sent(&key).unwrap();
        let result = super::super::finish(
            &fixture.project,
            &run,
            &store,
            &fixture.config,
            &mut budget,
            &unit,
            &attempt,
            "noetome-test-artificial-credential-never-in-source",
        );
        if case == "exact_limits" {
            result.unwrap();
            assert_eq!(store.summary(&run).unwrap().units_confirmed, 1);
            assert_eq!(store.summary(&run).unwrap().ir_revision, 1);
        } else {
            assert_eq!(result.unwrap_err().code(), "COMPILE_BUDGET_STOP", "{case}");
            let summary = store.summary(&run).unwrap();
            assert_eq!(
                (summary.ir_revision, summary.units_confirmed, summary.atoms),
                (0, 0, 0),
                "{case}"
            );
        }
        let paid = budget.status().unwrap();
        assert_eq!(paid.accounted_tokens, 100 + input + output, "{case}");
        assert_eq!(paid.pending_reserved_tokens, 0, "{case}");
        assert_eq!(paid.model_attempts, 2, "{case}");
        assert!(
            paid.remaining_tokens > 0,
            "fixture must not stop through cumulative exhaustion"
        );
        assert_eq!(
            budget.attempt(&key).unwrap().unwrap().state,
            BudgetAttemptState::Known
        );
        if case != "exact_limits" {
            // A replay after accounting must neither charge twice nor commit forbidden knowledge.
            assert!(
                super::super::finish(
                    &fixture.project,
                    &run,
                    &store,
                    &fixture.config,
                    &mut budget,
                    &unit,
                    &attempt,
                    "noetome-test-artificial-credential-never-in-source",
                )
                .is_err()
            );
            assert_eq!(
                budget.status().unwrap().accounted_tokens,
                paid.accounted_tokens
            );
            assert_eq!(store.summary(&run).unwrap().atoms, 0);
        }
    }
}

#[test]
fn r01_budget_permit_rechecks_durable_stop_under_the_write_lock() {
    for cancel in [false, true] {
        let fixture = Fixture::new(&[("Authored pause while waiting.", "text_ready")]);
        let mut budget = fixture.authority();
        let (store, run) = fixture.run();
        let controller = Store::open(&fixture.project).unwrap().unwrap();
        let unit = fixture.prepare_all(&store, &run).remove(0);
        let body = b"authored request";
        let mut attempt = store
            .begin_attempt(&run, &unit, &Uuid::new_v4().to_string(), &sha256(body))
            .unwrap();
        let directory = store.root.join(&attempt.directory);
        fs::write(directory.join("request-body.json"), body).unwrap();
        let key = super::super::key(&run, &attempt);
        budget
            .reserve(&BudgetRequest {
                key: key.clone(),
                request_sha256: sha256(body),
                reserved_tokens: 2000,
            })
            .unwrap();
        attempt.state = "sending".into();
        store.update_attempt(&run, &attempt).unwrap();
        let contender = Connection::open(crate::production_budget::default_database_path(
            &fixture.config.usage_ledger,
        ))
        .unwrap();
        contender.busy_timeout(Duration::ZERO).unwrap();
        assert!(!store.should_stop(&run).unwrap());
        let failure = budget
            .mark_sent_if(&key, || {
                let locked = contender.execute_batch("BEGIN IMMEDIATE").unwrap_err();
                assert_eq!(
                    locked.sqlite_error_code(),
                    Some(rusqlite::ErrorCode::DatabaseBusy)
                );
                controller.control(&run, cancel)?;
                super::super::check_stop(&store, &run, &Default::default())
            })
            .unwrap_err();
        assert_eq!(failure.code(), "COMPILE_PAUSED");
        assert_eq!(
            budget.attempt(&key).unwrap().unwrap().state,
            BudgetAttemptState::Reserved
        );
        super::super::recover_without_receipt(&store, &run, &mut budget, &attempt, &directory)
            .unwrap();
        assert_eq!(
            budget.attempt(&key).unwrap().unwrap().state,
            BudgetAttemptState::NotSent
        );
        let status = budget.status().unwrap();
        assert_eq!(
            (status.pending_reserved_tokens, status.model_attempts),
            (0, 1)
        );
    }
}

#[test]
fn r01_deadline_crossed_during_permit_recheck_rolls_back_before_first_poll() {
    let fixture = Fixture::new(&[("Authored permit timeout.", "text_ready")]);
    let mut budget = fixture.authority();
    let (store, run) = fixture.run();
    let unit = fixture.prepare_all(&store, &run).remove(0);
    let body = b"authored request";
    let mut attempt = store
        .begin_attempt(&run, &unit, &Uuid::new_v4().to_string(), &sha256(body))
        .unwrap();
    let directory = store.root.join(&attempt.directory);
    fs::write(directory.join("request-body.json"), body).unwrap();
    let key = super::super::key(&run, &attempt);
    budget
        .reserve(&BudgetRequest {
            key: key.clone(),
            request_sha256: sha256(body),
            reserved_tokens: 2000,
        })
        .unwrap();
    let timeout = Duration::from_millis(400);
    let permitting = std::cell::Cell::new(false);
    let transport = crate::extraction_api_transport::send_with_start(
        &fixture.config.endpoint,
        "",
        body,
        timeout,
        1024,
        &|started| {
            assert!(!started);
            if permitting.get() {
                std::thread::sleep(timeout);
            }
            super::super::check_stop(&store, &run, &Default::default())
        },
        |before_commit| {
            attempt.state = "sending".into();
            store.update_attempt(&run, &attempt)?;
            permitting.set(true);
            let permit = budget.mark_sent_if(&key, before_commit);
            assert!(permit.is_err());
            permit
        },
    )
    .unwrap();
    assert!(permitting.get());
    assert_eq!(transport.failure.unwrap().code(), "EXTRACT_TIMEOUT");
    assert_eq!(transport.attempts, 0);
    assert_eq!(
        budget.attempt(&key).unwrap().unwrap().state,
        BudgetAttemptState::Reserved
    );
    super::super::recover_without_receipt(&store, &run, &mut budget, &attempt, &directory).unwrap();
    assert_eq!(
        budget.attempt(&key).unwrap().unwrap().state,
        BudgetAttemptState::NotSent
    );
    let status = budget.status().unwrap();
    assert_eq!(status.pending_reserved_tokens, 0);
    assert_eq!((status.accounted_tokens, status.model_attempts), (100, 1));
    assert_eq!(store.consecutive_failures(&run).unwrap(), 0);
    assert!(store.next_unit(&run).unwrap().is_none());
    assert_eq!(store.summary(&run).unwrap().retryable_units, 1);
}

#[test]
fn r01_repeated_zero_sends_preserve_history_and_two_explicit_model_attempts() {
    let fixture = Fixture::new(&[
        ("Already confirmed.", "text_ready"),
        ("Interrupted.", "text_ready"),
    ]);
    let mut budget = fixture.authority();
    let (store, run) = fixture.run();
    store
        .connection
        .execute_batch("DROP TABLE attempts;")
        .unwrap();
    store
        .connection
        .execute_batch(&ATTEMPTS.replace("4294967295", "2"))
        .unwrap();
    store
        .connection
        .execute_batch("CREATE INDEX attempts_recovery ON attempts(run_id,state);")
        .unwrap();
    store.connection.execute_batch(DISPOSITION_PINS).unwrap();
    let units = fixture.prepare_all(&store, &run);
    let (saved, batch) = fixture.sealed(&store, &run, &units[0], &[], |_| {});
    store.commit_batch(&run, &units[0], &saved, batch).unwrap();
    let unit = &units[1];
    for number in 1..=3 {
        let failure = super::super::execute(
            &fixture.project,
            &run,
            &store,
            &fixture.config,
            "invalid\nheader",
            &mut budget,
            &Default::default(),
        )
        .unwrap_err();
        assert_eq!(failure.code(), "COMPILE_NOT_SENT");
        let summary = store.summary(&run).unwrap();
        assert_eq!(
            (
                summary.attempts,
                summary.retryable_units,
                summary.units_confirmed
            ),
            (number + 1, 1, 1)
        );
        assert!(store.next_unit(&run).unwrap().is_none());
        assert_eq!(store.consecutive_failures(&run).unwrap(), 0);
        store.retry_failed(&run).unwrap();
    }
    assert_eq!(
        store
            .query(&run, "issues", 0, 5, "COMPILE_NOT_SENT")
            .unwrap()["total"],
        3
    );
    assert_eq!(budget.status().unwrap().model_attempts, 1);
    assert_eq!(budget.status().unwrap().pending_reserved_tokens, 0);
    drop(store);
    let store = Store::open(&fixture.project).unwrap().unwrap();
    for number in 4..=5 {
        let (attempt, _) = fixture.sealed(&store, &run, unit, &[], |candidate| {
            candidate.atoms[0].atom.required = true
        });
        assert_eq!(attempt.attempt_no, number);
        fixture.reserve_sent(&mut budget, &run, &attempt);
        let failure = super::super::finish(
            &fixture.project,
            &run,
            &store,
            &fixture.config,
            &mut budget,
            unit,
            &attempt,
            "",
        )
        .unwrap_err();
        assert_eq!(failure.code(), "COMPILE_CANDIDATE_FAILED");
        assert_eq!(
            store.summary(&run).unwrap().retryable_units,
            u64::from(number == 4)
        );
        store.retry_failed(&run).unwrap();
    }
    assert!(store.next_unit(&run).unwrap().is_none());
    assert_eq!(
        store
            .attempts(&run)
            .unwrap()
            .iter()
            .filter(|attempt| attempt.state == "no_request")
            .count(),
        3
    );
    assert_eq!(
        store.query(&run, "issues", 0, 10, &unit.unit_id).unwrap()["total"],
        5
    );
    assert_eq!(budget.status().unwrap().model_attempts, 3);
    assert_eq!(store.query(&run, "atoms", 0, 5, "").unwrap()["total"], 1);
}

#[test]
fn r01_first_failure_keeps_unit_scope_and_repeated_code_keeps_both_requests() {
    let fixture = Fixture::new(&[("Authored timeout.", "text_ready")]);
    let mut budget = fixture.authority();
    let (store, run) = fixture.run();
    let unit = fixture.prepare_all(&store, &run).remove(0);
    let unit_scope = format!("unit:{}", unit.unit_id);
    for number in 1..=2 {
        if number == 2 {
            store.retry_failed(&run).unwrap();
        }
        let (attempt, _) = fixture.originals(&store, &run, &unit, &[], false, |_| {});
        fixture.reserve_sent(&mut budget, &run, &attempt);
        rewrite_authored_receipt(
            &store,
            &attempt,
            100,
            50,
            200,
            false,
            Some("EXTRACT_TIMEOUT"),
        );
        let failure = super::super::finish(
            &fixture.project,
            &run,
            &store,
            &fixture.config,
            &mut budget,
            &unit,
            &attempt,
            "",
        )
        .unwrap_err();
        assert_eq!(failure.code(), "COMPILE_REQUEST_FAILED");
        let issues = store.query(&run, "issues", 0, 10, "").unwrap();
        let rows = issues["items"].as_array().unwrap();
        assert_eq!(rows.len(), number);
        assert_eq!(
            rows.iter().filter(|row| row["scope"] == unit_scope).count(),
            1
        );
        let issue = rows
            .iter()
            .find(|row| row["detail"]["request_id"] == attempt.request_id)
            .unwrap();
        assert_eq!(issue["detail"]["unit_id"], unit.unit_id);
        assert_eq!(issue["code"], "EXTRACT_TIMEOUT");
        assert_eq!(issue["resolution"], "pending");
        if number == 2 {
            assert_eq!(issue["scope"], format!("request:{}", attempt.request_id));
        }
    }
    let held = budget.status().unwrap();
    store
        .connection
        .execute(
            "UPDATE attempts SET state='no_request' WHERE attempt_no=1",
            [],
        )
        .unwrap();
    assert!(store.retry_failed(&run).is_err());
    assert!(store.next_unit(&run).unwrap().is_none());
    let third = BudgetRequest {
        key: crate::production_budget::BudgetAttemptKey {
            run_id: run.clone(),
            unit_id: unit.unit_id.clone(),
            attempt_no: 3,
            request_id: Uuid::new_v4().to_string(),
        },
        request_sha256: sha256(b"third"),
        reserved_tokens: 2000,
    };
    assert_eq!(
        budget.reserve(&third).unwrap_err().code(),
        "COMPILE_ATTEMPT_LIMIT"
    );
    assert_eq!(budget.status().unwrap(), held);
}

#[test]
fn r01_unknown_usage_keeps_both_request_audits_and_legacy_issues() {
    let fixture = Fixture::new(&[("Missing reply.", "text_ready")]);
    let mut budget = fixture.authority();
    let (store, run) = fixture.run();
    let unit = fixture.prepare_all(&store, &run).remove(0);
    let tx = store.transaction().unwrap();
    add_issue(
        &tx,
        &run,
        &format!("unit:{}", unit.unit_id),
        "COMPILE_USAGE_UNKNOWN",
        &json!({"unit_id":unit.unit_id,"message":"legacy"}),
    )
    .unwrap();
    tx.commit().unwrap();
    let body = b"authored request with missing receipt";
    let first = store
        .begin_attempt(&run, &unit, &Uuid::new_v4().to_string(), &sha256(body))
        .unwrap();
    let directory = store.root.join(&first.directory);
    fs::write(directory.join("request-body.json"), body).unwrap();
    fixture.reserve_sent(&mut budget, &run, &first);
    super::super::recover_without_receipt(&store, &run, &mut budget, &first, &directory).unwrap();
    store.retry_failed(&run).unwrap();
    let (second, _) = fixture.originals(&store, &run, &unit, &[], false, |_| {});
    fixture.reserve_sent(&mut budget, &run, &second);
    super::super::recover_without_receipt(&store, &run, &mut budget, &first, &directory).unwrap();
    assert_eq!(
        store.attempts_needing_recovery(&run).unwrap()[0].request_id,
        second.request_id
    );
    let directory = store.root.join(&second.directory);
    let bytes = serde_json::to_vec(&provider::Receipt {
        schema_version: 1,
        request_id: second.request_id.clone(),
        request_sha256: second.request_sha256.clone(),
        status: None,
        network_attempts: 0,
        complete: false,
        response_sha256: sha256(b""),
        response_bytes: 0,
        failure_code: Some("COMPILE_PAUSED".into()),
    })
    .unwrap();
    fs::write(directory.join("receipt.json"), &bytes).unwrap();
    fs::write(directory.join("response.bin"), b"").unwrap();
    for _ in 0..2 {
        super::super::finish(
            &fixture.project,
            &run,
            &store,
            &fixture.config,
            &mut budget,
            &unit,
            &second,
            "",
        )
        .unwrap();
    }
    let issues = store
        .query(&run, "issues", 0, 5, "COMPILE_USAGE_UNKNOWN")
        .unwrap();
    assert_eq!(issues["total"], 3);
    let rows = issues["items"].as_array().unwrap();
    assert!(rows.iter().any(|row| row["detail"]["message"] == "legacy"));
    for attempt in [&first, &second] {
        let issue = rows
            .iter()
            .find(|row| row["detail"]["request_id"] == attempt.request_id)
            .unwrap();
        assert_eq!(issue["scope"], format!("request:{}", attempt.request_id));
        assert_eq!(issue["detail"]["unit_id"], unit.unit_id);
        if attempt.attempt_no == 2 {
            assert_eq!(issue["detail"]["unsealed_receipt_sha256"], sha256(&bytes));
        }
    }
    assert_eq!(budget.status().unwrap().pending_reserved_tokens, 4000);
    assert_eq!(store.summary(&run).unwrap().retryable_units, 0);
    let held = budget.status().unwrap();
    store
        .connection
        .execute(
            "UPDATE attempts SET state='no_request' WHERE attempt_no=1",
            [],
        )
        .unwrap();
    assert_eq!(
        store.retry_failed(&run).unwrap_err().code(),
        "PRODUCTION_BUDGET_INTEGRITY"
    );
    store
        .connection
        .execute("UPDATE units SET status='pending'", [])
        .unwrap();
    assert!(
        store
            .begin_attempt(&run, &unit, &Uuid::new_v4().to_string(), &sha256(body))
            .is_err()
    );
    assert_eq!(store.attempts(&run).unwrap().len(), 2);
    assert_eq!(budget.status().unwrap(), held);
}

#[test]
fn r01_review_stop_before_network_poll_or_request_build_releases_only_zero_send() {
    for mode in ["pause", "cancel", "invalid_header"] {
        let fixture = Fixture::new(&[("Authored preflight interruption.", "text_ready")]);
        let mut budget = fixture.authority();
        let (store, run) = fixture.run();
        fixture.prepare_all(&store, &run);
        let control = match mode {
            "pause" => "UPDATE runs SET pause_requested=1 WHERE run_id=NEW.run_id;",
            "cancel" => "UPDATE runs SET cancel_requested=1 WHERE run_id=NEW.run_id;",
            _ => "SELECT RAISE(ABORT,'invalid header reached send');",
        };
        store
            .connection
            .execute_batch(&format!(
                "CREATE TRIGGER stop_before_poll AFTER UPDATE OF state ON attempts
             WHEN NEW.state IN ('sending','sent') BEGIN {control} END;"
            ))
            .unwrap();
        let invalid = mode == "invalid_header";
        let stopped = super::super::execute(
            &fixture.project,
            &run,
            &store,
            &fixture.config,
            if invalid { "invalid\nheader" } else { "" },
            &mut budget,
            &Default::default(),
        )
        .unwrap_err();
        assert_eq!(
            stopped.code(),
            if invalid {
                "COMPILE_NOT_SENT"
            } else {
                "COMPILE_PAUSED"
            }
        );
        let attempt = store.attempts(&run).unwrap().remove(0);
        let bytes = fs::read(store.root.join(&attempt.directory).join("receipt.json")).unwrap();
        let receipt: provider::Receipt = serde_json::from_slice(&bytes).unwrap();
        assert_eq!((receipt.network_attempts, receipt.response_bytes), (0, 0));
        assert_eq!(
            receipt.failure_code.as_deref(),
            Some(if invalid {
                "EXTRACT_API_TRANSPORT"
            } else {
                "COMPILE_PAUSED"
            })
        );
        let key = super::super::key(&run, &attempt);
        let record = budget.attempt(&key).unwrap().unwrap();
        assert_eq!(record.state, BudgetAttemptState::NotSent);
        assert_eq!(record.settlement.unwrap().receipt_sha256, sha256(&bytes));
        assert!(budget.mark_sent(&key).is_err());
        assert!(store.attempts_needing_recovery(&run).unwrap().is_empty());
        assert_eq!(store.consecutive_failures(&run).unwrap(), 0);
        let total = budget.status().unwrap();
        assert_eq!(
            (
                total.accounted_tokens,
                total.pending_reserved_tokens,
                total.model_attempts
            ),
            (100, 0, 1)
        );
    }
}

#[test]
fn r01_pre_poll_pause_recovers_zero_receipt_after_crash_before_sealing() {
    let fixture = Fixture::new(&[("Authored pause before permit.", "text_ready")]);
    let (store, run) = fixture.run();
    fixture.prepare_all(&store, &run);
    let mut budget = fixture.authority();
    store.connection.execute_batch(
        "CREATE TEMP TRIGGER pause_before_permit AFTER UPDATE OF state ON attempts
         WHEN NEW.state='sending' BEGIN UPDATE runs SET pause_requested=1 WHERE run_id=NEW.run_id; END;
         CREATE TEMP TRIGGER interrupt_before_seal BEFORE UPDATE OF state ON attempts
         WHEN NEW.state='response_saved' BEGIN SELECT RAISE(ABORT,'before seal'); END;",
    ).unwrap();
    let execute = |store: &Store, budget: &mut BudgetAuthority| {
        super::super::execute(
            &fixture.project,
            &run,
            store,
            &fixture.config,
            "",
            budget,
            &Default::default(),
        )
        .unwrap_err()
    };
    assert_eq!(execute(&store, &mut budget).code(), "COMPILE_DATABASE");
    let attempt = store.attempts_needing_recovery(&run).unwrap().remove(0);
    assert!(attempt.receipt_sha256.is_none() && attempt.response_sha256.is_none());
    let key = super::super::key(&run, &attempt);
    let path = store.root.join(&attempt.directory).join("receipt.json");
    let bytes = fs::read(&path).unwrap();
    let receipt: provider::Receipt = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(receipt.network_attempts, 0);
    assert_eq!(
        budget.attempt(&key).unwrap().unwrap().state,
        BudgetAttemptState::Reserved
    );
    drop(store);
    drop(budget);

    let store = Store::open(&fixture.project).unwrap().unwrap();
    let mut budget = BudgetAuthority::open(&fixture.config.usage_ledger).unwrap();
    assert!(store.should_stop(&run).unwrap());
    store.resume(&run).unwrap();
    assert_eq!(execute(&store, &mut budget).code(), "COMPILE_PAUSED");
    let record = budget.attempt(&key).unwrap().unwrap();
    assert_eq!(record.state, BudgetAttemptState::NotSent);
    assert_eq!(record.settlement.unwrap().receipt_sha256, sha256(&bytes));
    assert_eq!(fs::read(path).unwrap(), bytes);
    assert_eq!(store.consecutive_failures(&run).unwrap(), 0);
    assert!(store.attempts_needing_recovery(&run).unwrap().is_empty());
    let paid = budget.status().unwrap();
    assert_eq!((paid.pending_reserved_tokens, paid.model_attempts), (0, 1));
}

#[test]
fn r01_unsealed_zero_claim_after_sent_is_audited_without_refund_or_resend() {
    for mode in [
        "pause",
        "timeout",
        "changed_request",
        "changed_response",
        "wrong_id",
        "sealed",
    ] {
        let (fixture, run, attempts) =
            saved_recovery_fixture_with_transport(&["success", "success"], "local_openai");
        let store = Store::open(&fixture.project).unwrap().unwrap();
        let mut first = attempts[0].clone();
        let directory = store.root.join(&first.directory);
        let path = directory.join("receipt.json");
        if mode == "sealed" {
            first.state = "response_saved".into();
            first.receipt_sha256 = Some(sha256(&fs::read(&path).unwrap()));
            first.response_sha256 =
                Some(sha256(&fs::read(directory.join("response.bin")).unwrap()));
            store.update_attempt(&run, &first).unwrap();
        }
        let receipt = provider::Receipt {
            schema_version: 1,
            request_id: if mode == "wrong_id" {
                attempts[1].request_id.clone()
            } else {
                first.request_id.clone()
            },
            request_sha256: first.request_sha256.clone(),
            status: None,
            network_attempts: 0,
            complete: false,
            response_sha256: sha256(b""),
            response_bytes: 0,
            failure_code: Some(
                if mode == "timeout" {
                    "EXTRACT_TIMEOUT"
                } else {
                    "COMPILE_PAUSED"
                }
                .into(),
            ),
        };
        let bytes = serde_json::to_vec(&receipt).unwrap();
        fs::write(&path, &bytes).unwrap();
        fs::write(directory.join("response.bin"), b"").unwrap();
        if mode == "changed_request" {
            fs::write(directory.join("request-body.json"), b"changed").unwrap();
        } else if mode == "changed_response" {
            fs::write(directory.join("response.bin"), b"changed").unwrap();
        }
        let key = super::super::key(&run, &first);
        for _ in 0..2 {
            let summary = super::super::run(&fixture.project, &run, Default::default()).unwrap();
            assert_eq!(summary.attempts, 2);
            let paid = summary.budget.unwrap();
            assert_eq!(paid["model_attempts"], 3);
            if matches!(mode, "pause" | "timeout") {
                assert!(summary.error.is_none());
                assert_eq!((summary.units_failed, summary.units_confirmed), (1, 1));
                assert_eq!(paid["pending_reserved_tokens"], 2000);
                assert_eq!(paid["accounted_tokens"], 250);
                assert!(store.attempts_needing_recovery(&run).unwrap().is_empty());
                let issues = store
                    .query(&run, "issues", 0, 1, "COMPILE_USAGE_UNKNOWN")
                    .unwrap();
                assert_eq!(issues["total"], 1);
                let message = issues["items"][0]["detail"]["message"].as_str().unwrap();
                assert!(message.contains(&first.request_id) && message.contains(&sha256(&bytes)));
            } else {
                assert_eq!(summary.error.unwrap().code, "COMPILE_RECEIPT", "{mode}");
                assert_eq!((summary.units_failed, summary.units_confirmed), (0, 0));
                assert_eq!(paid["pending_reserved_tokens"], 4000);
                assert_eq!(store.attempts_needing_recovery(&run).unwrap().len(), 2);
                store.retry_failed(&run).unwrap();
            }
        }
        let mut budget = BudgetAuthority::open(&fixture.config.usage_ledger).unwrap();
        assert_eq!(
            budget.attempt(&key).unwrap().unwrap().state,
            BudgetAttemptState::Sent
        );
        assert!(budget.mark_sent(&key).is_err());
        assert_eq!(fs::read(path).unwrap(), bytes);
        assert!(!directory.join("not-sent.json").exists());
    }
}

#[test]
fn r01_review_pause_drains_only_started_requests_and_cancel_dominates() {
    let fixture = Fixture::new(&[("Authored pause.", "text_ready")]);
    let (store, run) = fixture.run();
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let since = std::cell::Cell::new(None);
    let check = |started| super::super::check_transfer(&store, &run, &cancel, started, &since);
    store.pause(&run).unwrap();
    assert!(check(false).is_err());
    check(true).unwrap();
    since.set(Some(std::time::Instant::now() - super::super::PAUSE_DRAIN));
    assert!(check(true).is_err());
    since.set(None);
    store.cancel(&run).unwrap();
    assert!(check(true).is_err());
}

#[test]
fn r01_review_reserved_and_not_sent_recovery_are_idempotent_at_zero_balance() {
    let fixture = Fixture::new(&[("Authored reservation.", "text_ready")]);
    let (store, run) = fixture.run();
    let mut budget = fixture.authority();
    let unit = fixture.prepare_all(&store, &run).remove(0);
    let body = b"authored request";
    let attempt = store
        .begin_attempt(&run, &unit, &Uuid::new_v4().to_string(), &sha256(body))
        .unwrap();
    let directory = store.root.join(&attempt.directory);
    fs::write(directory.join("request-body.json"), body).unwrap();
    let key = super::super::key(&run, &attempt);
    let request = BudgetRequest {
        key: key.clone(),
        request_sha256: sha256(body),
        reserved_tokens: budget.status().unwrap().remaining_tokens,
    };
    budget.reserve(&request).unwrap();
    let held = super::super::status(&fixture.project, &run).unwrap();
    assert!(held.has_recoverable_attempt);
    assert_eq!(held.budget.unwrap()["remaining_tokens"], 0);
    store
        .connection
        .execute_batch(
            "CREATE TEMP TRIGGER interrupt_after_settle BEFORE UPDATE ON units
         BEGIN SELECT RAISE(ABORT,'simulated crash before IR'); END;",
        )
        .unwrap();
    assert!(
        super::super::recover_without_receipt(&store, &run, &mut budget, &attempt, &directory)
            .is_err()
    );
    assert_eq!(
        budget.attempt(&key).unwrap().unwrap().state,
        BudgetAttemptState::NotSent
    );
    let released = encoded(&budget.status().unwrap()).unwrap();
    drop(budget);
    drop(store);
    let store = Store::open(&fixture.project).unwrap().unwrap();
    let mut budget = BudgetAuthority::open(&fixture.config.usage_ledger).unwrap();
    super::super::execute(
        &fixture.project,
        &run,
        &store,
        &fixture.config,
        "",
        &mut budget,
        &Default::default(),
    )
    .unwrap();
    assert_eq!(
        budget.reserve(&request).unwrap().state,
        BudgetAttemptState::NotSent
    );
    assert!(budget.mark_sent(&key).is_err());
    assert_eq!(encoded(&budget.status().unwrap()).unwrap(), released);
    assert_eq!(
        budget.status().unwrap().remaining_tokens,
        request.reserved_tokens
    );
    assert_eq!(store.consecutive_failures(&run).unwrap(), 0);
    assert_eq!(store.summary(&run).unwrap().retryable_units, 1);
    assert!(store.attempts_needing_recovery(&run).unwrap().is_empty());
}

#[test]
fn r01_review_sent_without_pins_or_receipt_keeps_reservation() {
    let (fixture, run, attempts) =
        saved_recovery_fixture_with_transport(&["success"], "local_openai");
    let store = Store::open(&fixture.project).unwrap().unwrap();
    let directory = store.root.join(&attempts[0].directory);
    fs::remove_file(directory.join("receipt.json")).unwrap();
    fs::remove_file(directory.join("response.bin")).unwrap();
    for _ in 0..2 {
        let stopped = super::super::run(&fixture.project, &run, Default::default()).unwrap();
        assert_eq!((stopped.units_failed, stopped.attempts), (1, 1));
        let held = stopped.budget.unwrap();
        assert_eq!(held["pending_reserved_tokens"], 2000);
        assert_eq!(held["model_attempts"], 2);
        assert_eq!(store.consecutive_failures(&run).unwrap(), 1);
        assert!(!directory.join("not-sent.json").exists());
    }
}

#[test]
fn r01_sent_without_receipt_requires_original_before_scheduling_or_retry() {
    for missing in [false, true] {
        let (fixture, run, attempts) =
            saved_recovery_fixture_with_transport(&["success", "pending"], "local_openai");
        let store = Store::open(&fixture.project).unwrap().unwrap();
        let mut budget = BudgetAuthority::open(&fixture.config.usage_ledger).unwrap();
        let held = budget.status().unwrap();
        let first = &attempts[0];
        let key = super::super::key(&run, first);
        let directory = store.root.join(&first.directory);
        let request = directory.join("request-body.json");
        fs::remove_file(directory.join("receipt.json")).unwrap();
        fs::remove_file(directory.join("response.bin")).unwrap();
        if missing {
            fs::remove_file(&request).unwrap();
        } else {
            fs::write(&request, b"changed").unwrap();
        }
        store
            .connection
            .execute_batch(
                "CREATE TRIGGER forbid_dispatch BEFORE INSERT ON attempts
                 BEGIN SELECT RAISE(ABORT,'unexpected new request'); END;",
            )
            .unwrap();
        for retry in [false, true] {
            if retry {
                store.retry_failed(&run).unwrap();
            }
            let stopped = super::super::run(&fixture.project, &run, Default::default()).unwrap();
            assert_eq!(stopped.error.unwrap().code, "COMPILE_REQUEST_CHANGED");
            assert_eq!(
                (
                    stopped.attempts,
                    stopped.units_failed,
                    stopped.units_confirmed
                ),
                (1, 0, 0)
            );
            assert_eq!(store.consecutive_failures(&run).unwrap(), 0);
            assert_eq!(
                encoded(&store.attempts_needing_recovery(&run).unwrap()).unwrap(),
                encoded(&attempts).unwrap()
            );
            assert_eq!(
                store.query(&run, "units", 1, 1, "").unwrap()["items"][0]["status"],
                "pending"
            );
            assert_eq!(
                budget.attempt(&key).unwrap().unwrap().state,
                BudgetAttemptState::Sent
            );
            assert_eq!(budget.status().unwrap(), held);
            assert!(!directory.join("not-sent.json").exists());
            assert_eq!(
                fs::read(&request).ok(),
                (!missing).then(|| b"changed".to_vec())
            );
        }
    }
}

#[test]
fn r01_prepared_without_reservation_allows_absent_but_not_changed_request() {
    for body in [None, Some("original"), Some("changed")] {
        let fixture = Fixture::new(&[("Prepared only.", "text_ready")]);
        let (store, run) = fixture.run();
        let mut budget = fixture.authority();
        let before = budget.status().unwrap();
        let unit = fixture.prepare_all(&store, &run).remove(0);
        let attempt = store
            .begin_attempt(
                &run,
                &unit,
                &Uuid::new_v4().to_string(),
                &sha256(b"original"),
            )
            .unwrap();
        let directory = store.root.join(&attempt.directory);
        if let Some(body) = body {
            fs::write(directory.join("request-body.json"), body).unwrap();
        }
        let result =
            super::super::recover_without_receipt(&store, &run, &mut budget, &attempt, &directory);
        let state = store.attempts(&run).unwrap().remove(0).state;
        if body == Some("changed") {
            assert_eq!(result.unwrap_err().code(), "COMPILE_REQUEST_CHANGED");
            assert_eq!(state, "prepared");
        } else {
            result.unwrap();
            assert_eq!(state, "no_request");
            store.retry_failed(&run).unwrap();
            assert_eq!(
                store.next_unit(&run).unwrap().unwrap().unit_id,
                unit.unit_id
            );
        }
        assert_eq!(budget.status().unwrap(), before);
    }
}

#[test]
fn r01_review_lost_settled_or_sealed_receipt_blocks_recovery_and_retry() {
    for state in [
        BudgetAttemptState::Known,
        BudgetAttemptState::Unknown,
        BudgetAttemptState::Sent,
    ] {
        let (fixture, run, attempts) =
            saved_recovery_fixture_with_transport(&["success", "success"], "local_openai");
        let store = Store::open(&fixture.project).unwrap().unwrap();
        let mut budget = BudgetAuthority::open(&fixture.config.usage_ledger).unwrap();
        let mut first = attempts[0].clone();
        let directory = store.root.join(&first.directory);
        let receipt = fs::read(directory.join("receipt.json")).unwrap();
        let response = fs::read(directory.join("response.bin")).unwrap();
        if state != BudgetAttemptState::Unknown {
            first.state = "response_saved".into();
            first.receipt_sha256 = Some(sha256(&receipt));
            first.response_sha256 = Some(sha256(&response));
            store.update_attempt(&run, &first).unwrap();
        }
        if state != BudgetAttemptState::Sent {
            let settlement = BudgetSettlement {
                network_attempts: 1,
                usage: if state == BudgetAttemptState::Known {
                    provider::usage(&response)
                } else {
                    None
                },
                receipt_sha256: sha256(&receipt),
            };
            let record = budget
                .settle(&super::super::key(&run, &first), &settlement)
                .unwrap();
            assert_eq!(record.state, state);
        }
        let paid = encoded(&budget.status().unwrap()).unwrap();
        fs::remove_file(directory.join("receipt.json")).unwrap();
        for retry in [false, true] {
            if retry {
                store.retry_failed(&run).unwrap();
            }
            let summary = super::super::run(&fixture.project, &run, Default::default()).unwrap();
            assert_eq!(summary.error.unwrap().code, "COMPILE_RECEIPT");
            assert_eq!(
                (
                    summary.attempts,
                    summary.units_failed,
                    summary.units_confirmed
                ),
                (2, 0, 0)
            );
            assert_eq!(store.attempts_needing_recovery(&run).unwrap().len(), 2);
            assert_eq!(encoded(&budget.status().unwrap()).unwrap(), paid);
        }
    }
}

#[test]
fn r01_corpus_status_conflict_blocks_fixed_page_and_reservation() {
    let fixture = Fixture::new(&[("Already prepared.", "text_ready")]);
    let (store, run) = fixture.run();
    fixture.prepare_all(&store, &run);
    let mut budget = fixture.authority();
    let before = budget.status().unwrap();
    let project = &fixture.project;
    let source = &fixture.scope.source_id;
    let corpus = Connection::open(project.join(".noetome-corpus/corpus.sqlite")).unwrap();
    corpus.execute("INSERT INTO page_revisions SELECT source_id,page_number,page_sha256,page_json FROM pages", []).unwrap();
    for wrong in ["unknown", "blank", "ocr_ready", "pending"] {
        corpus
            .execute("UPDATE pages SET status=?1", [wrong])
            .unwrap();
        assert!(corpus::list(project).is_err());
        assert!(corpus::pages(project, source, 0, 1).is_err());
        assert!(corpus::page_snapshot(project, source, 1).is_err());
        assert!(corpus::page_revision(project, source, 1, &fixture.pages[0].2).is_err());
        let result = super::super::execute(
            project,
            &run,
            &store,
            &fixture.config,
            "invalid\nheader",
            &mut budget,
            &Default::default(),
        );
        assert_eq!(result.unwrap_err().code(), "CORPUS_PAGE_CHANGED");
        assert!(store.attempts(&run).unwrap().is_empty());
        assert_eq!(budget.status().unwrap(), before);
    }
}

#[test]
fn r01_review_sql_page_state_conflicts_fail_before_reservation() {
    let fixture = Fixture::new(&[
        ("Authored nonblank.", "text_ready"),
        ("", "blank"),
        ("", "needs_ocr"),
    ]);
    let (store, run) = fixture.run();
    let mut budget = fixture.authority();
    let before = encoded(&budget.status().unwrap()).unwrap();
    fixture.prepare_all(&store, &run);
    for (page, wrong) in [
        (1u32, "blank"),
        (1, "invalid"),
        (1, "ocr_ready"),
        (2, "needs_ocr"),
        (3, "blank"),
    ] {
        store
            .connection
            .execute(
                "UPDATE pages SET status=?1 WHERE page_number=?2",
                params![wrong, page],
            )
            .unwrap();
        assert!(store.summary(&run).is_err());
        for kind in ["pages", "units"] {
            assert!(
                store.query(&run, kind, 0, 1, "").is_err(),
                "{page} {wrong} {kind}"
            );
        }
        if page == 1 {
            assert!(store.next_unit(&run).is_err());
        }
        assert!(
            super::super::execute(
                &fixture.project,
                &run,
                &store,
                &fixture.config,
                "",
                &mut budget,
                &Default::default()
            )
            .is_err()
        );
        assert!(store.attempts(&run).unwrap().is_empty());
        assert_eq!(encoded(&budget.status().unwrap()).unwrap(), before);
        store
            .connection
            .execute(
                "UPDATE pages SET status=?1 WHERE page_number=?2",
                params![fixture.pages[page as usize - 1].1, page],
            )
            .unwrap();
    }
    assert_eq!(store.summary(&run).unwrap().blank_pages, 1);
    assert_eq!(
        store.query(&run, "pages", 1, 1, "").unwrap()["items"][0]["status"],
        "blank"
    );
    assert_eq!(store.query(&run, "units", 0, 1, "").unwrap()["total"], 1);
}

#[test]
fn r01_review_legacy_ipc_captures_revision_before_queueing() {
    let (fixture, run, _) = saved_recovery_fixture_with_transport(&["success"], "local_openai");
    let store = Store::open(&fixture.project).unwrap().unwrap();
    let mut budget = BudgetAuthority::open(&fixture.config.usage_ledger).unwrap();
    let remaining = budget.status().unwrap().remaining_tokens;
    budget
        .reserve(&BudgetRequest {
            key: crate::production_budget::BudgetAttemptKey {
                run_id: Uuid::new_v4().to_string(),
                unit_id: Uuid::new_v4().to_string(),
                attempt_no: 1,
                request_id: Uuid::new_v4().to_string(),
            },
            request_sha256: sha256(b"unrelated reservation"),
            reserved_tokens: remaining,
        })
        .unwrap();
    let capture =
        |revision| super::super::launch_pause_revision(&fixture.project, &run, revision).unwrap();
    let launch = |revision| {
        super::super::run_at_pause_revision(
            &fixture.project,
            &run,
            Default::default(),
            Some(revision),
        )
        .unwrap()
    };
    assert_eq!(capture(None), 0);
    store.pause(&run).unwrap();
    let queued = capture(None);
    assert_eq!(queued, 1);
    store.pause(&run).unwrap();
    assert_eq!(capture(Some(0)), 0);
    let stale = launch(queued);
    assert_eq!(stale.status, "paused");
    assert_eq!(stale.budget.unwrap()["remaining_tokens"], 0);
    assert!(stale.has_recoverable_attempt);
    assert_eq!(launch(capture(Some(1))).units_confirmed, 0);
    let resumed = launch(capture(None));
    assert_eq!(
        (
            resumed.pause_revision,
            resumed.units_confirmed,
            resumed.attempts
        ),
        (2, 1, 1)
    );
    let paid = budget.status().unwrap();
    assert_eq!(
        (
            paid.accounted_tokens,
            paid.pending_reserved_tokens,
            paid.model_attempts
        ),
        (250, remaining, 2)
    );
}

#[test]
fn r01_zero_balance_recovers_only_this_runs_saved_receipt() {
    let (fixture, run, attempts) =
        saved_recovery_fixture_with_transport(&["success"], "local_openai");
    let store = Store::open(&fixture.project).unwrap().unwrap();
    let other = store
        .create_run(&fixture.config, std::slice::from_ref(&fixture.scope))
        .unwrap();
    let mut budget = BudgetAuthority::open(&fixture.config.usage_ledger).unwrap();
    let other_hold = budget.status().unwrap().remaining_tokens;
    budget
        .reserve(&BudgetRequest {
            key: crate::production_budget::BudgetAttemptKey {
                run_id: other.clone(),
                unit_id: Uuid::new_v4().to_string(),
                attempt_no: 1,
                request_id: Uuid::new_v4().to_string(),
            },
            request_sha256: sha256(b"another pending reservation"),
            reserved_tokens: other_hold,
        })
        .unwrap();
    let before = super::super::status(&fixture.project, &run).unwrap();
    assert!(before.has_recoverable_attempt);
    assert!(budget.status().unwrap().stopped);
    assert_eq!(before.budget.unwrap()["remaining_tokens"], 0);
    assert!(
        !super::super::status(&fixture.project, &other)
            .unwrap()
            .has_recoverable_attempt
    );
    super::super::preflight_run_launch(&fixture.project, &run, |_| Ok(())).unwrap();
    let denied = super::super::run(&fixture.project, &other, Default::default()).unwrap();
    assert_eq!(denied.error.unwrap().code, "PRODUCTION_BUDGET_STOP");
    assert!(!denied.has_recoverable_attempt);
    let recovered = super::super::run(&fixture.project, &run, Default::default()).unwrap();
    assert!(!recovered.has_recoverable_attempt);
    assert_eq!((recovered.attempts, recovered.units_confirmed), (1, 1));
    let paid = budget.status().unwrap();
    assert_eq!(
        (
            paid.model_attempts,
            paid.accounted_tokens,
            paid.pending_reserved_tokens
        ),
        (2, 250, other_hold)
    );
    assert_eq!(
        budget
            .attempt(&super::super::key(&run, &attempts[0]))
            .unwrap()
            .unwrap()
            .state,
        BudgetAttemptState::Known
    );
}

#[test]
fn r01_queued_desktop_worker_never_clears_a_later_pause() {
    let (fixture, run, _) = saved_recovery_fixture_with_transport(&["success"], "local_openai");
    let store = Store::open(&fixture.project).unwrap().unwrap();
    let launch = |revision| {
        super::super::run_at_pause_revision(
            &fixture.project,
            &run,
            Default::default(),
            Some(revision),
        )
        .unwrap()
    };
    for revision in 0..2 {
        assert_eq!(store.summary(&run).unwrap().pause_revision, revision);
        let paused = super::super::control(&fixture.project, &run, "pause").unwrap();
        assert_eq!(paused.pause_revision, revision + 1);
        assert!(!store.resume_at(&run, revision).unwrap());
        let late = launch(revision);
        assert_eq!(late.status, "paused");
        assert_eq!(late.units_confirmed, 0);
        assert_eq!(late.budget, paused.budget);
        assert!(store.should_stop(&run).unwrap());
    }
    assert_eq!(launch(2).units_confirmed, 1);
    assert_eq!(launch(2).attempts, 1);
    store.pause(&run).unwrap();
    assert_eq!(launch(2).status, "paused");
    let resumed = super::super::run(&fixture.project, &run, Default::default()).unwrap();
    assert_eq!(resumed.status, "completed");
    assert_eq!(resumed.attempts, 1);
}

#[test]
fn r01_export_tracks_settlement_before_ir_and_failed_retries() {
    let fixture = Fixture::new(&[("Authored retry.", "text_ready")]);
    let mut budget = fixture.authority();
    let (store, run) = fixture.run();
    let unit = fixture.prepare_all(&store, &run).remove(0);
    let legacy = encoded(
        &json!({"schema_version":1,"run_id":run,"ir_revision":0,"budget":budget.status().unwrap()}),
    )
    .unwrap();
    store.connection.execute_batch("CREATE TABLE export_budgets(run_id TEXT,ir_revision INTEGER,json TEXT,sha256 TEXT,PRIMARY KEY(run_id,ir_revision))").unwrap();
    store
        .connection
        .execute(
            "INSERT INTO export_budgets VALUES(?1,0,?2,?3)",
            params![run, legacy, sha256(legacy.as_bytes())],
        )
        .unwrap();
    let export_to = |name: &str| {
        super::super::export(&fixture.project, &run, &fixture._temp.path().join(name)).unwrap()
    };
    let original = export_to("no-attempt");
    assert_eq!(original["summary"]["budget"]["accounted_tokens"], 100);
    for number in 1..=2 {
        if number == 2 {
            store.retry_failed(&run).unwrap();
        }
        let (attempt, _) = fixture.sealed(&store, &run, &unit, &[], |candidate| {
            candidate.atoms[0].atom.required = true;
        });
        fixture.reserve_sent(&mut budget, &run, &attempt);
        let held = export_to(&format!("held-{number}"));
        assert_eq!(held["summary"]["budget"]["pending_reserved_tokens"], 2000);
        let live = super::super::status(&fixture.project, &run).unwrap();
        assert!(live.has_recoverable_attempt);
        assert_eq!(
            held["summary"]["has_recoverable_attempt"],
            live.has_recoverable_attempt
        );
        if number == 1 {
            let other = crate::production_budget::BudgetAttemptKey {
                run_id: Uuid::new_v4().to_string(),
                unit_id: Uuid::new_v4().to_string(),
                attempt_no: 1,
                request_id: Uuid::new_v4().to_string(),
            };
            budget
                .reserve(&BudgetRequest {
                    key: other.clone(),
                    request_sha256: sha256(b"other request"),
                    reserved_tokens: 3000,
                })
                .unwrap();
            assert_eq!(budget.status().unwrap().pending_reserved_tokens, 5000);
            assert_eq!(held, export_to("still-held"));
            budget
                .settle(
                    &other,
                    &BudgetSettlement {
                        network_attempts: 0,
                        usage: None,
                        receipt_sha256: sha256(b"not sent"),
                    },
                )
                .unwrap();
        }
        let response = fs::read(store.root.join(&attempt.directory).join("response.bin")).unwrap();
        budget
            .settle(
                &super::super::key(&run, &attempt),
                &BudgetSettlement {
                    network_attempts: 1,
                    usage: provider::usage(&response),
                    receipt_sha256: attempt.receipt_sha256.clone().unwrap(),
                },
            )
            .unwrap();
        let paid = export_to(&format!("settled-{number}"));
        assert_eq!(paid["summary"]["has_recoverable_attempt"], true);
        assert_eq!(paid["summary"]["budget"]["pending_reserved_tokens"], 0);
        assert_eq!(
            paid["summary"]["budget"]["accounted_tokens"],
            100 + 150 * number
        );
        let failure = super::super::finish(
            &fixture.project,
            &run,
            &store,
            &fixture.config,
            &mut budget,
            &unit,
            &attempt,
            "",
        )
        .unwrap_err();
        assert_eq!(failure.code(), "COMPILE_CANDIDATE_FAILED");
        super::super::finish_run(&store, &run).unwrap();
        let failed = export_to(&format!("failed-{number}"));
        assert_eq!(failed["summary"]["has_recoverable_attempt"], false);
        assert_eq!(failed["summary"]["ir_revision"], 0);
        assert_eq!(failed["summary"]["attempts"], number);
        assert_eq!(failed["summary"]["units_failed"], 1);
        assert_eq!(failed["summary"]["budget"], json!(budget.status().unwrap()));
        assert_ne!(
            held["summary"]["budget_version"],
            paid["summary"]["budget_version"]
        );
        assert_ne!(
            paid["summary"]["budget_version"],
            failed["summary"]["budget_version"]
        );
        assert_eq!(failed, export_to(&format!("repeat-{number}")));
    }
    let preserved: String = store
        .connection
        .query_row(
            "SELECT json FROM export_budgets WHERE run_id=?1",
            [&run],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(preserved, legacy);
    let earlier = fixture._temp.path().join("failed-1");
    let report: Value =
        serde_json::from_slice(&fs::read(earlier.join("处理范围.json")).unwrap()).unwrap();
    let summary: RunSummary = serde_json::from_value(report["summary"].clone()).unwrap();
    let files = manifest_files(&earlier);
    super::super::export::validate_export_bundle(&earlier, &run, &summary, &files).unwrap();
    assert!(
        super::super::export::validate_export_bundle_with_project(
            Some(&fixture.project),
            &earlier,
            &run,
            &summary,
            &files
        )
        .is_err()
    );
    store
        .connection
        .execute(
            "UPDATE export_budget_versions SET sha256='invalid' WHERE run_id=?1",
            [&run],
        )
        .unwrap();
    assert!(
        super::super::export(
            &fixture.project,
            &run,
            &fixture._temp.path().join("tampered-budget")
        )
        .is_err()
    );
}

fn finish_indexed_rejections(
    fixture: &Fixture,
    store: &Store,
    run: &str,
    budget: &mut BudgetAuthority,
    unit: &Unit,
    rejected: u32,
) -> String {
    let atom = |last| json!({"concept":"First","kind":"statement","content":"First sentence.","qualifiers":[],"evidence":[{"relation":"supports","first":1,"last":last}]});
    let atoms = if rejected == 0 {
        vec![atom(1)]
    } else {
        vec![atom(2), atom(if rejected == 1 { 1 } else { 3 })]
    };
    finish_indexed_atoms(fixture, store, run, budget, unit, atoms, rejected < 2)
}

fn finish_indexed_atoms(
    fixture: &Fixture,
    store: &Store,
    run: &str,
    budget: &mut BudgetAuthority,
    unit: &Unit,
    atoms: Vec<Value>,
    expect_ok: bool,
) -> String {
    let page = corpus::page_revision(
        &fixture.project,
        &unit.source_id,
        unit.page_number,
        &unit.page_sha256,
    )
    .unwrap();
    let request = Uuid::new_v4().to_string();
    let prepared = provider::prepare_with_source_page(
        store.project_id(),
        run,
        &request,
        unit,
        &fixture.config,
        &[],
        &page,
    )
    .unwrap();
    let attempt = store
        .begin_attempt(run, unit, &request, &sha256(&prepared.body))
        .unwrap();
    let content = encoded(&json!({"request_id":request,"atoms":atoms})).unwrap();
    let response = encoded(&json!({"id":"authored","object":"chat.completion","model":fixture.config.model,
            "choices":[{"index":0,"finish_reason":"stop","message":{"role":"assistant","content":content}}],
            "usage":{"prompt_tokens":100,"completion_tokens":50,"total_tokens":150}})).unwrap();
    let directory = store.root.join(&attempt.directory);
    fs::write(directory.join("request-body.json"), prepared.body).unwrap();
    fs::write(directory.join("response.bin"), &response).unwrap();
    let receipt = provider::Receipt {
        schema_version: 1,
        request_id: request.clone(),
        request_sha256: attempt.request_sha256.clone(),
        status: Some(200),
        network_attempts: 1,
        complete: true,
        response_sha256: sha256(response.as_bytes()),
        response_bytes: response.len() as u64,
        failure_code: None,
    };
    fs::write(directory.join("receipt.json"), encoded(&receipt).unwrap()).unwrap();
    fixture.reserve_sent(budget, run, &attempt);
    let outcome = super::super::finish(
        &fixture.project,
        run,
        store,
        &fixture.config,
        budget,
        unit,
        &attempt,
        "",
    );
    if expect_ok {
        outcome.unwrap();
    } else {
        assert_eq!(outcome.unwrap_err().code(), "COMPILE_CANDIDATE_FAILED");
    }
    request
}

#[test]
fn r01_sealed_dispositions_recheck_originals_once_per_snapshot_and_before_resume() {
    for file in ["request-body.json", "response.bin", "receipt.json"] {
        let mut fixture = Fixture::new(&[("First sentence.\nSecond sentence.\n", "text_ready"); 2]);
        fixture.use_local_openai();
        fixture.config.request_strategy_version = Some(INDEXED_REQUEST_STRATEGY);
        let mut budget = fixture.authority();
        let (store, run) = fixture.run();
        let units = fixture.prepare_all(&store, &run);
        let request = finish_indexed_rejections(&fixture, &store, &run, &mut budget, &units[0], 1);
        store.pause(&run).unwrap();
        let paid = budget.status().unwrap();
        let directory = store
            .run_directory(&run)
            .unwrap()
            .join("attempts")
            .join(request);
        let snapshot = store.read_snapshot().unwrap();
        snapshot.query(&run, "dispositions", 0, 1, "").unwrap();
        if file == "receipt.json" {
            fs::remove_file(directory.join(file)).unwrap();
        } else {
            fs::write(directory.join(file), b"changed").unwrap();
        }
        snapshot.query(&run, "dispositions", 1, 1, "").unwrap();
        drop(snapshot);
        assert_eq!(store.summary(&run).unwrap().rejected_candidates, 1);
        assert!(store.query(&run, "dispositions", 1, 1, "no match").is_err());
        let output = fixture._temp.path().join("changed-original");
        assert!(super::super::export(&fixture.project, &run, &output).is_err());
        assert!(!output.exists());
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        assert!(super::super::run(&fixture.project, &run, cancel).is_err());
        assert_eq!(store.attempts(&run).unwrap().len(), 1);
        assert_eq!(budget.status().unwrap(), paid);
    }
}

#[test]
fn r01_accepted_dispositions_require_the_stored_atom_and_batch_binding() {
    for damage in ["local_id", "request", "unit", "json", "sha256"] {
        let mut fixture = Fixture::new(&[("First sentence.\nSecond sentence.\n", "text_ready"); 2]);
        fixture.use_local_openai();
        fixture.config.request_strategy_version = Some(INDEXED_REQUEST_STRATEGY);
        let mut budget = fixture.authority();
        let (store, run) = fixture.run();
        let units = fixture.prepare_all(&store, &run);
        let first = finish_indexed_rejections(&fixture, &store, &run, &mut budget, &units[0], 0);
        let second = finish_indexed_rejections(&fixture, &store, &run, &mut budget, &units[1], 0);
        super::super::finish_run(&store, &run).unwrap();
        let paid = budget.status().unwrap();
        let output = fixture._temp.path().join("before");
        let exported = super::super::export(&fixture.project, &run, &output).unwrap();
        let summary: RunSummary = serde_json::from_value(exported["summary"].clone()).unwrap();
        assert_eq!((summary.dispositions, summary.atoms), (2, 2));
        let db = &store.connection;
        match damage {
            "local_id" => {
                db.execute(
                    "UPDATE atoms SET local_id='compact-atom-2' WHERE request_id=?1",
                    [&first],
                )
                .unwrap();
            }
            "request" => {
                db.execute(
                    "UPDATE atoms SET local_id='swap' WHERE request_id=?1",
                    [&first],
                )
                .unwrap();
                db.execute(
                    "UPDATE atoms SET request_id=CASE request_id WHEN ?1 THEN ?2 ELSE ?1 END",
                    params![first, second],
                )
                .unwrap();
                db.execute(
                    "UPDATE atoms SET local_id='compact-atom-1' WHERE local_id='swap'",
                    [],
                )
                .unwrap();
            }
            "unit" => {
                db.execute(
                    "UPDATE batches SET unit_id=CASE unit_id WHEN ?1 THEN ?2 ELSE ?1 END",
                    params![units[0].unit_id, units[1].unit_id],
                )
                .unwrap();
            }
            "json" => {
                db.execute("WITH saved AS MATERIALIZED (SELECT request_id,json,sha256 FROM atoms)
                    UPDATE atoms SET (json,sha256)=(SELECT json,sha256 FROM saved WHERE request_id!=atoms.request_id)", []).unwrap();
            }
            "sha256" => {
                db.execute(
                    "UPDATE atoms SET sha256=?1 WHERE request_id=?2",
                    params![sha256(b"changed"), first],
                )
                .unwrap();
            }
            _ => unreachable!(),
        }
        for kind in ["dispositions", "atoms", "pages", "units"] {
            let result = store.query(&run, kind, 1, 1, "");
            assert_eq!(
                result.unwrap_err().code(),
                "COMPILE_INTEGRITY",
                "{damage} {kind}"
            );
        }
        assert!(store.query(&run, "dispositions", 0, 1, "no match").is_err());
        let result = super::super::run(&fixture.project, &run, Default::default());
        assert_eq!(result.unwrap_err().code(), "COMPILE_INTEGRITY", "{damage}");
        let destination = fixture._temp.path().join("after");
        assert!(super::super::export(&fixture.project, &run, &destination).is_err());
        assert!(!destination.exists());
        assert!(
            super::super::export::validate_export_bundle_with_project(
                Some(&fixture.project),
                &output,
                &run,
                &summary,
                &manifest_files(&output),
            )
            .is_err()
        );
        assert_eq!(budget.status().unwrap(), paid);
        if damage == "request" {
            let mut decisions = index_lines(&output, "dispositions");
            let (left, right) = decisions.split_at_mut(1);
            std::mem::swap(&mut left[0]["atom_id"], &mut right[0]["atom_id"]);
            assert_integrity_failure(
                &output,
                &summary,
                ".noetome-index/dispositions.ndjson",
                &decisions,
                "接受处置与原子顺序、请求或单元不一致",
            );
        }
    }
}

#[test]
fn r01_legacy_atoms_without_disposition_table_remain_readable() {
    let (fixture, run, _) = saved_recovery_fixture_with_transport(&["success"], "local_openai");
    let summary = super::super::run(&fixture.project, &run, Default::default()).unwrap();
    assert_eq!((summary.atoms, summary.dispositions), (1, 0));
    let store = Store::open(&fixture.project).unwrap().unwrap();
    assert_eq!(store.query(&run, "atoms", 0, 1, "").unwrap()["total"], 1);
    assert_eq!(
        store.query(&run, "dispositions", 0, 1, "").unwrap()["total"],
        0
    );
    let output = fixture._temp.path().join("legacy");
    super::super::export(&fixture.project, &run, &output).unwrap();
    assert!(!output.join(".noetome-index/dispositions.ndjson").exists());
    assert!(!table_exists(&store.connection, "dispositions").unwrap());
    assert!(!has_disposition_pins(&store.connection).unwrap());
}

#[test]
fn r01_page_window_keeps_each_partial_request_and_counts_the_page_once() {
    let text = "First sentence.\n";
    let mut fixture = Fixture::new(&[("", "blank"), (&text.repeat(2), "text_ready")]);
    fixture.config.request_strategy_version = Some(INDEXED_REQUEST_STRATEGY);
    let mut budget = fixture.authority();
    let (store, run) = fixture.run();
    store
        .save_page(
            &run,
            &fixture.scope,
            1,
            &fixture.pages[0].2,
            "blank",
            vec![],
            vec![],
        )
        .unwrap();
    let units = [0, text.len()].map(|start| Unit {
        start_byte: start,
        end_byte: start + text.len(),
        text: text.into(),
        ..fixture.unit(2)
    });
    store
        .save_page(
            &run,
            &fixture.scope,
            2,
            &fixture.pages[1].2,
            "text_ready",
            units.to_vec(),
            vec![],
        )
        .unwrap();
    for unit in &units {
        finish_indexed_rejections(&fixture, &store, &run, &mut budget, unit, 1);
    }
    super::super::finish_run(&store, &run).unwrap();
    let page = &store.query(&run, "pages", 1, 1, "").unwrap()["items"][0];
    assert_eq!(page["page_number"], 2);
    assert_eq!(page["units_confirmed"], 2);
    assert_eq!(page["partial_rejections"].as_array().unwrap().len(), 2);
    let output = fixture._temp.path().join("two-on-one");
    let exported = super::super::export(&fixture.project, &run, &output).unwrap();
    let summary: RunSummary = serde_json::from_value(exported["summary"].clone()).unwrap();
    assert_eq!(
        (
            summary.unresolved_pages,
            summary.rejected_candidates,
            summary.dispositions
        ),
        (1, 2, 4)
    );
    let mut locations = index_lines(&output, "source-locations");
    assert_eq!(locations.len(), 1);
    assert_eq!(
        locations[0]["partial_rejections"],
        page["partial_rejections"]
    );
    locations[0]["partial_rejections"]
        .as_array_mut()
        .unwrap()
        .pop();
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/source-locations.ndjson",
        &locations,
        "部分拒绝",
    );
}

#[test]
fn r01_indexed_partial_or_total_rejection_is_durable_on_an_otherwise_clean_page() {
    for rejected in [1, 2, 0] {
        let partial = rejected == 1;
        let mut fixture = Fixture::new(&[("First sentence.\nSecond sentence.\n", "text_ready")]);
        fixture.config.request_strategy_version = Some(INDEXED_REQUEST_STRATEGY);
        let mut budget = fixture.authority();
        let (store, run) = fixture.run();
        let unit = fixture.prepare_all(&store, &run).remove(0);
        let request =
            finish_indexed_rejections(&fixture, &store, &run, &mut budget, &unit, rejected);
        super::super::finish_run(&store, &run).unwrap();
        drop(store);
        let store = Store::open(&fixture.project).unwrap().unwrap();
        let summary = store.summary(&run).unwrap();
        if rejected == 0 {
            assert_eq!(summary.status, "completed");
            assert_eq!(
                (
                    summary.dispositions,
                    summary.rejected_candidates,
                    summary.atoms
                ),
                (1, 0, 1)
            );
            super::super::export(
                &fixture.project,
                &run,
                &fixture._temp.path().join("accepted"),
            )
            .unwrap();
            store
                .connection
                .execute("DELETE FROM dispositions", [])
                .unwrap();
            assert!(
                super::super::export(
                    &fixture.project,
                    &run,
                    &fixture._temp.path().join("accepted-missing")
                )
                .is_err()
            );
            continue;
        }
        assert_eq!(summary.status, "needs_review");
        assert_eq!((summary.dispositions, summary.unresolved_pages), (2, 1));
        assert_eq!(
            (
                summary.ir_revision,
                summary.atoms,
                summary.units_failed,
                summary.rejected_candidates
            ),
            if partial { (1, 1, 0, 1) } else { (0, 0, 1, 2) }
        );
        let first = store.query(&run, "dispositions", 0, 1, &request).unwrap()["items"][0].clone();
        assert_eq!(first["original_ordinal"], 1);
        assert_eq!(first["rejection"]["code"], "COMPILE_EVIDENCE");
        assert_eq!(first["page_sha256"], unit.page_sha256);
        assert!(first["atom_id"].is_null());
        let second = store.query(&run, "dispositions", 1, 1, &request).unwrap()["items"][0].clone();
        assert_eq!(second["original_ordinal"], 2);
        assert_eq!(second["semantic_status"], "unverified");
        if partial {
            assert_eq!(second["local_id"], "compact-atom-1");
            assert_eq!(
                second["atom_id"],
                store.query(&run, "atoms", 0, 1, "").unwrap()["items"][0]["atom_id"]
            );
        } else {
            assert!(second["atom_id"].is_null());
        }
        let output = fixture._temp.path().join("vault");
        let exported = super::super::export(&fixture.project, &run, &output).unwrap();
        let scope = fs::read_to_string(output.join("处理范围.md")).unwrap();
        let issue = if partial {
            let summary: RunSummary = serde_json::from_value(exported["summary"].clone()).unwrap();
            let page = &store.query(&run, "pages", 0, 1, "").unwrap()["items"][0];
            assert_eq!(page["source_issues"], json!([]));
            assert_eq!(page["compile_issues"], json!([]));
            let issues = store
                .query(&run, "issues", 0, 1, PARTIAL_REJECTION)
                .unwrap();
            assert_eq!(page["partial_rejections"], issues["items"]);
            assert_eq!(
                page["partial_rejections"][0]["detail"]["rejected_ordinals"],
                json!([1])
            );
            assert_eq!(
                page["partial_rejections"][0]["detail"]["request_id"],
                request
            );
            assert_eq!(index_lines(&output, "pages")[0], *page);
            let mut locations = index_lines(&output, "source-locations");
            assert_eq!(locations.len(), 1);
            assert_eq!(locations[0]["page_sha256"], unit.page_sha256);
            assert_eq!(locations[0]["partial_rejections"], issues["items"]);
            assert!(scope.contains("### 物理页 1") && scope.contains(&request));
            let relative = ".noetome-index/source-locations.ndjson";
            assert_integrity_failure(&output, &summary, relative, &[], "来源定位索引覆盖不完整");
            locations[0]["partial_rejections"][0]["detail"]["rejected_ordinals"] = json!([2]);
            assert_integrity_failure(&output, &summary, relative, &locations, "部分拒绝");
            let tx = store.connection.unchecked_transaction().unwrap();
            tx.execute("DELETE FROM issues WHERE code=?1", [PARTIAL_REJECTION])
                .unwrap();
            tx.commit().unwrap();
            assert!(store.query(&run, "pages", 0, 1, "").is_err());
            assert!(store.summary(&run).is_err());
            let original = &issues["items"][0];
            let raw = encoded(original).unwrap();
            store
                .connection
                .execute(
                    "INSERT INTO issues VALUES(?1,?2,?3,?4,?5,?6)",
                    params![
                        original["issue_id"].as_str().unwrap(),
                        run,
                        original["scope"].as_str().unwrap(),
                        PARTIAL_REJECTION,
                        raw,
                        sha256(raw.as_bytes())
                    ],
                )
                .unwrap();
            PARTIAL_REJECTION
        } else {
            "COMPILE_EVIDENCE"
        };
        assert!(scope.contains(&issue.replace('_', "\\_")));
        assert_eq!(
            store.query(&run, "issues", 0, 2, issue).unwrap()["items"][0]["code"],
            issue
        );
        assert_eq!(budget.status().unwrap().accounted_tokens, 250);
        let mut changed = first.clone();
        changed["rejection"]["reason"] = json!("altered but locally rehashed");
        let raw = encoded(&changed).unwrap();
        store
            .connection
            .execute(
                "UPDATE dispositions SET json=?1,sha256=?2 WHERE ordinal=1",
                params![raw, sha256(raw.as_bytes())],
            )
            .unwrap();
        assert!(store.query(&run, "dispositions", 0, 1, "altered").is_err());
        assert!(store.query(&run, "dispositions", 1, 1, &request).is_err());
        assert!(store.query(&run, "dispositions", 0, 1, "no match").is_err());
        assert!(
            super::super::export(
                &fixture.project,
                &run,
                &fixture._temp.path().join("tampered-group")
            )
            .is_err()
        );
        assert!(
            store
                .read_snapshot()
                .unwrap()
                .verify_dispositions(&run)
                .is_err()
        );
        store
            .connection
            .execute("DELETE FROM dispositions WHERE ordinal=1", [])
            .unwrap();
        assert!(store.query(&run, "dispositions", 0, 1, "").is_err());
        assert!(
            super::super::export(
                &fixture.project,
                &run,
                &fixture._temp.path().join("missing")
            )
            .is_err()
        );
        store
            .connection
            .execute("DELETE FROM dispositions", [])
            .unwrap();
        let destination = fixture._temp.path().join("missing-group");
        assert!(store.query(&run, "dispositions", 0, 1, "").is_err());
        assert!(super::super::export(&fixture.project, &run, &destination).is_err());
        assert!(!destination.exists());
    }
}

#[test]
fn r01_legacy_four_failures_stop_on_recovered_fifth_before_sixth_request() {
    let (fixture, run, _) = saved_recovery_fixture_with_transport(
        &[
            "timeout", "timeout", "timeout", "paused", "timeout", "pending",
        ],
        "local_openai",
    );
    let store = Store::open(&fixture.project).unwrap().unwrap();
    store.connection.execute_batch(
        "CREATE TRIGGER forbid_sixth BEFORE INSERT ON attempts BEGIN SELECT RAISE(ABORT,'sixth request'); END;",
    ).unwrap();
    let before = super::super::run(&fixture.project, &run, Default::default()).unwrap();
    assert_eq!((before.units_failed, before.attempts), (4, 5));
    store.pause(&run).unwrap();
    store
        .connection
        .execute_batch("DROP TABLE unit_failures; DROP TABLE unit_failure_runs;")
        .unwrap();
    drop(store);
    for _ in 0..2 {
        let stopped = super::super::run(&fixture.project, &run, Default::default()).unwrap();
        assert_eq!(stopped.error.unwrap().code, "COMPILE_UNIT_FAILURES");
        assert_eq!((stopped.units_failed, stopped.attempts), (5, 5));
        assert_eq!(stopped.budget, before.budget);
        let store = Store::open(&fixture.project).unwrap().unwrap();
        assert_eq!(store.consecutive_failures(&run).unwrap(), 5);
        assert_eq!(store.next_unit(&run).unwrap().unwrap().page_number, 6);
    }
}

#[test]
fn r01_legacy_streaks_merge_once_per_run_and_stop_at_confirmed_output() {
    let (fixture, first, _) = saved_recovery_fixture_with_transport(
        &[
            "timeout", "timeout", "timeout", "timeout", "success", "timeout", "paused",
        ],
        "local_openai",
    );
    let before = super::super::run(&fixture.project, &first, Default::default()).unwrap();
    assert_eq!((before.units_confirmed, before.units_failed), (1, 6));
    let store = Store::open(&fixture.project).unwrap().unwrap();
    let second = store
        .create_run(&fixture.config, std::slice::from_ref(&fixture.scope))
        .unwrap();
    let units = fixture.prepare_all(&store, &second);
    let mut budget = BudgetAuthority::open(&fixture.config.usage_ledger).unwrap();
    for unit in &units[..5] {
        let attempt = store
            .begin_attempt(&second, unit, &Uuid::new_v4().to_string(), &sha256(b"body"))
            .unwrap();
        fs::write(
            store
                .root
                .join(&attempt.directory)
                .join("request-body.json"),
            b"body",
        )
        .unwrap();
        fixture.reserve_sent(&mut budget, &second, &attempt);
        store
            .mark_unit_failed(&second, &unit.unit_id, "COMPILE_USAGE_UNKNOWN", "sent")
            .unwrap();
    }
    store.connection.execute_batch("DROP TABLE unit_failure_runs;
        CREATE TRIGGER forbid_new BEFORE INSERT ON attempts BEGIN SELECT RAISE(ABORT,'new request'); END;").unwrap();
    store
        .connection
        .execute(
            "DELETE FROM unit_failures WHERE run_id=?1 OR unit_id<>?2",
            params![first, units[4].unit_id],
        )
        .unwrap();
    let held = budget.status().unwrap();
    for _ in 0..2 {
        store.restore_failure_history(&first, &mut budget).unwrap();
        assert_eq!(store.consecutive_failures(&first).unwrap(), 2);
        assert_eq!(store.consecutive_failures(&second).unwrap(), 1);
    }
    let stopped = super::super::run(&fixture.project, &second, Default::default()).unwrap();
    assert_eq!(stopped.error.unwrap().code, "COMPILE_UNIT_FAILURES");
    assert_eq!(store.consecutive_failures(&second).unwrap(), 5);
    assert_eq!(budget.status().unwrap(), held);
    assert_eq!(
        store.summary(&first).unwrap().ir_revision,
        before.ir_revision
    );
    assert_eq!(store.summary(&first).unwrap().atoms, before.atoms);
}

#[test]
fn r01_legacy_zero_sends_do_not_count_or_reset_and_retry_stays_reset() {
    let mut fixture = Fixture::new(&[("Authored legacy unit.", "text_ready"); 3]);
    fixture.use_local_openai();
    let mut budget = fixture.authority();
    let (store, run) = fixture.run();
    let units = fixture.prepare_all(&store, &run);
    for unit in &units {
        let attempt = store
            .begin_attempt(&run, unit, &Uuid::new_v4().to_string(), &sha256(b"body"))
            .unwrap();
        let directory = store.root.join(&attempt.directory);
        fs::write(directory.join("request-body.json"), b"body").unwrap();
        if unit.page_number == 2 {
            budget
                .reserve(&BudgetRequest {
                    key: super::super::key(&run, &attempt),
                    request_sha256: attempt.request_sha256.clone(),
                    reserved_tokens: 2000,
                })
                .unwrap();
        } else {
            fixture.reserve_sent(&mut budget, &run, &attempt);
        }
        super::super::recover_without_receipt(&store, &run, &mut budget, &attempt, &directory)
            .unwrap();
    }
    store
        .connection
        .execute_batch(
            "UPDATE attempts SET state='failed' WHERE state='no_request';
        DROP TABLE unit_failure_runs; DROP TABLE unit_failures;",
        )
        .unwrap();
    let held = budget.status().unwrap();
    store.restore_failure_history(&run, &mut budget).unwrap();
    assert_eq!(store.consecutive_failures(&run).unwrap(), 2);
    assert!(
        store
            .attempts(&run)
            .unwrap()
            .iter()
            .all(|attempt| attempt.state == "failed")
    );
    store.retry_failed(&run).unwrap();
    store
        .connection
        .execute_batch("DROP TABLE unit_failure_runs;")
        .unwrap();
    store.restore_failure_history(&run, &mut budget).unwrap();
    assert_eq!(store.consecutive_failures(&run).unwrap(), 0);
    let attempt = store
        .begin_attempt(
            &run,
            &units[0],
            &Uuid::new_v4().to_string(),
            &sha256(b"retry"),
        )
        .unwrap();
    assert_eq!(attempt.attempt_no, 2);
    fixture.reserve_sent(&mut budget, &run, &attempt);
    store
        .mark_unit_failed(&run, &units[0].unit_id, "COMPILE_USAGE_UNKNOWN", "retry")
        .unwrap();
    store
        .connection
        .execute_batch("DROP TABLE unit_failure_runs; DELETE FROM unit_failures;")
        .unwrap();
    store.restore_failure_history(&run, &mut budget).unwrap();
    assert_eq!(store.consecutive_failures(&run).unwrap(), 1);
    store
        .connection
        .execute_batch("DROP TABLE unit_failure_runs;")
        .unwrap();
    store.retry_failed(&run).unwrap();
    store.restore_failure_history(&run, &mut budget).unwrap();
    assert_eq!(store.summary(&run).unwrap().units_failed, 1);
    assert_eq!(store.consecutive_failures(&run).unwrap(), 0);
    assert_eq!(
        budget.status().unwrap().model_attempts,
        held.model_attempts + 1
    );
}

#[test]
fn r01_legacy_unverifiable_failure_rolls_back_before_next_request() {
    let (fixture, run, attempts) =
        saved_recovery_fixture_with_transport(&["timeout", "paused", "pending"], "local_openai");
    let before = super::super::run(&fixture.project, &run, Default::default()).unwrap();
    let store = Store::open(&fixture.project).unwrap().unwrap();
    store.connection.execute_batch("DROP TABLE unit_failure_runs; DROP TABLE unit_failures;
        CREATE TRIGGER forbid_new BEFORE INSERT ON attempts BEGIN SELECT RAISE(ABORT,'new request'); END;").unwrap();
    store
        .connection
        .execute(
            "UPDATE attempts SET request_sha256=?1 WHERE request_id=?2",
            params![sha256(b"wrong"), attempts[0].request_id],
        )
        .unwrap();
    let stopped = super::super::run(&fixture.project, &run, Default::default()).unwrap();
    assert_eq!(stopped.error.unwrap().code, "COMPILE_FAILURE_HISTORY");
    assert_eq!(stopped.budget, before.budget);
    assert!(!table_exists(&store.connection, "unit_failure_runs").unwrap());
    assert_eq!(store.consecutive_failures(&run).unwrap(), 0);
}

#[test]
fn r01_fifth_sent_failure_during_pause_blocks_the_sixth_on_resume() {
    let (fixture, run, attempts) = saved_recovery_fixture(&[
        "empty",
        "timeout",
        "candidate_failure",
        "empty",
        "paused",
        "success",
        "empty",
        "empty",
        "empty",
        "empty",
        "empty",
        "success",
    ]);
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    for error_code in [
        "COMPILE_PAUSED",
        "COMPILE_UNIT_FAILURES",
        "COMPILE_UNIT_FAILURES",
    ] {
        let store = Store::open(&fixture.project).unwrap().unwrap();
        let mut budget = BudgetAuthority::open(&fixture.config.usage_ledger).unwrap();
        store.resume(&run).unwrap();
        let error = super::super::execute(
            &fixture.project,
            &run,
            &store,
            &fixture.config,
            "",
            &mut budget,
            &cancel,
        )
        .unwrap_err();
        assert_eq!(error.code(), error_code);
        assert_eq!(store.consecutive_failures(&run).unwrap(), 5);
        let summary = store.summary(&run).unwrap();
        assert_eq!(
            (
                summary.units_failed,
                summary.units_confirmed,
                summary.ir_revision
            ),
            (5, 0, 0)
        );
        let paid = budget.status().unwrap();
        assert_eq!(paid.accounted_tokens, 550);
        assert_eq!(paid.pending_reserved_tokens, 18000);
        assert_eq!(
            store.attempts_needing_recovery(&run).unwrap()[0].request_id,
            attempts[5].request_id
        );
        assert_eq!(
            budget
                .attempt(&super::super::key(&run, &attempts[5]))
                .unwrap()
                .unwrap()
                .state,
            BudgetAttemptState::Sent
        );
    }
    let store = Store::open(&fixture.project).unwrap().unwrap();
    assert_eq!(
        store
            .query(&run, "issues", 0, 50, "COMPILE_NO_ATOMS")
            .unwrap()["total"],
        2
    );
    let retry = super::super::control(&fixture.project, &run, "retry").unwrap();
    assert_eq!(store.consecutive_failures(&run).unwrap(), 0);
    assert_eq!(
        (retry.units_failed, retry.units_confirmed, retry.attempts),
        (0, 0, 12)
    );
    assert_eq!(retry.budget.unwrap()["pending_reserved_tokens"], 18000);
}

#[test]
fn r01_success_after_four_sent_failures_resets_the_streak() {
    let (fixture, run, attempts) = saved_recovery_fixture_with_transport(
        &[
            "empty",
            "timeout",
            "candidate_failure",
            "paused",
            "success",
            "empty",
            "empty",
            "empty",
            "empty",
            "empty",
            "success",
        ],
        "local_openai",
    );
    let store = Store::open(&fixture.project).unwrap().unwrap();
    let paused = super::super::run(&fixture.project, &run, Default::default()).unwrap();
    assert_eq!(paused.units_failed, 4);
    assert_eq!(store.consecutive_failures(&run).unwrap(), 4);
    let stopped = super::super::run(&fixture.project, &run, Default::default()).unwrap();
    assert_eq!(stopped.error.unwrap().code, "COMPILE_UNIT_FAILURES");
    assert_eq!(
        (
            stopped.units_failed,
            stopped.units_confirmed,
            stopped.ir_revision
        ),
        (9, 1, 1)
    );
    assert_eq!(store.consecutive_failures(&run).unwrap(), 5);
    assert_eq!(
        store.attempts_needing_recovery(&run).unwrap()[0].request_id,
        attempts[10].request_id
    );
    assert_eq!(stopped.budget.unwrap()["pending_reserved_tokens"], 6000);
}

#[test]
fn r01_structured_service_errors_stop_on_200_without_refunding_unknown_usage() {
    for detail in [
        json!({"type":"authentication_error"}),
        json!({"type":"authentication_failure","code":"invalid_token"}),
        json!({"type":"authentication_failure"}),
        json!({"code":"INVALID_TOKEN"}),
        json!({"type":"authorization_failure"}),
        json!({"code":"insufficient_scope"}),
        json!({"code":"permission_denied"}),
        json!({"code":"invalid_api_key"}),
        json!({"status":"PERMISSION_DENIED"}),
        json!({"code":403}),
        json!({"type":"rate_limit_error"}),
        json!({"code":"quota_exceeded"}),
        json!({"type":"insufficient_quota","code":"insufficient_quota","param":null}),
        json!({"type":"invalid_request_error","code":"billing_hard_limit_reached"}),
        json!({"code":"insufficient_balance"}),
        json!({"status":"RESOURCE_EXHAUSTED","code":8}),
        json!({"code":"RateLimitExceeded"}),
        json!({"type":"too_many_requests"}),
        json!({"code":"API_KEY_INVALID"}),
        json!({"code":"API_KEY_MISSING"}),
        json!({"code":"REVOKED_API_KEY"}),
        json!({"message":"未知服务拒绝"}),
        json!({"vendor_status":"new_protocol_error"}),
        json!({"type":"invalid_token_count","message":"authentication_failure"}),
        json!({"type":"invalid_request_error","message":"authentication_error"}),
        json!({"code":"invalid_request","message":"quota_exceeded"}),
        json!({"code":"quota_exceeded_in_example"}),
        json!({"code":"rate_limit_remaining"}),
        json!({"code":"invalid_token_count"}),
        json!("permission_denied"),
        json!({"code":"authorization-denied"}),
        json!({"statusCode":"429"}),
    ] {
        let (fixture, run, attempts) =
            saved_recovery_fixture_with_transport(&["success", "success"], "local_openai");
        let store = Store::open(&fixture.project).unwrap().unwrap();
        let directory = store.root.join(&attempts[0].directory);
        let bytes = serde_json::to_vec(&json!({"error":detail})).unwrap();
        let mut receipt: provider::Receipt =
            serde_json::from_slice(&fs::read(directory.join("receipt.json")).unwrap()).unwrap();
        receipt.response_sha256 = sha256(&bytes);
        receipt.response_bytes = bytes.len() as u64;
        fs::write(directory.join("response.bin"), bytes).unwrap();
        fs::write(directory.join("receipt.json"), encoded(&receipt).unwrap()).unwrap();
        for _ in 0..2 {
            let stopped = super::super::run(&fixture.project, &run, Default::default()).unwrap();
            assert_eq!(stopped.error.unwrap().code, "COMPILE_SERVICE_STOP");
            assert_eq!(
                (
                    stopped.units_confirmed,
                    stopped.units_failed,
                    stopped.attempts
                ),
                (0, 1, 2)
            );
            assert_eq!(
                store.attempts_needing_recovery(&run).unwrap()[0].request_id,
                attempts[1].request_id
            );
            let paid = stopped.budget.unwrap();
            assert_eq!(paid["accounted_tokens"], 100);
            assert_eq!(paid["pending_reserved_tokens"], 4000);
        }
        let mut budget = BudgetAuthority::open(&fixture.config.usage_ledger).unwrap();
        assert_eq!(
            budget
                .attempt(&super::super::key(&run, &attempts[0]))
                .unwrap()
                .unwrap()
                .state,
            BudgetAttemptState::Unknown
        );
    }
}

#[test]
fn r01_auth_words_inside_valid_content_or_malformed_candidates_are_not_service_stops() {
    assert!(!provider::service_error(
        b"invalid_token authentication_failure"
    ));
    for value in [
        json!({"choices":[{"message":{"content":"{\"error\":{\"code\":\"API_KEY_MISSING\"}}"}}]}),
        json!({"choices":[{"message":{"content":"{malformed"}}]}),
        json!({"choices":[]}),
        json!({"choices":[{"message":{"content":"quota_exceeded"}}]}),
        json!({"error":null}),
        json!({"code":403}),
        json!({"choices":[{"message":{"error":{"type":"authentication_error"}}}]}),
    ] {
        assert!(!provider::service_error(
            &serde_json::to_vec(&value).unwrap()
        ));
    }
    let fixture = Fixture::new(&[(
        r#"Model error: {"error":{"type":"authentication_error"}}."#,
        "text_ready",
    )]);
    let mut budget = fixture.authority();
    let (store, run) = fixture.run();
    let unit = fixture.prepare_all(&store, &run).remove(0);
    let (attempt, _) = fixture.sealed(&store, &run, &unit, &[], |_| {});
    fixture.reserve_sent(&mut budget, &run, &attempt);
    super::super::finish(
        &fixture.project,
        &run,
        &store,
        &fixture.config,
        &mut budget,
        &unit,
        &attempt,
        "",
    )
    .unwrap();
    assert_eq!(store.summary(&run).unwrap().atoms, 1);
    assert_eq!(budget.status().unwrap().pending_reserved_tokens, 0);
}

#[test]
fn r01_http_temporary_failures_with_error_envelopes_continue_to_the_next_receipt() {
    for status in ["408", "503", "timeout"] {
        let (fixture, run, attempts) =
            saved_recovery_fixture_with_transport(&[status, "success"], "local_openai");
        let store = Store::open(&fixture.project).unwrap().unwrap();
        let directory = store.root.join(&attempts[0].directory);
        let bytes = br#"{"error":{"message":"temporary outage"}}"#;
        let mut receipt: provider::Receipt =
            serde_json::from_slice(&fs::read(directory.join("receipt.json")).unwrap()).unwrap();
        receipt.response_sha256 = sha256(bytes);
        receipt.response_bytes = bytes.len() as u64;
        fs::write(directory.join("response.bin"), bytes).unwrap();
        fs::write(directory.join("receipt.json"), encoded(&receipt).unwrap()).unwrap();
        let summary = super::super::run(&fixture.project, &run, Default::default()).unwrap();
        assert!(summary.error.is_none());
        assert_eq!((summary.units_failed, summary.units_confirmed), (1, 1));
        assert_eq!(summary.budget.unwrap()["pending_reserved_tokens"], 2000);
    }
}

#[test]
fn r01_service_stop_is_atomic_and_never_consumes_the_next_receipt() {
    for status in ["400", "401", "403", "429"] {
        let (fixture, run, attempts) = saved_recovery_fixture(&[status, "success"]);
        let store = Store::open(&fixture.project).unwrap().unwrap();
        let mut budget = BudgetAuthority::open(&fixture.config.usage_ledger).unwrap();
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let failure = super::super::execute(
            &fixture.project,
            &run,
            &store,
            &fixture.config,
            "",
            &mut budget,
            &cancel,
        )
        .unwrap_err();
        assert_eq!(failure.code(), "COMPILE_SERVICE_STOP");
        let stopped = super::super::run(&fixture.project, &run, cancel).unwrap();
        assert_eq!(stopped.status, "failed");
        assert_eq!(stopped.error.unwrap().code, "COMPILE_SERVICE_STOP");
        assert_eq!(
            (
                stopped.units_confirmed,
                stopped.units_failed,
                stopped.retryable_units
            ),
            (0, 1, 1)
        );
        assert_eq!(
            store.attempts_needing_recovery(&run).unwrap()[0].request_id,
            attempts[1].request_id
        );
        let paid = budget.status().unwrap();
        assert_eq!(
            (paid.accounted_tokens, paid.pending_reserved_tokens),
            (250, 2000)
        );
        assert_eq!(stopped.budget.unwrap(), json!(paid));
    }
}

#[test]
fn r01_blank_page_and_budget_snapshot_reexport_are_version_bound() {
    let fixture = Fixture::new(&[("", "blank"), ("", "needs_ocr")]);
    let mut budget = fixture.authority();
    let (store, run) = fixture.run();
    assert!(fixture.prepare_all(&store, &run).is_empty());
    super::super::finish_run(&store, &run).unwrap();
    let summary = store.summary(&run).unwrap();
    assert_eq!(
        (
            summary.blank_pages,
            summary.pending_ocr_pages,
            summary.unresolved_pages,
            summary.units_total
        ),
        (1, 1, 1, 0)
    );
    assert_eq!(
        summary.bound_provider.unwrap(),
        json!({"mode":"local_http_test","service":"http://127.0.0.1:1","model":"noetome-test-store"})
    );
    assert_eq!(
        store.query(&run, "dispositions", 0, 1, "").unwrap()["total"],
        0
    );
    let export_to =
        |name| super::super::export(&fixture.project, &run, &fixture._temp.path().join(name));
    let before = export_to("first").unwrap();
    let other = store
        .create_run(&fixture.config, std::slice::from_ref(&fixture.scope))
        .unwrap();
    let key = crate::production_budget::BudgetAttemptKey {
        run_id: other,
        unit_id: Uuid::new_v4().to_string(),
        attempt_no: 1,
        request_id: Uuid::new_v4().to_string(),
    };
    budget
        .reserve(&BudgetRequest {
            key: key.clone(),
            request_sha256: sha256(b"other run"),
            reserved_tokens: 3000,
        })
        .unwrap();
    budget.mark_sent(&key).unwrap();
    budget
        .settle(
            &key,
            &BudgetSettlement {
                network_attempts: 1,
                usage: Some(crate::production_budget::BudgetUsage {
                    input_tokens: 100,
                    output_tokens: 50,
                    total_tokens: 150,
                }),
                receipt_sha256: sha256(b"receipt"),
            },
        )
        .unwrap();
    assert_eq!(
        super::super::status(&fixture.project, &run)
            .unwrap()
            .budget
            .unwrap()["accounted_tokens"],
        250
    );
    assert_eq!(before["summary"]["budget"]["accounted_tokens"], 100);
    store
        .connection
        .execute_batch("DROP TABLE export_budget_pins")
        .unwrap();
    assert_eq!(before, export_to("second").unwrap());
    let pages = store.query(&run, "pages", 0, 2, "").unwrap();
    assert_eq!(pages["items"][0]["page_sha256"], fixture.pages[0].2);
    assert_eq!(pages["items"][0]["units_total"], 0);
    for wrong in ["unknown", "needs_ocr"] {
        store
            .connection
            .execute("UPDATE pages SET status=?1 WHERE page_number=1", [wrong])
            .unwrap();
        assert!(export_to(wrong).is_err());
    }
    store
        .connection
        .execute("UPDATE pages SET status='blank' WHERE page_number=1", [])
        .unwrap();
    store
        .connection
        .execute("DELETE FROM export_budget_pins", [])
        .unwrap();
    assert!(export_to("missing-pin").is_err());
    store.connection.execute("INSERT INTO export_budget_pins SELECT run_id,version,sha256 FROM export_budget_versions", []).unwrap();
    assert_eq!(before, export_to("intact").unwrap());
    store
        .connection
        .execute("DELETE FROM export_budget_versions", [])
        .unwrap();
    assert!(export_to("missing-snapshot").is_err());
    assert_eq!(
        store
            .count_in(
                &store.connection,
                "SELECT count(*) FROM export_budget_versions WHERE run_id=?1",
                &run
            )
            .unwrap(),
        0
    );
}

#[test]
fn recovery_continues_after_saved_request_and_candidate_failures() {
    let (fixture, run, _) =
        saved_recovery_fixture(&["request_failure", "candidate_failure", "success"]);
    let store = Store::open(&fixture.project).unwrap().unwrap();
    let mut budget = BudgetAuthority::open(&fixture.config.usage_ledger).unwrap();
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    super::super::execute(
        &fixture.project,
        &run,
        &store,
        &fixture.config,
        "noetome-test-artificial-credential-never-in-source",
        &mut budget,
        &cancel,
    )
    .unwrap();
    let summary = store.summary(&run).unwrap();
    assert_eq!(summary.status, "needs_review");
    assert_eq!(
        (
            summary.units_failed,
            summary.units_confirmed,
            summary.atoms,
            summary.ir_revision
        ),
        (2, 1, 1, 1)
    );
    let paid = budget.status().unwrap();
    assert_eq!(
        (
            paid.accounted_tokens,
            paid.pending_reserved_tokens,
            paid.model_attempts
        ),
        (550, 0, 4)
    );
    assert!(store.attempts_needing_recovery(&run).unwrap().is_empty());
    drop(store);
    drop(budget);
    let store = Store::open(&fixture.project).unwrap().unwrap();
    let mut budget = BudgetAuthority::open(&fixture.config.usage_ledger).unwrap();
    super::super::execute(
        &fixture.project,
        &run,
        &store,
        &fixture.config,
        "noetome-test-artificial-credential-never-in-source",
        &mut budget,
        &cancel,
    )
    .unwrap();
    assert_eq!(
        encoded(&budget.status().unwrap()).unwrap(),
        encoded(&paid).unwrap()
    );
    assert_eq!(store.summary(&run).unwrap().ir_revision, 1);
    assert_eq!(store.attempts(&run).unwrap().len(), 3);
}

#[test]
fn recovery_stops_at_five_consecutive_saved_failures() {
    let (fixture, run, attempts) = saved_recovery_fixture(&[
        "request_failure",
        "candidate_failure",
        "request_failure",
        "candidate_failure",
        "request_failure",
        "success",
    ]);
    let store = Store::open(&fixture.project).unwrap().unwrap();
    let mut budget = BudgetAuthority::open(&fixture.config.usage_ledger).unwrap();
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let failure = super::super::execute(
        &fixture.project,
        &run,
        &store,
        &fixture.config,
        "noetome-test-artificial-credential-never-in-source",
        &mut budget,
        &cancel,
    )
    .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_UNIT_FAILURES");
    let summary = store.summary(&run).unwrap();
    assert_eq!(
        (
            summary.units_failed,
            summary.units_confirmed,
            summary.ir_revision
        ),
        (5, 0, 0)
    );
    let paid = budget.status().unwrap();
    assert_eq!(
        (
            paid.accounted_tokens,
            paid.pending_reserved_tokens,
            paid.model_attempts
        ),
        (850, 2000, 7)
    );
    assert_eq!(store.attempts_needing_recovery(&run).unwrap().len(), 1);
    assert_eq!(
        budget
            .attempt(&super::super::key(&run, &attempts[5]))
            .unwrap()
            .unwrap()
            .state,
        BudgetAttemptState::Sent
    );
}

#[test]
fn recovery_success_resets_consecutive_saved_failure_count() {
    let (fixture, run, _) = saved_recovery_fixture(&[
        "request_failure",
        "candidate_failure",
        "request_failure",
        "candidate_failure",
        "success",
        "request_failure",
        "candidate_failure",
        "request_failure",
        "candidate_failure",
        "success",
    ]);
    let store = Store::open(&fixture.project).unwrap().unwrap();
    let mut budget = BudgetAuthority::open(&fixture.config.usage_ledger).unwrap();
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    super::super::execute(
        &fixture.project,
        &run,
        &store,
        &fixture.config,
        "noetome-test-artificial-credential-never-in-source",
        &mut budget,
        &cancel,
    )
    .unwrap();
    let summary = store.summary(&run).unwrap();
    assert_eq!(
        (
            summary.units_failed,
            summary.units_confirmed,
            summary.atoms,
            summary.ir_revision
        ),
        (8, 2, 2, 2)
    );
    assert_eq!(summary.status, "needs_review");
    let paid = budget.status().unwrap();
    assert_eq!(
        (
            paid.accounted_tokens,
            paid.pending_reserved_tokens,
            paid.model_attempts
        ),
        (1600, 0, 11)
    );
}

#[test]
fn recovery_budget_failure_stops_before_later_receipt() {
    let (fixture, run, attempts) = saved_recovery_fixture(&["budget_failure", "success"]);
    let store = Store::open(&fixture.project).unwrap().unwrap();
    let mut budget = BudgetAuthority::open(&fixture.config.usage_ledger).unwrap();
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let failure = super::super::execute(
        &fixture.project,
        &run,
        &store,
        &fixture.config,
        "noetome-test-artificial-credential-never-in-source",
        &mut budget,
        &cancel,
    )
    .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_BUDGET_STOP");
    let summary = store.summary(&run).unwrap();
    assert_eq!(
        (summary.units_confirmed, summary.atoms, summary.ir_revision),
        (0, 0, 0)
    );
    let paid = budget.status().unwrap();
    assert_eq!(
        (paid.accounted_tokens, paid.pending_reserved_tokens),
        (713, 2000)
    );
    assert_eq!(
        budget
            .attempt(&super::super::key(&run, &attempts[0]))
            .unwrap()
            .unwrap()
            .state,
        BudgetAttemptState::Known
    );
    assert_eq!(
        budget
            .attempt(&super::super::key(&run, &attempts[1]))
            .unwrap()
            .unwrap()
            .state,
        BudgetAttemptState::Sent
    );
}

#[test]
fn budget_stop_survives_crash_before_run_error_handler() {
    let (fixture, run, attempts) =
        saved_recovery_fixture_with_transport(&["budget_failure", "success"], "local_openai");
    let store = Store::open(&fixture.project).unwrap().unwrap();
    let mut budget = BudgetAuthority::open(&fixture.config.usage_ledger).unwrap();
    let unit = store.unit(&run, &attempts[0].unit_id).unwrap();
    // Simulate a crash after finish returns but before run can persist its error.
    // Both responses already exist, so reopening must not contact any provider.
    let failure = super::super::finish(
        &fixture.project,
        &run,
        &store,
        &fixture.config,
        &mut budget,
        &unit,
        &attempts[0],
        "",
    )
    .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_BUDGET_STOP");
    let paid = budget.status().unwrap();
    assert_eq!(
        (paid.accounted_tokens, paid.pending_reserved_tokens),
        (713, 2000)
    );
    assert!(paid.remaining_tokens > 0);
    let before_budget = encoded(&paid).unwrap();
    let crashed = store.summary(&run).unwrap();
    assert_eq!(crashed.status, "budget_stop");
    assert_eq!(crashed.error.unwrap().code, "COMPILE_BUDGET_STOP");
    drop(store);
    drop(budget);

    assert_eq!(
        super::super::control(&fixture.project, &run, "retry")
            .unwrap_err()
            .code(),
        "COMPILE_BUDGET_STOP"
    );
    let reopened = Store::open(&fixture.project).unwrap().unwrap();
    assert_eq!(
        reopened.resume(&run).unwrap_err().code(),
        "COMPILE_BUDGET_STOP"
    );
    drop(reopened);
    // Reopen through the public entry point twice, without manually setting a run error.
    for _ in 0..2 {
        let resumed = super::super::run(
            &fixture.project,
            &run,
            std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        )
        .unwrap();
        assert_eq!(resumed.status, "budget_stop");
        assert_eq!(resumed.error.unwrap().code, "COMPILE_BUDGET_STOP");
        assert_eq!(
            (resumed.units_confirmed, resumed.atoms, resumed.ir_revision),
            (0, 0, 0)
        );
        let reopened = Store::open(&fixture.project).unwrap().unwrap();
        let persisted = reopened.summary(&run).unwrap();
        assert_eq!(persisted.status, "budget_stop");
        assert_eq!(persisted.error.unwrap().code, "COMPILE_BUDGET_STOP");
        assert_eq!(
            reopened
                .attempt(&run, &attempts[1].request_id)
                .unwrap()
                .state,
            "sent"
        );
        let attempt_count: i64 = reopened
            .connection
            .query_row(
                "SELECT COUNT(*) FROM attempts WHERE run_id=?1",
                [&run],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(attempt_count, 2);
        let mut reopened_budget = BudgetAuthority::open(&fixture.config.usage_ledger).unwrap();
        assert_eq!(
            encoded(&reopened_budget.status().unwrap()).unwrap(),
            before_budget
        );
        assert_eq!(
            reopened_budget
                .attempt(&super::super::key(&run, &attempts[0]))
                .unwrap()
                .unwrap()
                .state,
            BudgetAttemptState::Known
        );
        assert_eq!(
            reopened_budget
                .attempt(&super::super::key(&run, &attempts[1]))
                .unwrap()
                .unwrap()
                .state,
            BudgetAttemptState::Sent
        );
    }
}

#[test]
fn scope_page_ordinals_support_last_u32_physical_page() {
    let mut source = SourceScope {
        source_id: "authored-scope-boundary".into(),
        source_sha256: "a".repeat(64),
        display_name: "authored.pdf".into(),
        byte_length: 1,
        physical_pages: u32::MAX,
        scope_schema_version: None,
        page_ranges: None,
    };
    source.validate_ranges().unwrap();
    assert_eq!(source.selected_pages(), u64::from(u32::MAX));
    assert_eq!(source.page_at(u32::MAX - 1), Some(u32::MAX));
    assert_eq!(source.page_at(u32::MAX), None);
    source.scope_schema_version = Some(1);
    source.page_ranges = Some(vec![PageRange {
        start_page: 1,
        end_page: u32::MAX,
    }]);
    source.validate_ranges().unwrap();
    assert_eq!(source.selected_pages(), u64::from(u32::MAX));
    assert_eq!(source.page_at(u32::MAX - 1), Some(u32::MAX));
    assert_eq!(source.page_at(u32::MAX), None);
    source.page_ranges = Some(vec![
        PageRange {
            start_page: 2,
            end_page: 3,
        },
        PageRange {
            start_page: u32::MAX,
            end_page: u32::MAX,
        },
    ]);
    source.validate_ranges().unwrap();
    assert_eq!(source.selected_pages(), 3);
    assert_eq!(
        (
            source.page_at(0),
            source.page_at(1),
            source.page_at(2),
            source.page_at(3)
        ),
        (Some(2), Some(3), Some(u32::MAX), None)
    );
    for page in [0, 1, 4, u32::MAX - 1] {
        assert!(!source.contains_page(page));
    }
    assert!(source.contains_page(u32::MAX));
}

#[test]
fn scope_metadata_rejects_partial_and_unknown_versions() {
    let legacy = json!({"source_id":"authored-scope-metadata","source_sha256":"a".repeat(64),
        "display_name":"authored.pdf","byte_length":1,"physical_pages":3});
    let mut source: SourceScope = serde_json::from_value(legacy.clone()).unwrap();
    source.validate_ranges().unwrap();
    assert_eq!(serde_json::to_value(&source).unwrap(), legacy);
    let range = PageRange {
        start_page: 2,
        end_page: 3,
    };
    for (version, ranges) in [
        (Some(1), None),
        (None, Some(vec![range.clone()])),
        (Some(2), Some(vec![range])),
        (Some(1), Some(vec![])),
    ] {
        source.scope_schema_version = version;
        source.page_ranges = ranges;
        assert_eq!(
            source.validate_ranges().unwrap_err().code(),
            "COMPILE_SCOPE"
        );
    }
    source.scope_schema_version = None;
    source.page_ranges = None;
    source.physical_pages = 0;
    assert_eq!(
        source.validate_ranges().unwrap_err().code(),
        "COMPILE_SCOPE"
    );
}

#[test]
fn recovery_global_failure_stops_before_later_receipt() {
    for (outcome, expected) in [
        ("changed_receipt", "COMPILE_RECEIPT"),
        ("paused", "COMPILE_PAUSED"),
    ] {
        let (fixture, run, attempts) = saved_recovery_fixture(&[outcome, "success"]);
        let store = Store::open(&fixture.project).unwrap().unwrap();
        let mut budget = BudgetAuthority::open(&fixture.config.usage_ledger).unwrap();
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let failure = super::super::execute(
            &fixture.project,
            &run,
            &store,
            &fixture.config,
            "noetome-test-artificial-credential-never-in-source",
            &mut budget,
            &cancel,
        )
        .unwrap_err();
        assert_eq!(failure.code(), expected, "{outcome}");
        let summary = store.summary(&run).unwrap();
        assert_eq!(
            (summary.units_confirmed, summary.atoms, summary.ir_revision),
            (0, 0, 0)
        );
        let paid = budget.status().unwrap();
        assert_eq!(
            (paid.accounted_tokens, paid.pending_reserved_tokens),
            (100, 4000)
        );
        assert_eq!(
            budget
                .attempt(&super::super::key(&run, &attempts[1]))
                .unwrap()
                .unwrap()
                .state,
            BudgetAttemptState::Sent
        );
    }
}

fn export_tree_files(root: &Path) -> Vec<String> {
    fn walk(directory: &Path, root: &Path, files: &mut Vec<String>) {
        let mut entries = fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect::<Vec<_>>();
        entries.sort();
        for path in entries {
            let metadata = fs::symlink_metadata(&path).unwrap();
            if metadata.file_type().is_dir() {
                walk(&path, root, files);
            } else {
                files.push(
                    path.strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
            }
        }
    }
    let mut files = vec![];
    walk(root, root, &mut files);
    files
}

fn committed_fixture(_name: &str) -> (Fixture, Store, String) {
    let mut fixture = Fixture::new(&[("Diffusion is authored evidence.", "text_ready")]);
    fixture.config.request_strategy_version = None;
    drop(fixture.authority());
    let (store, run) = fixture.run();
    let units = fixture.prepare_all(&store, &run);
    let unit = &units[0];
    let (attempt, batch) = fixture.sealed(&store, &run, unit, &[], |_| {});
    store.commit_batch(&run, unit, &attempt, batch).unwrap();
    (fixture, store, run)
}

fn exported_fixture(name: &str) -> (Fixture, PathBuf, RunSummary, Vec<Value>) {
    let (fixture, store, run) = committed_fixture(name);
    drop(store);
    let output = fixture._temp.path().join(name);
    let report = super::super::export(&fixture.project, &run, &output).unwrap();
    let summary: RunSummary = serde_json::from_value(report["summary"].clone()).unwrap();
    let manifest: Value =
        serde_json::from_slice(&fs::read(output.join("export-manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["run_id"], run);
    assert_eq!(manifest["status"], "complete");
    assert_eq!(manifest["self_included"], false);
    let files = manifest["files"].as_array().unwrap().clone();
    (fixture, output, summary, files)
}

fn manifest_files(output: &Path) -> Vec<Value> {
    let manifest: Value =
        serde_json::from_slice(&fs::read(output.join("export-manifest.json")).unwrap()).unwrap();
    manifest["files"].as_array().unwrap().clone()
}

fn write_manifest_files(output: &Path, files: &[Value]) {
    let path = output.join("export-manifest.json");
    let mut manifest: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    manifest["files"] = Value::Array(files.to_vec());
    fs::write(&path, serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
}

fn rewrite_export_artifact(output: &Path, relative: &str, bytes: &[u8]) -> Vec<Value> {
    fs::write(output.join(relative), bytes).unwrap();
    let mut files = manifest_files(output);
    let entry = files
        .iter_mut()
        .find(|entry| entry["path"] == relative)
        .unwrap_or_else(|| panic!("manifest does not declare {relative}"));
    entry["fingerprint"] = json!({"bytes": bytes.len() as u64, "sha256": sha256(bytes)});
    write_manifest_files(output, &files);
    files
}

fn remove_export_artifact(output: &Path, relative: &str, files: &mut Vec<Value>) {
    fs::remove_file(output.join(relative)).unwrap();
    let before = files.len();
    files.retain(|entry| entry["path"] != relative);
    assert_eq!(
        files.len(),
        before - 1,
        "manifest did not declare {relative}"
    );
    write_manifest_files(output, files);
}

fn index_lines(output: &Path, kind: &str) -> Vec<Value> {
    fs::read_to_string(output.join(format!(".noetome-index/{kind}.ndjson")))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn write_index_lines(output: &Path, kind: &str, rows: &[Value]) -> Vec<Value> {
    let mut bytes = Vec::new();
    for row in rows {
        bytes.extend_from_slice(&serde_json::to_vec(row).unwrap());
        bytes.push(b'\n');
    }
    rewrite_export_artifact(output, &format!(".noetome-index/{kind}.ndjson"), &bytes)
}

fn prepare_pre_manifest_state(output: &Path, run: &str) {
    fs::remove_file(output.join("export-manifest.json")).unwrap();
    let marker = json!({
        "schema_version": 1,
        "run_id": run,
        "status": "incomplete",
    });
    fs::write(
        output.join("compile-export.incomplete.json"),
        serde_json::to_vec(&marker).unwrap(),
    )
    .unwrap();
}

fn precise_exported_fixture(
    name: &str,
    status: &str,
) -> (Fixture, PathBuf, RunSummary, Vec<Value>) {
    let mut fixture = Fixture::new(&[("Diffuse evidence remains authored.", status)]);
    fixture.config.request_strategy_version = Some(2);
    drop(fixture.authority());
    let (store, run) = fixture.run();
    let units = fixture.prepare_all(&store, &run);
    for unit in &units {
        let (attempt, batch) = fixture.sealed(&store, &run, unit, &[], |_| {});
        store.commit_batch(&run, unit, &attempt, batch).unwrap();
    }
    drop(store);
    let output = fixture._temp.path().join(name);
    let report = super::super::export(&fixture.project, &run, &output).unwrap();
    let summary: RunSummary = serde_json::from_value(report["summary"].clone()).unwrap();
    let files = manifest_files(&output);
    (fixture, output, summary, files)
}

fn rewrite_artifact_and_report(output: &Path, relative: &str, bytes: &[u8]) -> Vec<Value> {
    fs::write(output.join(relative), bytes).unwrap();
    let mut files = manifest_files(output);
    let entry = files
        .iter_mut()
        .find(|entry| entry["path"] == relative)
        .unwrap_or_else(|| panic!("manifest does not declare {relative}"));
    entry["fingerprint"] = json!({"bytes": bytes.len() as u64, "sha256": sha256(bytes)});
    write_manifest_files(output, &files);
    if relative != "处理范围.json" {
        let report_path = "处理范围.json";
        let mut report: Value =
            serde_json::from_slice(&fs::read(output.join(report_path)).unwrap()).unwrap();
        let report_entry = report["files"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|entry| entry["path"] == relative)
            .unwrap_or_else(|| panic!("scope report does not declare {relative}"));
        report_entry["fingerprint"] = json!({"bytes": bytes.len() as u64, "sha256": sha256(bytes)});
        let report_bytes = serde_json::to_vec_pretty(&report).unwrap();
        fs::write(output.join(report_path), &report_bytes).unwrap();
        let mut files = manifest_files(output);
        let entry = files
            .iter_mut()
            .find(|entry| entry["path"] == report_path)
            .unwrap();
        entry["fingerprint"] =
            json!({"bytes": report_bytes.len() as u64, "sha256": sha256(&report_bytes)});
        write_manifest_files(output, &files);
    }
    manifest_files(output)
}

fn remove_artifact_and_report(output: &Path, relative: &str) -> Vec<Value> {
    fs::remove_file(output.join(relative)).unwrap();
    let mut files = manifest_files(output);
    files.retain(|entry| entry["path"] != relative);
    write_manifest_files(output, &files);
    let report_path = "处理范围.json";
    let mut report: Value =
        serde_json::from_slice(&fs::read(output.join(report_path)).unwrap()).unwrap();
    report["files"]
        .as_array_mut()
        .unwrap()
        .retain(|entry| entry["path"] != relative);
    let report_bytes = serde_json::to_vec_pretty(&report).unwrap();
    fs::write(output.join(report_path), &report_bytes).unwrap();
    let mut files = manifest_files(output);
    let entry = files
        .iter_mut()
        .find(|entry| entry["path"] == report_path)
        .unwrap();
    entry["fingerprint"] =
        json!({"bytes": report_bytes.len() as u64, "sha256": sha256(&report_bytes)});
    write_manifest_files(output, &files);
    manifest_files(output)
}

fn add_artifact_and_report(output: &Path, relative: &str, bytes: &[u8]) -> Vec<Value> {
    fs::write(output.join(relative), bytes).unwrap();
    let mut files = manifest_files(output);
    files.push(json!({
        "path": relative,
        "fingerprint": {"bytes": bytes.len() as u64, "sha256": sha256(bytes)}
    }));
    write_manifest_files(output, &files);
    let report_path = "处理范围.json";
    let mut report: Value =
        serde_json::from_slice(&fs::read(output.join(report_path)).unwrap()).unwrap();
    report["files"].as_array_mut().unwrap().push(json!({
        "path": relative,
        "fingerprint": {"bytes": bytes.len() as u64, "sha256": sha256(bytes)}
    }));
    let report_bytes = serde_json::to_vec_pretty(&report).unwrap();
    fs::write(output.join(report_path), &report_bytes).unwrap();
    let mut files = manifest_files(output);
    let entry = files
        .iter_mut()
        .find(|entry| entry["path"] == report_path)
        .unwrap();
    entry["fingerprint"] =
        json!({"bytes": report_bytes.len() as u64, "sha256": sha256(&report_bytes)});
    write_manifest_files(output, &files);
    manifest_files(output)
}

fn ndjson_bytes(rows: &[Value]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for row in rows {
        bytes.extend_from_slice(&serde_json::to_vec(row).unwrap());
        bytes.push(b'\n');
    }
    bytes
}

#[test]
fn complete_export_manifest_matches_actual_files_without_incomplete() {
    let (_fixture, output, summary, files) = exported_fixture("complete-manifest");
    let actual = export_tree_files(&output);
    assert_eq!(
        files.len() + 1,
        actual.len(),
        "declared {files:?}, actual {actual:?}"
    );
    assert!(!output.join("compile-export.incomplete.json").exists());
    let manifest: Value =
        serde_json::from_slice(&fs::read(output.join("export-manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["schema_version"], 1);
    assert_eq!(manifest["run_id"], summary.run_id);
    assert_eq!(manifest["status"], "complete");
    assert_eq!(manifest["self_included"], false);
    for entry in &files {
        let path = entry["path"].as_str().unwrap();
        assert!(output.join(path).is_file(), "missing declared file {path}");
    }
}

#[test]
fn read_snapshot_isolates_summary_query_evidence_and_config() {
    let (fixture, store, run) = committed_fixture("snapshot-isolation");
    let snapshot = store.read_snapshot().unwrap();
    let before = snapshot.summary(&run).unwrap();
    assert_eq!(
        (
            before.units_total,
            before.units_confirmed,
            before.units_failed,
            before.atoms
        ),
        (1, 1, 0, 1)
    );
    let before_units = snapshot.query(&run, "units", 0, 50, "").unwrap();
    assert_eq!(before_units["items"][0]["status"], "confirmed");
    let before_evidence = snapshot.query(&run, "evidence", 0, 50, "").unwrap();
    let evidence_id = before_evidence["items"][0]["evidence_id"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(snapshot.evidence(&run, &evidence_id).is_ok());
    assert_eq!(
        snapshot.config(&run).unwrap().strategy_version().unwrap(),
        1
    );
    let database = Connection::open(store.root.join("compile.sqlite")).unwrap();
    database
        .busy_timeout(std::time::Duration::from_secs(5))
        .unwrap();
    assert_eq!(
        database
            .execute(
                "UPDATE units SET status='failed' WHERE run_id=?1",
                params![&run],
            )
            .unwrap(),
        1
    );
    assert_eq!(
        database
            .execute("DELETE FROM atom_concepts WHERE run_id=?1", params![&run],)
            .unwrap(),
        1
    );
    assert_eq!(
        database
            .execute("DELETE FROM atoms WHERE run_id=?1", params![&run])
            .unwrap(),
        1
    );
    assert_eq!(
        database
            .execute("DELETE FROM evidence WHERE run_id=?1", params![&run])
            .unwrap(),
        1
    );
    let mut changed_config = fixture.config.clone();
    changed_config.request_strategy_version = Some(2);
    let raw_config = serde_json::to_string(&changed_config).unwrap();
    assert_eq!(
        database
            .execute(
                "UPDATE runs SET config_json=?1,config_sha256=?2 WHERE run_id=?3",
                params![&raw_config, sha256(raw_config.as_bytes()), &run],
            )
            .unwrap(),
        1
    );
    let during = snapshot.summary(&run).unwrap();
    assert_eq!(
        (during.units_confirmed, during.units_failed, during.atoms),
        (1, 0, 1)
    );
    let during_units = snapshot.query(&run, "units", 0, 50, "").unwrap();
    assert_eq!(during_units["items"][0]["status"], "confirmed");
    assert!(snapshot.evidence(&run, &evidence_id).is_ok());
    assert_eq!(
        snapshot.config(&run).unwrap().strategy_version().unwrap(),
        1
    );
    drop(snapshot);
    let after = store.summary(&run).unwrap();
    assert_eq!(
        (after.units_confirmed, after.units_failed, after.atoms),
        (0, 1, 0)
    );
    let after_units = store.query(&run, "units", 0, 50, "").unwrap();
    assert_eq!(after_units["items"][0]["status"], "failed");
    assert!(store.evidence(&run, &evidence_id).is_err());
    assert_eq!(store.config(&run).unwrap().strategy_version().unwrap(), 2);
}

#[test]
fn bundle_validation_rejects_modified_declared_file() {
    let (_fixture, output, summary, files) = exported_fixture("modified-declared-file");
    let run = summary.run_id.clone();
    let overview = output.join("学习笔记.md");
    let mut changed = fs::read(&overview).unwrap();
    changed.extend_from_slice(b"tampered");
    fs::write(&overview, changed).unwrap();
    let failure =
        super::super::export::validate_export_bundle(&output, &run, &summary, &files).unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_validation_rejects_missing_declared_file() {
    let (_fixture, output, summary, files) = exported_fixture("missing-declared-file");
    let run = summary.run_id.clone();
    fs::remove_file(output.join("学习笔记.md")).unwrap();
    let failure =
        super::super::export::validate_export_bundle(&output, &run, &summary, &files).unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_validation_rejects_unknown_file() {
    let (_fixture, output, summary, files) = exported_fixture("unknown-file");
    let run = summary.run_id.clone();
    fs::write(output.join("unknown.txt"), b"unexpected").unwrap();
    let failure =
        super::super::export::validate_export_bundle(&output, &run, &summary, &files).unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_validation_rejects_replaced_hardlink_and_symlink() {
    let (fixture, output, summary, files) = exported_fixture("replaced-links");
    let run = summary.run_id.clone();
    let overview = output.join("学习笔记.md");
    let external = fixture._temp.path().join("external-copy.md");
    fs::write(&external, fs::read(&overview).unwrap()).unwrap();
    fs::remove_file(&overview).unwrap();
    fs::hard_link(&external, &overview).unwrap();
    let failure =
        super::super::export::validate_export_bundle(&output, &run, &summary, &files).unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");

    #[cfg(unix)]
    {
        fs::remove_file(&overview).unwrap();
        std::os::unix::fs::symlink(&external, &overview).unwrap();
        let failure = super::super::export::validate_export_bundle(&output, &run, &summary, &files)
            .unwrap_err();
        assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    }
}

#[test]
fn bundle_validation_rejects_broken_note_mapping() {
    let (_fixture, output, summary, _files) = exported_fixture("broken-note-mapping");
    let run = summary.run_id.clone();
    let notes_path = output.join(".noetome-index/notes.ndjson");
    let mut note: Value = serde_json::from_slice(&fs::read(&notes_path).unwrap()).unwrap();
    note["note_id"] = json!(Uuid::new_v4().to_string());
    let mut changed = serde_json::to_vec(&note).unwrap();
    changed.push(b'\n');
    fs::write(&notes_path, &changed).unwrap();

    let mut manifest: Value =
        serde_json::from_slice(&fs::read(output.join("export-manifest.json")).unwrap()).unwrap();
    let mut updated_files = manifest["files"].as_array().unwrap().clone();
    for entry in &mut updated_files {
        if entry["path"] == ".noetome-index/notes.ndjson" {
            entry["fingerprint"] = json!({
                "bytes": changed.len() as u64,
                "sha256": sha256(&changed),
            });
        }
    }
    manifest["files"] = Value::Array(updated_files.clone());
    fs::write(
        output.join("export-manifest.json"),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();

    let failure =
        super::super::export::validate_export_bundle(&output, &run, &summary, &updated_files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_finalize_failure_keeps_incomplete_marker_without_complete_manifest() {
    let (fixture, output, summary, files) = exported_fixture("finalize-failure");
    let run = summary.run_id.clone();
    fs::remove_file(output.join("export-manifest.json")).unwrap();
    let marker = json!({
        "schema_version": 1,
        "run_id": run,
        "status": "incomplete",
    });
    fs::write(
        output.join("compile-export.incomplete.json"),
        serde_json::to_vec(&marker).unwrap(),
    )
    .unwrap();
    fs::write(output.join("unknown.txt"), b"unexpected").unwrap();

    let failure =
        super::super::export::finalize_export(&fixture.project, &output, &run, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    let marker: Value =
        serde_json::from_slice(&fs::read(output.join("compile-export.incomplete.json")).unwrap())
            .unwrap();
    assert_eq!(marker["schema_version"], 1);
    assert_eq!(marker["run_id"], run);
    assert_eq!(marker["status"], "incomplete");
    assert_eq!(marker["error_code"], "COMPILE_EXPORT_INTEGRITY");
    assert!(!marker["error_message"].as_str().unwrap().is_empty());
    let manifest = output.join("export-manifest.json");
    let complete = manifest.is_file()
        && serde_json::from_slice::<Value>(&fs::read(&manifest).unwrap()).unwrap()["status"]
            == "complete";
    assert!(
        !complete,
        "complete manifest must not survive a failed finalize"
    );
}

#[test]
fn bundle_rejects_complete_and_incomplete_coexistence() {
    let (fixture, output, summary, files) = exported_fixture("coexisting-controls");
    fs::write(
        output.join("compile-export.incomplete.json"),
        serde_json::to_vec(&json!({
            "schema_version": 1,
            "run_id": summary.run_id,
            "status": "incomplete"
        }))
        .unwrap(),
    )
    .unwrap();
    let failure = super::super::export::validate_export_bundle_with_project(
        Some(&fixture.project),
        &output,
        &summary.run_id,
        &summary,
        &files,
    )
    .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(failure.to_string().contains("同时存在"));
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(failure.to_string().contains("同时存在"));
}

#[test]
fn bundle_rejects_incomplete_marker_claiming_complete() {
    let (_fixture, output, summary, files) = exported_fixture("marker-claims-complete");
    prepare_pre_manifest_state(&output, &summary.run_id);
    fs::write(
        output.join("compile-export.incomplete.json"),
        serde_json::to_vec(&json!({
            "schema_version": 1,
            "run_id": summary.run_id,
            "status": "complete",
            "error_code": "COMPILE_EXPORT_INTEGRITY"
        }))
        .unwrap(),
    )
    .unwrap();
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(failure.to_string().contains("incomplete 状态"));
}

#[test]
fn bundle_rejects_incomplete_marker_with_nonstring_error_code() {
    let (_fixture, output, summary, files) = exported_fixture("marker-bad-error-code");
    prepare_pre_manifest_state(&output, &summary.run_id);
    fs::write(
        output.join("compile-export.incomplete.json"),
        serde_json::to_vec(&json!({
            "schema_version": 1,
            "run_id": summary.run_id,
            "status": "incomplete",
            "error_code": 7
        }))
        .unwrap(),
    )
    .unwrap();
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(failure.to_string().contains("错误代码必须是字符串"));
}

#[test]
fn bundle_rejects_invalid_incomplete_marker_with_complete_manifest() {
    let (_fixture, output, summary, files) = exported_fixture("invalid-coexisting-controls");
    fs::write(
        output.join("compile-export.incomplete.json"),
        b"{\"schema_version\":1,\"status\":\"incomplete\"}",
    )
    .unwrap();
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_validation_rejects_unknown_file_after_manifest_publish() {
    let (_fixture, output, summary, files) = exported_fixture("post-manifest-unknown");
    fs::write(output.join(".noetome-index/unexpected.ndjson"), b"{}\n").unwrap();
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_validation_rejects_replaced_index_after_manifest_publish() {
    let (_fixture, output, summary, _files) = exported_fixture("post-manifest-index");
    let relative = ".noetome-index/pages.ndjson";
    let raw = fs::read(output.join(relative)).unwrap();
    let mut changed = raw.clone();
    changed.extend_from_slice(&raw);
    let files = rewrite_export_artifact(&output, relative, &changed);
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_validation_rejects_scope_report_missing_file_entry() {
    let (_fixture, output, summary, _files) = exported_fixture("scope-report-missing");
    let path = "处理范围.json";
    let mut report: Value = serde_json::from_slice(&fs::read(output.join(path)).unwrap()).unwrap();
    let entries = report["files"].as_array_mut().unwrap();
    assert!(entries.len() > 1);
    entries.pop();
    let files =
        rewrite_export_artifact(&output, path, &serde_json::to_vec_pretty(&report).unwrap());
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(failure.to_string().contains("文件集合"));
}

#[test]
fn bundle_validation_rejects_scope_report_duplicate_file_entry() {
    let (_fixture, output, summary, _files) = exported_fixture("scope-report-duplicate");
    let path = "处理范围.json";
    let mut report: Value = serde_json::from_slice(&fs::read(output.join(path)).unwrap()).unwrap();
    let entries = report["files"].as_array_mut().unwrap();
    let first = entries.first().unwrap().clone();
    entries.push(first);
    let files =
        rewrite_export_artifact(&output, path, &serde_json::to_vec_pretty(&report).unwrap());
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_validation_rejects_source_index_originals_claim() {
    let (_fixture, output, summary, _files) = exported_fixture("source-index-originals");
    let path = "source-index.json";
    let mut index: Value = serde_json::from_slice(&fs::read(output.join(path)).unwrap()).unwrap();
    index["originals_included"] = json!(true);
    let files = rewrite_export_artifact(&output, path, &serde_json::to_vec_pretty(&index).unwrap());
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_validation_rejects_duplicate_and_empty_issue_identity() {
    let (_fixture, output, summary, _files) = exported_fixture("issues-identity");
    let duplicate = json!({
        "issue_id": "same-issue",
        "scope": "authored",
        "code": "AUTHORED",
        "detail": {},
        "resolution": "pending",
    });
    let files = write_index_lines(&output, "issues", &[duplicate.clone(), duplicate]);
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");

    let empty = json!({
        "issue_id": "",
        "scope": "authored",
        "code": "AUTHORED",
        "detail": {},
        "resolution": "pending",
    });
    let files = write_index_lines(&output, "issues", &[empty]);
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_validation_rejects_missing_atom_from_note_blocks() {
    let (_fixture, output, summary, _files) = exported_fixture("missing-atom");
    let mut atoms = index_lines(&output, "atoms");
    atoms[0]["atom_id"] = json!(Uuid::new_v4().to_string());
    let files = write_index_lines(&output, "atoms", &atoms);
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_validation_rejects_duplicate_atom_identity() {
    let (_fixture, output, mut summary, _files) = exported_fixture("duplicate-atom");
    let mut atoms = index_lines(&output, "atoms");
    let duplicate = atoms[0].clone();
    atoms.push(duplicate);
    summary.atoms = 2;
    let files = write_index_lines(&output, "atoms", &atoms);
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_validation_rejects_wrong_atom_concept() {
    let (_fixture, output, summary, _files) = exported_fixture("wrong-atom-concept");
    let mut atoms = index_lines(&output, "atoms");
    atoms[0]["concept_ids"] = json!([Uuid::new_v4().to_string()]);
    let files = write_index_lines(&output, "atoms", &atoms);
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_validation_rejects_note_body_block_mismatch() {
    let (_fixture, output, summary, _files) = exported_fixture("note-body-block");
    let notes = index_lines(&output, "notes");
    let note_path = notes[0]["path"].as_str().unwrap();
    let body = fs::read_to_string(output.join(note_path)).unwrap();
    let changed = body.replacen("ordinal=0", "ordinal=1", 1);
    assert_ne!(body, changed);
    let files = rewrite_export_artifact(&output, note_path, changed.as_bytes());
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_validation_rejects_page_source_identity() {
    let (_fixture, output, summary, _files) = exported_fixture("page-source");
    let mut pages = index_lines(&output, "pages");
    pages[0]["source_id"] = json!(Uuid::new_v4().to_string());
    let files = write_index_lines(&output, "pages", &pages);
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_validation_rejects_out_of_range_page_number() {
    let (_fixture, output, summary, _files) = exported_fixture("page-number");
    let mut pages = index_lines(&output, "pages");
    pages[0]["page_number"] = json!(999);
    let files = write_index_lines(&output, "pages", &pages);
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_validation_rejects_duplicate_unit_identity() {
    let (_fixture, output, mut summary, _files) = exported_fixture("duplicate-unit");
    let mut units = index_lines(&output, "units");
    let duplicate = units[0].clone();
    units.push(duplicate);
    summary.units_total = 2;
    summary.units_confirmed = 2;
    let files = write_index_lines(&output, "units", &units);
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_validation_rejects_unit_status_lie() {
    let (_fixture, output, summary, _files) = exported_fixture("unit-status");
    let mut units = index_lines(&output, "units");
    units[0]["status"] = json!("failed");
    let files = write_index_lines(&output, "units", &units);
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_validation_rejects_duplicate_json_keys() {
    let (_fixture, output, summary, _files) = exported_fixture("duplicate-json-key");
    let relative = ".noetome-index/notes.ndjson";
    let files = rewrite_export_artifact(
        &output,
        relative,
        b"{\"note_id\":\"first\",\"note_id\":\"second\"}\n",
    );
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[cfg(unix)]
#[test]
fn bundle_validation_rejects_backslash_and_non_utf8_names() {
    let (_fixture, output, summary, files) = exported_fixture("bad-file-names");
    fs::write(output.join("知识/a\\b.md"), b"unexpected").unwrap();
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");

    fs::remove_file(output.join("知识/a\\b.md")).unwrap();
    use std::os::unix::ffi::OsStringExt;
    let name = std::ffi::OsString::from_vec(b"bad\xff.md".to_vec());
    fs::write(output.join("知识").join(name), b"unexpected").unwrap();
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn precise_bundle_requires_source_locations() {
    let (_fixture, output, summary, _files) =
        precise_exported_fixture("precise-missing-locations", "needs_review");
    let report_path = "处理范围.json";
    let mut report: Value =
        serde_json::from_slice(&fs::read(output.join(report_path)).unwrap()).unwrap();
    report["files"]
        .as_array_mut()
        .unwrap()
        .retain(|entry| entry["path"] != ".noetome-index/source-locations.ndjson");
    let mut files = rewrite_export_artifact(
        &output,
        report_path,
        &serde_json::to_vec_pretty(&report).unwrap(),
    );
    remove_export_artifact(
        &output,
        ".noetome-index/source-locations.ndjson",
        &mut files,
    );
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(failure.to_string().contains("完整束"));
    assert!(failure.to_string().contains("source-locations"));
}

#[test]
fn precise_bundle_rejects_forged_source_location_note_path() {
    let (_fixture, output, summary, _files) =
        precise_exported_fixture("precise-forged-location", "needs_review");
    let mut rows = index_lines(&output, "source-locations");
    assert!(!rows.is_empty());
    rows[0]["note_path"] = json!("学习笔记.md");
    let mut bytes = Vec::new();
    for row in &rows {
        bytes.extend_from_slice(&serde_json::to_vec(row).unwrap());
        bytes.push(b'\n');
    }
    let files = rewrite_export_artifact(&output, ".noetome-index/source-locations.ndjson", &bytes);
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn precise_bundle_rejects_out_of_range_source_location_page() {
    let (_fixture, output, summary, _files) =
        precise_exported_fixture("precise-page-location", "needs_review");
    let mut rows = index_lines(&output, "source-locations");
    rows[0]["page_number"] = json!(999);
    let mut bytes = Vec::new();
    for row in &rows {
        bytes.extend_from_slice(&serde_json::to_vec(row).unwrap());
        bytes.push(b'\n');
    }
    let files = rewrite_export_artifact(&output, ".noetome-index/source-locations.ndjson", &bytes);
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn failure_cleanup_replaces_marker_directory_and_keeps_publish_state() {
    let (_fixture, output, summary, _files) = exported_fixture("cleanup-marker");
    fs::create_dir(output.join("compile-export.incomplete.json")).unwrap();
    super::super::export::record_export_failure(
        &output,
        &summary.run_id,
        &error("COMPILE_EXPORT_INTEGRITY", "injected cleanup failure"),
    )
    .unwrap();
    let marker: Value =
        serde_json::from_slice(&fs::read(output.join("compile-export.incomplete.json")).unwrap())
            .unwrap();
    assert_eq!(marker["status"], "incomplete");
    assert_eq!(marker["error_code"], "COMPILE_EXPORT_INTEGRITY");
    let manifest: Value =
        serde_json::from_slice(&fs::read(output.join("export-manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["status"], "complete");
}

#[test]
fn failure_cleanup_reports_manifest_removal_failure() {
    let (_fixture, output, summary, _files) = exported_fixture("cleanup-manifest");
    let manifest = output.join("export-manifest.json");
    fs::remove_file(&manifest).unwrap();
    fs::create_dir(&manifest).unwrap();
    let failure = super::super::export::record_export_failure(
        &output,
        &summary.run_id,
        &error(
            "COMPILE_EXPORT_INTEGRITY",
            "injected manifest cleanup failure",
        ),
    )
    .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_CLEANUP");
    let marker: Value =
        serde_json::from_slice(&fs::read(output.join("compile-export.incomplete.json")).unwrap())
            .unwrap();
    assert_eq!(marker["status"], "incomplete");
    assert_eq!(marker["error_code"], "COMPILE_EXPORT_INTEGRITY");
}

#[cfg(unix)]
#[test]
fn failure_cleanup_reports_contradictory_complete_only_state() {
    use std::os::unix::fs::PermissionsExt;
    let (_fixture, output, summary, _files) = exported_fixture("cleanup-contradiction");
    let manifest = output.join("export-manifest.json");
    let marker = output.join("compile-export.incomplete.json");
    assert!(manifest.is_file());
    assert!(!marker.exists());
    fs::set_permissions(&output, fs::Permissions::from_mode(0o555)).unwrap();
    let failure = super::super::export::record_export_failure(
        &output,
        &summary.run_id,
        &error("COMPILE_EXPORT_INTEGRITY", "injected marker failure"),
    )
    .unwrap_err();
    fs::set_permissions(&output, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(failure.code(), "COMPILE_EXPORT_CLEANUP");
    assert!(failure.to_string().contains("状态矛盾"));
    assert!(manifest.is_file());
    assert!(!marker.exists());
}

#[test]
fn finalize_publish_failure_leaves_incomplete_only() {
    let (fixture, output, summary, files) = exported_fixture("finalize-publish-failure");
    prepare_pre_manifest_state(&output, &summary.run_id);
    let failure = super::super::export::finalize_export_with_operations(
        &fixture.project,
        &output,
        &summary.run_id,
        &summary,
        &files,
        |_path, _bytes| {
            Err(error(
                "COMPILE_EXPORT_INTEGRITY",
                "injected publish failure",
            ))
        },
    )
    .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(!output.join("export-manifest.json").exists());
    let marker: Value =
        serde_json::from_slice(&fs::read(output.join("compile-export.incomplete.json")).unwrap())
            .unwrap();
    assert_eq!(marker["status"], "incomplete");
    assert_eq!(marker["error_code"], "COMPILE_EXPORT_INTEGRITY");
    assert!(
        marker["error_message"]
            .as_str()
            .unwrap()
            .contains("injected publish failure")
    );
}

#[test]
fn finalize_publish_error_after_writing_manifest_keeps_incomplete_marker() {
    let (fixture, output, summary, files) = exported_fixture("finalize-publish-then-error");
    prepare_pre_manifest_state(&output, &summary.run_id);
    let failure = super::super::export::finalize_export_with_operations(
        &fixture.project,
        &output,
        &summary.run_id,
        &summary,
        &files,
        |path, bytes| {
            fs::write(path, bytes).map_err(|e| ProjectError::io(path, e))?;
            Err(error(
                "COMPILE_EXPORT_INTEGRITY",
                "injected error after manifest publish",
            ))
        },
    )
    .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    let complete: Value =
        serde_json::from_slice(&fs::read(output.join("export-manifest.json")).unwrap()).unwrap();
    assert_eq!(complete["status"], "complete");
    let marker: Value =
        serde_json::from_slice(&fs::read(output.join("compile-export.incomplete.json")).unwrap())
            .unwrap();
    assert_eq!(marker["status"], "incomplete");
}

#[test]
fn finalize_publishes_complete_and_keeps_incomplete_until_directory_publish() {
    let (fixture, output, summary, files) = exported_fixture("finalize-publish-state");
    prepare_pre_manifest_state(&output, &summary.run_id);
    let marker = output.join("compile-export.incomplete.json");
    super::super::export::finalize_export_with_operations(
        &fixture.project,
        &output,
        &summary.run_id,
        &summary,
        &files,
        |path, bytes| {
            assert!(
                marker.is_file(),
                "incomplete marker must exist during publish"
            );
            assert!(
                !output.join("export-manifest.json").exists(),
                "complete manifest must not exist before publish"
            );
            fs::write(path, bytes).map_err(|e| ProjectError::io(path, e))
        },
    )
    .unwrap();
    assert!(output.join("export-manifest.json").is_file());
    assert!(marker.is_file());
    let complete: Value =
        serde_json::from_slice(&fs::read(output.join("export-manifest.json")).unwrap()).unwrap();
    assert_eq!(complete["status"], "complete");
    let marker_value: Value = serde_json::from_slice(&fs::read(&marker).unwrap()).unwrap();
    assert_eq!(marker_value["status"], "incomplete");
    super::super::export::validate_publish_bundle(
        Some(&fixture.project),
        &output,
        &summary.run_id,
        &summary,
        &files,
    )
    .unwrap();
}

#[test]
fn finalize_revalidates_tree_after_complete_manifest_publish() {
    let (fixture, output, summary, files) = exported_fixture("finalize-post-publish-tree");
    prepare_pre_manifest_state(&output, &summary.run_id);
    let extra = output.join(".noetome-index/review-undeclared.ndjson");
    let failure = super::super::export::finalize_export_with_operations(
        &fixture.project,
        &output,
        &summary.run_id,
        &summary,
        &files,
        |path, bytes| {
            fs::write(path, bytes).map_err(|e| ProjectError::io(path, e))?;
            fs::write(&extra, b"{}\n").map_err(|e| ProjectError::io(&extra, e))
        },
    )
    .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    let complete: Value =
        serde_json::from_slice(&fs::read(output.join("export-manifest.json")).unwrap()).unwrap();
    assert_eq!(complete["status"], "complete");
    let marker: Value =
        serde_json::from_slice(&fs::read(output.join("compile-export.incomplete.json")).unwrap())
            .unwrap();
    assert_eq!(marker["status"], "incomplete");
    assert_eq!(marker["error_code"], "COMPILE_EXPORT_INTEGRITY");
    assert!(extra.is_file());
}

#[test]
fn finalize_revalidates_declared_fingerprint_after_complete_manifest_publish() {
    let (fixture, output, summary, files) = exported_fixture("finalize-post-publish-tamper");
    prepare_pre_manifest_state(&output, &summary.run_id);
    let note = output.join("学习笔记.md");
    let failure = super::super::export::finalize_export_with_operations(
        &fixture.project,
        &output,
        &summary.run_id,
        &summary,
        &files,
        |path, bytes| {
            fs::write(path, bytes).map_err(|e| ProjectError::io(path, e))?;
            let mut changed = fs::read(&note).map_err(|e| ProjectError::io(&note, e))?;
            changed.extend_from_slice("\nforged after validation\n".as_bytes());
            fs::write(&note, changed).map_err(|e| ProjectError::io(&note, e))
        },
    )
    .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    let complete: Value =
        serde_json::from_slice(&fs::read(output.join("export-manifest.json")).unwrap()).unwrap();
    assert_eq!(complete["status"], "complete");
    let marker: Value =
        serde_json::from_slice(&fs::read(output.join("compile-export.incomplete.json")).unwrap())
            .unwrap();
    assert_eq!(marker["status"], "incomplete");
    assert_eq!(marker["error_code"], "COMPILE_EXPORT_INTEGRITY");
    assert!(
        fs::read_to_string(&note)
            .unwrap()
            .ends_with("forged after validation\n")
    );
}

#[test]
fn finalize_success_leaves_publish_state_for_directory_publish() {
    let (fixture, output, summary, files) = exported_fixture("finalize-success");
    prepare_pre_manifest_state(&output, &summary.run_id);
    super::super::export::finalize_export(
        &fixture.project,
        &output,
        &summary.run_id,
        &summary,
        &files,
    )
    .unwrap();
    assert!(output.join("export-manifest.json").is_file());
    assert!(output.join("compile-export.incomplete.json").is_file());
    super::super::export::validate_publish_bundle(
        Some(&fixture.project),
        &output,
        &summary.run_id,
        &summary,
        &files,
    )
    .unwrap();
}

#[test]
fn finalize_pre_manifest_tamper_is_rejected_without_publish() {
    let (fixture, output, summary, files) = exported_fixture("finalize-pre-tamper");
    prepare_pre_manifest_state(&output, &summary.run_id);
    let note = output.join("学习笔记.md");
    let mut changed = fs::read(&note).unwrap();
    changed.extend_from_slice(b"tampered");
    fs::write(&note, changed).unwrap();
    let failure = super::super::export::finalize_export(
        &fixture.project,
        &output,
        &summary.run_id,
        &summary,
        &files,
    )
    .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(!output.join("export-manifest.json").exists());
    assert!(output.join("compile-export.incomplete.json").is_file());
}

#[test]
fn failed_staging_records_incomplete_without_destination() {
    let parent = TempDir::new();
    let staging = parent.path().join(".noetome-export-staging-failure");
    fs::create_dir(&staging).unwrap();
    fs::write(
        staging.join("compile-export.incomplete.json"),
        serde_json::to_vec(&json!({
            "schema_version": 1,
            "run_id": "run-failure",
            "status": "incomplete"
        }))
        .unwrap(),
    )
    .unwrap();
    let destination = parent.path().join("failure-output");
    let identity = super::super::export::directory_identity(&staging).unwrap();
    let failure = super::super::export::record_failed_staging(
        &staging,
        "run-failure",
        error("COMPILE_EXPORT_INTEGRITY", "injected staging failure"),
        Some(identity),
    );
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(
        failure
            .to_string()
            .contains(".noetome-export-staging-failure")
    );
    assert!(staging.is_dir());
    assert!(!destination.exists());
    assert!(!staging.join("export-manifest.json").exists());
    let marker: Value =
        serde_json::from_slice(&fs::read(staging.join("compile-export.incomplete.json")).unwrap())
            .unwrap();
    assert_eq!(marker["status"], "incomplete");
    assert_eq!(marker["error_code"], "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn staging_failure_keeps_concurrent_destination_untouched() {
    let parent = TempDir::new();
    let staging = parent.path().join(".noetome-export-staging-concurrent");
    fs::create_dir(&staging).unwrap();
    fs::write(
        staging.join("compile-export.incomplete.json"),
        serde_json::to_vec(&json!({
            "schema_version": 1,
            "run_id": "run-concurrent",
            "status": "incomplete"
        }))
        .unwrap(),
    )
    .unwrap();
    let destination = parent.path().join("concurrent-output");
    fs::create_dir(&destination).unwrap();
    fs::write(destination.join("sentinel.txt"), b"owned by another export").unwrap();
    let identity = super::super::export::directory_identity(&staging).unwrap();
    let failure = super::super::export::record_failed_staging(
        &staging,
        "run-concurrent",
        error("COMPILE_EXPORT_INTEGRITY", "injected"),
        Some(identity),
    );
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(
        failure
            .to_string()
            .contains(".noetome-export-staging-concurrent")
    );
    assert_eq!(
        fs::read(destination.join("sentinel.txt")).unwrap(),
        b"owned by another export"
    );
    assert!(staging.join("compile-export.incomplete.json").is_file());
}

#[test]
fn publish_directory_noreplace_rejects_existing_empty_destination() {
    let parent = TempDir::new();
    let staging = parent.path().join("staging-source");
    let destination = parent.path().join("concurrent-empty");
    fs::create_dir(&staging).unwrap();
    fs::write(staging.join("sentinel.txt"), b"staged bytes").unwrap();
    fs::create_dir(&destination).unwrap();
    super::super::export::publish_directory_noreplace(&staging, &destination).unwrap_err();
    assert!(staging.join("sentinel.txt").is_file());
    assert!(destination.is_dir());
    assert_eq!(fs::read_dir(&destination).unwrap().count(), 0);
}

#[test]
fn record_failed_staging_without_identity_refuses_marker() {
    let parent = TempDir::new();
    let staging = parent.path().join(".noetome-export-staging-no-identity");
    fs::create_dir(&staging).unwrap();
    let failure = super::super::export::record_failed_staging(
        &staging,
        "run-no-identity",
        error("COMPILE_EXPORT_INTEGRITY", "injected"),
        None,
    );
    assert_eq!(failure.code(), "COMPILE_EXPORT_PATH");
    assert!(failure.to_string().contains("身份未经验证"));
    assert!(staging.is_dir());
    assert!(!staging.join("compile-export.incomplete.json").exists());
    assert!(!staging.join("export-manifest.json").exists());
}

#[test]
fn directory_identity_detects_replacement() {
    let first = TempDir::new();
    let second = TempDir::new();
    let identity = super::super::export::directory_identity(first.path()).unwrap();
    super::super::export::verify_directory_identity_data(first.path(), identity).unwrap();
    let failure =
        super::super::export::verify_directory_identity_data(second.path(), identity).unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(failure.to_string().contains("被替换"));
}

#[cfg(unix)]
#[test]
fn publish_directory_noreplace_rejects_symlink_source() {
    use std::os::unix::fs::symlink;
    let parent = TempDir::new();
    let real = parent.path().join("real-source");
    fs::create_dir(&real).unwrap();
    fs::write(real.join("sentinel.txt"), b"real bytes").unwrap();
    let staging = parent.path().join("symlink-source");
    symlink(&real, &staging).unwrap();
    let destination = parent.path().join("symlink-destination");
    let failure =
        super::super::export::publish_directory_noreplace(&staging, &destination).unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(failure.to_string().contains("真实目录"));
    assert!(staging.symlink_metadata().unwrap().file_type().is_symlink());
    assert!(!destination.exists());
    assert_eq!(fs::read(real.join("sentinel.txt")).unwrap(), b"real bytes");
}

#[test]
fn export_publish_race_leaves_complete_and_incomplete_staging() {
    let (fixture, store, run) = committed_fixture("export-publish-race");
    drop(store);
    let destination = fixture._temp.path().join("publish-race-output");
    let parent = destination.parent().unwrap().to_path_buf();
    let destination_for_thread = destination.clone();
    let watcher = std::thread::spawn(move || {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while std::time::Instant::now() < deadline {
            if let Ok(entries) = fs::read_dir(&parent) {
                for entry in entries.flatten() {
                    if entry
                        .file_name()
                        .to_string_lossy()
                        .starts_with(".noetome-export-staging-")
                    {
                        let staging = entry.path();
                        fs::create_dir(&destination_for_thread).unwrap();
                        return staging;
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        panic!("export staging directory never appeared");
    });
    let failure = super::super::export(&fixture.project, &run, &destination).unwrap_err();
    let staging = watcher.join().unwrap();
    assert!(
        failure.to_string().contains(".noetome-export-staging-"),
        "failure must name the retained staging directory: {failure}"
    );
    assert!(destination.is_dir());
    assert_eq!(fs::read_dir(&destination).unwrap().count(), 0);
    assert!(staging.is_dir());
    let complete: Value =
        serde_json::from_slice(&fs::read(staging.join("export-manifest.json")).unwrap()).unwrap();
    assert_eq!(complete["status"], "complete");
    let marker: Value =
        serde_json::from_slice(&fs::read(staging.join("compile-export.incomplete.json")).unwrap())
            .unwrap();
    assert_eq!(marker["status"], "incomplete");
    assert_eq!(marker["error_code"], "COMPILE_EXPORT_PATH");
}

#[test]
fn failed_staging_identity_does_not_lock_directory() {
    let parent = TempDir::new();
    let staging = parent.path().join(".noetome-export-staging-handle");
    fs::create_dir(&staging).unwrap();
    fs::write(
        staging.join("compile-export.incomplete.json"),
        serde_json::to_vec(&json!({
            "schema_version": 1,
            "run_id": "run-handle",
            "status": "incomplete"
        }))
        .unwrap(),
    )
    .unwrap();
    let destination = parent.path().join("handle-output");
    let identity = super::super::export::directory_identity(&staging).unwrap();
    let failure = super::super::export::record_failed_staging(
        &staging,
        "run-handle",
        error("COMPILE_EXPORT_INTEGRITY", "injected"),
        Some(identity),
    );
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(staging.is_dir());
    assert!(!destination.exists());
    let renamed = parent.path().join(".noetome-export-staging-handle-reused");
    fs::rename(&staging, &renamed).unwrap();
    assert!(renamed.join("compile-export.incomplete.json").is_file());
}

#[test]
fn pre_manifest_state_requires_incomplete_marker() {
    let (_fixture, output, summary, files) = exported_fixture("pre-manifest-missing-marker");
    prepare_pre_manifest_state(&output, &summary.run_id);
    fs::remove_file(output.join("compile-export.incomplete.json")).unwrap();
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_rejects_extra_declared_note_file() {
    let (_fixture, output, summary, _files) = exported_fixture("canonical-extra-note");
    let files = add_artifact_and_report(&output, "知识/forged.md", b"# forged\n");
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_rejects_missing_required_scope_note() {
    let (_fixture, output, summary, _files) = exported_fixture("canonical-missing-scope-note");
    remove_artifact_and_report(&output, "处理范围.md");
    let failure = super::super::export::validate_export_bundle(
        &output,
        &summary.run_id,
        &summary,
        &manifest_files(&output),
    )
    .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_rejects_missing_notes_index() {
    let (_fixture, output, summary, _files) = exported_fixture("canonical-missing-notes");
    remove_artifact_and_report(&output, ".noetome-index/notes.ndjson");
    let failure = super::super::export::validate_export_bundle(
        &output,
        &summary.run_id,
        &summary,
        &manifest_files(&output),
    )
    .unwrap_err();
    assert!(matches!(
        failure.code(),
        "COMPILE_EXPORT_INTEGRITY" | "PROJECT_IO_ERROR"
    ));
}

#[test]
fn bundle_rejects_empty_scope_note() {
    let (_fixture, output, summary, _files) = exported_fixture("scope-note-empty");
    let files = rewrite_artifact_and_report(&output, "处理范围.md", b"");
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(failure.to_string().contains("处理范围"));
}

#[test]
fn bundle_rejects_truncated_scope_note() {
    let (_fixture, output, summary, _files) = exported_fixture("scope-note-truncated");
    let mut text = fs::read_to_string(output.join("处理范围.md")).unwrap();
    text.truncate(text.find("\n\n").unwrap_or(1));
    let files = rewrite_artifact_and_report(&output, "处理范围.md", text.as_bytes());
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_rejects_scope_note_number_tamper() {
    let (_fixture, output, summary, _files) = exported_fixture("scope-note-tamper");
    let text = fs::read_to_string(output.join("处理范围.md"))
        .unwrap()
        .replacen("原书共 1 个物理页", "原书共 9 个物理页", 1);
    let files = rewrite_artifact_and_report(&output, "处理范围.md", text.as_bytes());
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn precise_bundle_rejects_empty_source_locations() {
    let (_fixture, output, summary, _files) =
        precise_exported_fixture("precise-locations-empty", "needs_review");
    let files = rewrite_artifact_and_report(&output, ".noetome-index/source-locations.ndjson", b"");
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn precise_bundle_rejects_duplicate_source_location_page() {
    let (_fixture, output, summary, _files) =
        precise_exported_fixture("precise-locations-duplicate", "needs_review");
    let rows = index_lines(&output, "source-locations");
    let mut duplicated = rows.clone();
    duplicated.push(rows[0].clone());
    let files = rewrite_artifact_and_report(
        &output,
        ".noetome-index/source-locations.ndjson",
        &ndjson_bytes(&duplicated),
    );
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(failure.to_string().contains("重复"));
}

#[test]
fn bundle_rejects_noncanonical_concept_identity() {
    let (_fixture, output, summary, _files) = exported_fixture("concept-noncanonical");
    let mut rows = index_lines(&output, "concepts");
    assert!(!rows.is_empty());
    rows[0]["concept_id"] = json!("a/b");
    let files = rewrite_artifact_and_report(
        &output,
        ".noetome-index/concepts.ndjson",
        &ndjson_bytes(&rows),
    );
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(failure.to_string().contains("规范UUID"));
}

#[test]
fn precise_bundle_rejects_source_issues_mismatch_with_pages() {
    let (_fixture, output, summary, _files) =
        region_exported_fixture("precise-locations-issues-mismatch");
    let mut rows = index_lines(&output, "source-locations");
    assert!(!rows.is_empty());
    let source_issues = rows[0]["source_issues"].as_array_mut().unwrap();
    assert!(!source_issues.is_empty());
    source_issues[0]["code"] = json!("TAMPERED");
    let files = rewrite_artifact_and_report(
        &output,
        ".noetome-index/source-locations.ndjson",
        &ndjson_bytes(&rows),
    );
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(failure.to_string().contains("来源问题与页面索引不一致"));
}

#[test]
fn precise_bundle_rejects_extra_source_location_page() {
    let (_fixture, output, summary, _files) =
        precise_exported_fixture("precise-locations-extra", "needs_review");
    let mut rows = index_lines(&output, "source-locations");
    rows[0]["page_number"] = json!(2);
    let files = rewrite_artifact_and_report(
        &output,
        ".noetome-index/source-locations.ndjson",
        &ndjson_bytes(&rows),
    );
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn precise_bundle_rejects_source_location_field_mismatch() {
    let (_fixture, output, summary, _files) =
        precise_exported_fixture("precise-locations-field", "needs_review");
    let mut rows = index_lines(&output, "source-locations");
    rows[0]["units_pending"] = json!(rows[0]["units_pending"].as_u64().unwrap() + 1);
    let files = rewrite_artifact_and_report(
        &output,
        ".noetome-index/source-locations.ndjson",
        &ndjson_bytes(&rows),
    );
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(failure.to_string().contains("计数"));
}

#[test]
fn precise_bundle_rejects_unknown_page_source_issue_reference() {
    let (_fixture, output, summary, _files) =
        precise_exported_fixture("precise-locations-issue-ref", "needs_review");
    let mut rows = index_lines(&output, "pages");
    rows[0]["source_issues"] = json!([{"issue_id": "missing-issue", "code": "AUTHORED"}]);
    let files =
        rewrite_artifact_and_report(&output, ".noetome-index/pages.ndjson", &ndjson_bytes(&rows));
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(failure.to_string().contains("未知事项"));
}

#[test]
fn bundle_rejects_source_locations_for_legacy_export() {
    let (_fixture, output, summary, _files) = exported_fixture("legacy-locations-present");
    let files = add_artifact_and_report(
        &output,
        ".noetome-index/source-locations.ndjson",
        b"{\"schema_version\":1}\n",
    );
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_rejects_invalid_page_status() {
    let (_fixture, output, summary, _files) = exported_fixture("page-status-invalid");
    let mut rows = index_lines(&output, "pages");
    rows[0]["status"] = json!("mystery");
    let files =
        rewrite_artifact_and_report(&output, ".noetome-index/pages.ndjson", &ndjson_bytes(&rows));
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(failure.to_string().contains("状态"));
}

#[test]
fn bundle_rejects_page_aggregate_mismatch() {
    let (_fixture, output, summary, _files) = exported_fixture("page-aggregate-mismatch");
    let mut rows = index_lines(&output, "pages");
    rows[0]["in_scope"] = json!(false);
    let files =
        rewrite_artifact_and_report(&output, ".noetome-index/pages.ndjson", &ndjson_bytes(&rows));
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_rejects_page_unit_aggregate_mismatch() {
    let (_fixture, output, summary, _files) = exported_fixture("page-unit-aggregate-mismatch");
    let mut rows = index_lines(&output, "pages");
    rows[0]["units_total"] = json!(0);
    rows[0]["units_confirmed"] = json!(0);
    rows[0]["units_failed"] = json!(0);
    let files =
        rewrite_artifact_and_report(&output, ".noetome-index/pages.ndjson", &ndjson_bytes(&rows));
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(failure.to_string().contains("汇总"), "{failure}");
}

#[test]
fn bundle_rejects_page_compile_issue_reference() {
    let (_fixture, output, summary, _files) = exported_fixture("page-issue-reference");
    let mut rows = index_lines(&output, "pages");
    rows[0]["compile_issues"] = json!([{"issue_id": "missing-issue", "cut_byte": 0}]);
    let files =
        rewrite_artifact_and_report(&output, ".noetome-index/pages.ndjson", &ndjson_bytes(&rows));
    let failure =
        super::super::export::validate_export_bundle(&output, &summary.run_id, &summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
}

#[test]
fn bundle_rejects_page_source_issue_not_in_saved_page() {
    let (fixture, output, summary, _files) = exported_fixture("page-source-issue-truth");
    let mut rows = index_lines(&output, "pages");
    rows[0]["source_issues"] = json!([{"code":"FORGED","message":"伪造的页级问题。"}]);
    assert_integrity_failure_with_project(
        &fixture,
        &output,
        &summary,
        ".noetome-index/pages.ndjson",
        &rows,
        "页面来源问题与保存页不一致",
    );
}

#[test]
fn bundle_rejects_page_source_issue_removed_from_index() {
    let (fixture, output, summary, _files) = region_exported_fixture("page-source-issue-removed");
    let mut rows = index_lines(&output, "pages");
    assert!(!rows[0]["source_issues"].as_array().unwrap().is_empty());
    rows[0]["source_issues"] = json!([]);
    assert_integrity_failure_with_project(
        &fixture,
        &output,
        &summary,
        ".noetome-index/pages.ndjson",
        &rows,
        "页面来源问题与保存页不一致",
    );
}

#[test]
fn bundle_rejects_forged_compile_issue_fields() {
    let (_fixture, output, summary, _files) = exported_fixture("compile-issue-shape");
    let mut rows = index_lines(&output, "pages");
    let source_id = rows[0]["source_id"].clone();
    let page_number = rows[0]["page_number"].clone();
    let page_sha = rows[0]["page_sha256"].clone();
    rows[0]["compile_issues"] = json!([{
        "code": FRAGMENT_BOUNDARY_CODE,
        "message": "伪造编译问题。",
        "source_id": source_id,
        "page_number": page_number,
        "page_sha256": page_sha,
        "cut_byte": 1,
        "forged": true
    }]);
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/pages.ndjson",
        &rows,
        "页面编译问题包含未知字段",
    );
}

fn region_exported_fixture(name: &str) -> (Fixture, PathBuf, RunSummary, Vec<Value>) {
    let mut fixture = Fixture::new(&[("Authored region page.", "needs_review")]);
    fixture.config.request_strategy_version = Some(PRECISE_REQUEST_STRATEGY);
    let source_id = fixture.scope.source_id.clone();
    let geometry = json!({"coordinate_space":"pdf-display-pt","crop_box":[0,0,792,612]});
    let image = json!({"ordinal":0,"kind":"image","text":"","bbox":[10,20,200,100],"assets":[]});
    let text_region = json!({"ordinal":1,"kind":"text","text":"","bbox":[20,110,310,130]});
    let equation = json!({"ordinal":2,"region_id":"saved-equation-2","kind":"equation",
        "text":"","bbox":[25,140,380,190],"bbox_scope":"region","assets":[]});
    let vector_rule =
        json!({"ordinal":3,"kind":"vector","text":"","bbox":[10,300,200,300],"assets":[]});
    let source_issues = json!([{"code":"REGION-REVIEW","message":"Authored region review."}]);
    let page = json!({"schema_version":1,"source_id":source_id,"page_number":1,
        "status":"needs_review","text":"Authored region page.","width_pt":612,"height_pt":792,
        "rotation":0,"geometry":geometry,"regions":[image,text_region,equation,vector_rule],
        "issues":source_issues.clone()});
    let raw = encoded(&page).unwrap();
    let page_sha = sha256(raw.as_bytes());
    let corpus_db =
        Connection::open(fixture.project.join(".noetome-corpus/corpus.sqlite")).unwrap();
    assert_eq!(
        corpus_db
            .execute(
                "UPDATE pages SET page_json=?1,page_sha256=?2 WHERE source_id=?3 AND page_number=1",
                params![raw, page_sha, source_id],
            )
            .unwrap(),
        1
    );
    drop(corpus_db);
    fixture.pages[0].2 = page_sha;
    drop(fixture.authority());
    let (store, run) = fixture.run();
    store
        .save_page(
            &run,
            &fixture.scope,
            1,
            &fixture.pages[0].2,
            "needs_review",
            vec![],
            source_issues.as_array().unwrap().clone(),
        )
        .unwrap();
    drop(store);
    let output = fixture._temp.path().join(name);
    let report = super::super::export(&fixture.project, &run, &output).unwrap();
    let summary: RunSummary = serde_json::from_value(report["summary"].clone()).unwrap();
    let files = manifest_files(&output);
    (fixture, output, summary, files)
}

fn region_rows(output: &Path) -> Vec<Value> {
    let rows = index_lines(output, "source-locations");
    assert!(!rows.is_empty());
    assert!(!rows[0]["regions"].as_array().unwrap().is_empty());
    rows
}

fn assert_integrity_failure(
    output: &Path,
    summary: &RunSummary,
    relative: &str,
    rows: &[Value],
    needle: &str,
) {
    let files = rewrite_artifact_and_report(output, relative, &ndjson_bytes(rows));
    let failure =
        super::super::export::validate_export_bundle(output, &summary.run_id, summary, &files)
            .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(failure.to_string().contains(needle), "{failure}");
}

#[test]
fn bundle_rejects_atom_without_evidence_links() {
    let (_fixture, output, summary, _files) = exported_fixture("atom-no-links");
    let mut rows = index_lines(&output, "atoms");
    rows[0].as_object_mut().unwrap().remove("evidence_links");
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/atoms.ndjson",
        &rows,
        "evidence_links",
    );
}

#[test]
fn bundle_rejects_atom_with_empty_evidence_links() {
    let (_fixture, output, summary, _files) = exported_fixture("atom-empty-links");
    let mut rows = index_lines(&output, "atoms");
    rows[0]["evidence_links"] = json!([]);
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/atoms.ndjson",
        &rows,
        "缺少支持证据",
    );
}

#[test]
fn bundle_rejects_atom_without_supporting_evidence() {
    let (_fixture, output, summary, _files) = exported_fixture("atom-no-support");
    let mut rows = index_lines(&output, "atoms");
    rows[0]["evidence_links"][0]["relation"] = json!("qualifies");
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/atoms.ndjson",
        &rows,
        "缺少支持证据",
    );
}

#[test]
fn bundle_rejects_atom_with_unknown_evidence() {
    let (_fixture, output, summary, _files) = exported_fixture("atom-unknown-evidence");
    let mut rows = index_lines(&output, "atoms");
    rows[0]["evidence_links"][0]["evidence_id"] = json!(Uuid::new_v4().to_string());
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/atoms.ndjson",
        &rows,
        "未知证据",
    );
}

#[test]
fn bundle_rejects_atom_with_forged_evidence_relation() {
    let (_fixture, output, summary, _files) = exported_fixture("atom-forged-relation");
    let mut rows = index_lines(&output, "atoms");
    rows[0]["evidence_links"][0]["relation"] = json!("causes");
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/atoms.ndjson",
        &rows,
        "证据关系无效",
    );
}

#[test]
fn bundle_rejects_note_block_without_evidence_links() {
    let (_fixture, output, summary, _files) = exported_fixture("note-block-no-links");
    let mut rows = index_lines(&output, "note-blocks");
    rows[0].as_object_mut().unwrap().remove("evidence_links");
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/note-blocks.ndjson",
        &rows,
        "evidence_links",
    );
}

#[test]
fn bundle_rejects_note_block_relation_mismatch() {
    let (_fixture, output, summary, _files) = exported_fixture("note-block-relation");
    let mut rows = index_lines(&output, "note-blocks");
    rows[0]["evidence_links"][0]["relation"] = json!("qualifies");
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/note-blocks.ndjson",
        &rows,
        "证据链接与原子",
    );
}

#[test]
fn bundle_rejects_note_block_with_extra_evidence_link() {
    let (_fixture, output, summary, _files) = exported_fixture("note-block-extra-link");
    let mut rows = index_lines(&output, "note-blocks");
    let link = rows[0]["evidence_links"][0].clone();
    rows[0]["evidence_links"].as_array_mut().unwrap().push(link);
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/note-blocks.ndjson",
        &rows,
        "证据链接与原子",
    );
}

#[test]
fn bundle_rejects_evidence_page_out_of_range() {
    let (_fixture, output, summary, _files) = exported_fixture("evidence-page-range");
    let mut rows = index_lines(&output, "evidence");
    rows[0]["page_number"] = json!(2);
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/evidence.ndjson",
        &rows,
        "页码超出物理范围",
    );
}

#[test]
fn bundle_rejects_evidence_page_sha_mismatch() {
    let (_fixture, output, summary, _files) = exported_fixture("evidence-page-sha");
    let mut rows = index_lines(&output, "evidence");
    rows[0]["page_sha256"] = json!(sha256(b"forged page"));
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/evidence.ndjson",
        &rows,
        "页面摘要",
    );
}

#[test]
fn bundle_rejects_evidence_source_sha_mismatch() {
    let (_fixture, output, summary, _files) = exported_fixture("evidence-source-sha");
    let mut rows = index_lines(&output, "evidence");
    rows[0]["source_sha256"] = json!(sha256(b"forged source"));
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/evidence.ndjson",
        &rows,
        "来源摘要",
    );
}

#[test]
fn bundle_rejects_evidence_unknown_unit() {
    let (_fixture, output, summary, _files) = exported_fixture("evidence-unit");
    let mut rows = index_lines(&output, "evidence");
    rows[0]["unit_id"] = json!(Uuid::new_v4().to_string());
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/evidence.ndjson",
        &rows,
        "未知单元",
    );
}

#[test]
fn bundle_rejects_evidence_offset_outside_unit() {
    let (_fixture, output, summary, _files) = exported_fixture("evidence-offset");
    let mut rows = index_lines(&output, "evidence");
    let end = rows[0]["end_byte"].as_u64().unwrap();
    rows[0]["end_byte"] = json!(end + 1);
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/evidence.ndjson",
        &rows,
        "超出单元",
    );
}

#[test]
fn bundle_rejects_evidence_quote_tamper() {
    let (_fixture, output, summary, _files) = exported_fixture("evidence-quote");
    let mut rows = index_lines(&output, "evidence");
    let quote = rows[0]["quote"].as_str().unwrap().to_string();
    let mut chars = quote.chars();
    let first = chars.next().unwrap();
    rows[0]["quote"] = json!(format!("X{}", chars.as_str()));
    assert_ne!(first, 'X');
    assert_eq!(quote.len(), rows[0]["quote"].as_str().unwrap().len());
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/evidence.ndjson",
        &rows,
        "引文摘要",
    );
}

#[test]
fn bundle_rejects_evidence_quote_length_mismatch() {
    let (_fixture, output, summary, _files) = exported_fixture("evidence-quote-length");
    let mut rows = index_lines(&output, "evidence");
    let quote = rows[0]["quote"].as_str().unwrap().to_string();
    rows[0]["quote"] = json!(format!("{quote}x"));
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/evidence.ndjson",
        &rows,
        "字节长度",
    );
}

#[test]
fn bundle_rejects_evidence_excerpt_sha_tamper() {
    let (_fixture, output, summary, _files) = exported_fixture("evidence-excerpt");
    let mut rows = index_lines(&output, "evidence");
    rows[0]["excerpt_sha256"] = json!(sha256(b"forged excerpt"));
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/evidence.ndjson",
        &rows,
        "引文摘要",
    );
}

#[test]
fn precise_bundle_rejects_out_of_page_region_bbox() {
    let (_fixture, output, summary, _files) = region_exported_fixture("region-bbox-outside");
    let mut rows = region_rows(&output);
    rows[0]["regions"][0]["bbox"] = json!([10, 20, 700, 100]);
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/source-locations.ndjson",
        &rows,
        "超出页面",
    );
}

#[test]
fn precise_bundle_rejects_negative_region_bbox() {
    let (_fixture, output, summary, _files) = region_exported_fixture("region-bbox-negative");
    let mut rows = region_rows(&output);
    rows[0]["regions"][0]["bbox"] = json!([200, 100, 100, 50]);
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/source-locations.ndjson",
        &rows,
        "面积必须为正",
    );
}

#[test]
fn precise_bundle_rejects_duplicate_region_ordinal() {
    let (_fixture, output, summary, _files) = region_exported_fixture("region-ordinal");
    let mut rows = region_rows(&output);
    let ordinal = rows[0]["regions"][0]["ordinal"].clone();
    rows[0]["regions"][1]["ordinal"] = ordinal;
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/source-locations.ndjson",
        &rows,
        "序号重复",
    );
}

#[test]
fn precise_bundle_rejects_duplicate_region_identity() {
    let (_fixture, output, summary, _files) = region_exported_fixture("region-identity");
    let mut rows = region_rows(&output);
    let region_id = rows[0]["regions"][0]["region_id"].clone();
    rows[0]["regions"][1]["region_id"] = region_id;
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/source-locations.ndjson",
        &rows,
        "标识重复",
    );
}

#[test]
fn precise_bundle_rejects_localization_count_mismatch() {
    let (_fixture, output, summary, _files) = region_exported_fixture("region-localization");
    let mut rows = region_rows(&output);
    rows[0]["localization"] = json!("page_only");
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/source-locations.ndjson",
        &rows,
        "精度标记",
    );
}

#[test]
fn precise_bundle_rejects_invalid_page_geometry() {
    let (_fixture, output, summary, _files) = region_exported_fixture("region-geometry");
    let mut rows = region_rows(&output);
    rows[0]["geometry"]["width_pt"] = json!(-1);
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/source-locations.ndjson",
        &rows,
        "width_pt",
    );
}

#[test]
fn precise_bundle_rejects_invalid_nested_geometry() {
    let (_fixture, output, summary, _files) = region_exported_fixture("region-nested-geometry");
    let mut rows = region_rows(&output);
    rows[0]["geometry"]["geometry"]["height_pt"] = json!(0);
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/source-locations.ndjson",
        &rows,
        "坐标系字段",
    );
}

fn assert_integrity_failure_with_project(
    fixture: &Fixture,
    output: &Path,
    summary: &RunSummary,
    relative: &str,
    rows: &[Value],
    needle: &str,
) {
    let files = rewrite_artifact_and_report(output, relative, &ndjson_bytes(rows));
    let failure = super::super::export::validate_export_bundle_with_project(
        Some(&fixture.project),
        output,
        &summary.run_id,
        summary,
        &files,
    )
    .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(failure.to_string().contains(needle), "{failure}");
}

#[test]
fn bundle_rejects_atom_concepts_not_backed_by_database() {
    let (fixture, output, summary, files) = exported_fixture("atom-concept-db");
    let database = fixture.project.join(".noetome-compile/compile.sqlite");
    let connection = rusqlite::Connection::open(&database).unwrap();
    let removed = connection.execute("DELETE FROM atom_concepts", []).unwrap();
    assert!(removed > 0, "fixture must record atom concept links");
    drop(connection);
    let failure = super::super::export::validate_export_bundle_with_project(
        Some(&fixture.project),
        &output,
        &summary.run_id,
        &summary,
        &files,
    )
    .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(
        failure.to_string().contains("原子概念关联与编译库不一致"),
        "{failure}"
    );
}

#[test]
fn read_snapshot_reports_stale_running_as_interrupted_under_lease() {
    let fixture = Fixture::new(&[("Diffusion text.", "text_ready")]);
    let (store, run) = fixture.run();
    let _unit = fixture.prepare_all(&store, &run).remove(0);
    store.set_status(&run, "running", "extract").unwrap();
    let lease = store.lease(&run).unwrap();
    let snapshot = store.read_snapshot().unwrap();
    assert_eq!(
        snapshot.summary_with_lease(&run).unwrap().status,
        "interrupted"
    );
    // Without the lease flag the probe opens the worker lock itself and sees
    // the live lease as an active compiler, so the raw status stays running.
    assert_eq!(snapshot.summary(&run).unwrap().status, "running");
    drop(snapshot);
    drop(lease);
}

#[test]
fn bundle_rejects_evidence_quote_forged_with_matching_digest() {
    let (fixture, output, summary, _files) = exported_fixture("evidence-quote-truth");
    let mut rows = index_lines(&output, "evidence");
    let quote = rows[0]["quote"].as_str().unwrap().to_string();
    let mut bytes = quote.as_bytes().to_vec();
    let index = bytes
        .iter()
        .position(u8::is_ascii_alphabetic)
        .expect("fixture evidence quote must contain an ASCII letter");
    bytes[index] = if bytes[index] == b'A' { b'B' } else { b'A' };
    let forged = String::from_utf8(bytes).unwrap();
    assert_ne!(forged, quote);
    rows[0]["quote"] = json!(forged);
    rows[0]["excerpt_sha256"] = json!(sha256(forged.as_bytes()));
    assert_integrity_failure_with_project(
        &fixture,
        &output,
        &summary,
        ".noetome-index/evidence.ndjson",
        &rows,
        "证据引文与保存页原文不一致",
    );
}

#[test]
fn bundle_rejects_unit_identity_not_bound_to_database() {
    let (fixture, output, summary, _files) = exported_fixture("unit-identity-truth");
    let mut rows = index_lines(&output, "units");
    rows[0]["unit_id"] = json!(Uuid::new_v4().to_string());
    assert_integrity_failure_with_project(
        &fixture,
        &output,
        &summary,
        ".noetome-index/units.ndjson",
        &rows,
        "单元身份不在编译库中",
    );
}

#[test]
fn bundle_rejects_unit_excerpt_digest_without_page_truth() {
    let (fixture, output, summary, _files) = exported_fixture("unit-excerpt-truth");
    let mut rows = index_lines(&output, "units");
    rows[0]["excerpt_sha256"] = json!(sha256(b"forged unit excerpt"));
    assert_integrity_failure_with_project(
        &fixture,
        &output,
        &summary,
        ".noetome-index/units.ndjson",
        &rows,
        "单元摘录摘要与保存页原文不一致",
    );
}

#[test]
fn precise_bundle_rejects_geometry_not_matching_saved_page() {
    let (fixture, output, summary, _files) = region_exported_fixture("region-geometry-truth");
    let mut rows = region_rows(&output);
    rows[0]["geometry"]["width_pt"] = json!(1.0);
    rows[0]["geometry"]["height_pt"] = json!(1.0);
    assert_integrity_failure_with_project(
        &fixture,
        &output,
        &summary,
        ".noetome-index/source-locations.ndjson",
        &rows,
        "来源定位几何信息与保存页不一致",
    );
}

#[test]
fn precise_bundle_rejects_region_not_matching_saved_page() {
    let (fixture, output, summary, _files) = region_exported_fixture("region-truth");
    let mut rows = region_rows(&output);
    rows[0]["regions"][0]["bbox"] = json!([11, 21, 201, 101]);
    assert_integrity_failure_with_project(
        &fixture,
        &output,
        &summary,
        ".noetome-index/source-locations.ndjson",
        &rows,
        "来源定位区域与保存页候选区域不一致",
    );
}

#[test]
fn bundle_rejects_appended_scope_note_claiming_completion() {
    let (fixture, output, summary, _files) = exported_fixture("scope-note-appended");
    let path = output.join("处理范围.md");
    let mut text = fs::read_to_string(&path).unwrap();
    text.push_str("\n全部完成。\n");
    let files = rewrite_artifact_and_report(&output, "处理范围.md", text.as_bytes());
    let failure = super::super::export::validate_export_bundle_with_project(
        Some(&fixture.project),
        &output,
        &summary.run_id,
        &summary,
        &files,
    )
    .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(
        failure
            .to_string()
            .contains("处理范围.md正文与运行摘要不一致")
    );
}

#[test]
fn bundle_rejects_duplicate_atom_evidence_links() {
    let (_fixture, output, summary, _files) = exported_fixture("atom-link-duplicate");
    let mut rows = index_lines(&output, "atoms");
    let duplicate = rows[0]["evidence_links"][0].clone();
    rows[0]["evidence_links"]
        .as_array_mut()
        .unwrap()
        .push(duplicate);
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/atoms.ndjson",
        &rows,
        "原子证据链接重复",
    );
}

#[test]
fn bundle_rejects_page_issue_with_ledger_fields() {
    let (_fixture, output, summary, _files) = region_exported_fixture("page-issue-ledger");
    let mut rows = index_lines(&output, "pages");
    rows[0]["source_issues"][0]["scope"] = json!("page:forged:1:0");
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/pages.ndjson",
        &rows,
        "页级问题包含事项表字段",
    );
}

#[test]
fn precise_bundle_rejects_zero_area_region_bbox() {
    let (_fixture, output, summary, _files) = region_exported_fixture("region-zero-area");
    let mut rows = region_rows(&output);
    rows[0]["regions"][0]["bbox"] = json!([100, 20, 100, 50]);
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/source-locations.ndjson",
        &rows,
        "面积必须为正",
    );
}

#[test]
fn precise_bundle_rejects_empty_region_asset() {
    let (_fixture, output, summary, _files) = region_exported_fixture("region-empty-asset");
    let mut rows = region_rows(&output);
    rows[0]["regions"][0]["assets"] = json!([""]);
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/source-locations.ndjson",
        &rows,
        "资产为空或格式无效",
    );
}

#[test]
fn precise_bundle_rejects_unknown_bbox_scope() {
    let (_fixture, output, summary, _files) = region_exported_fixture("region-bbox-scope");
    let mut rows = region_rows(&output);
    rows[0]["regions"][0]["bbox_scope"] = json!("page");
    assert_integrity_failure(
        &output,
        &summary,
        ".noetome-index/source-locations.ndjson",
        &rows,
        "坐标范围无效",
    );
}

#[path = "chapter_tests.rs"]
mod chapter_tests;
#[path = "reading_export_tests.rs"]
mod reading_export_tests;
#[path = "study_export_tests.rs"]
mod study_export_tests;
