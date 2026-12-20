use super::*;
use crate::study_draft::tests::ready_state_for_vault_tests;

// Public synthetic facts only. Two extraction runs share one source identity.
fn sample() -> State {
    let mut state = ready_state_for_vault_tests();
    let input = &mut state.input;
    for run in ["fake-main", "fake-overlap"] {
        let mut page = String::from("标题🧭\n");
        for item in input.candidates.iter_mut().filter(|row| row.run == run) {
            for proof in &mut item.evidence {
                proof.start = page.len();
                page.push_str(&proof.quote);
                proof.end = page.len();
                page.push_str(" 🦀\n");
            }
        }
        let text_sha = hash(page.as_bytes());
        input.originals.insert((run.to_owned(), 34), page.into());
        let mut pages = vec![json!({"page":34,"sha":hash(b"fake"),"text_sha":text_sha})];
        if run == "fake-main" {
            pages.push(json!({"page":35,"sha":hash(b"missing"),"text_sha":hash(b"")}));
            input.originals.insert((run.into(), 35), "".into());
        }
        input.sources.push(json!({"run":run,"scope":{"display_name":"合成同书","source_sha256":hash(b"source")},"pages":pages}));
    }
    input.attempts.push(json!({"run":"fake-main","page":35,"state":"failed","reason":"合成失败","request":"failed","receipt":null}));
    input.rejected.push(json!({"run":"fake-main","page":35,"reason":"缺原文","request":"missing","atom":{"concept":"缺项"}}));
    state.edition = Some(local::Edition {
        digest: hash(b"local"),
        titles: BTreeMap::from([(1, "主题一".into()), (3, "主题二".into())]),
        confirmed_packets: 1,
        total_packets: 2,
        confirmed_groups: 2,
        held: BTreeSet::new(),
        parallel: BTreeSet::new(),
        missing_pages: vec![35],
    });
    state
}

fn snapshot(state: &State) -> Result<Value> {
    let notes = render(state)?;
    let report = audit::check_notes(state, &notes)?;
    document(state, &notes, report)
}

#[test]
fn multiple_origins_are_preserved_without_promoting_repeats_or_risks() {
    let state = sample();
    let model = snapshot(&state).unwrap();
    let doc = &model["reader"];
    assert_eq!(doc["human_review"], "pending");
    assert_eq!(doc["topics"].as_array().unwrap().len(), 2);
    let blocks = &doc["topics"][0]["groups"][0]["blocks"];
    assert_eq!(blocks[0]["run"], "fake-main");
    assert_eq!(blocks[1]["run"], "fake-overlap");
    assert_eq!(blocks[1]["kind"], "duplicate");
    assert!(blocks[1]["detail"].is_null());
    assert_ne!(blocks[0]["proofs"][0]["id"], blocks[1]["proofs"][0]["id"]);
    assert_eq!(blocks[0]["proofs"][0]["before"], "标题🧭\n");
    assert_eq!(blocks[0]["proofs"][0]["start"], "标题🧭\n".len());
    assert_eq!(doc["topics"][1]["after"], json!([state.stable_id(1)]));
    let second = &doc["topics"][1]["groups"][0]["blocks"];
    assert_eq!(second[0]["conditions"], json!(["在水中"]));
    assert_eq!(second[1]["kind"], "complement");
    assert!(second[1]["detail"].as_str().unwrap().contains("水分子"));
    let coverage = &doc["pages"];
    assert_eq!(coverage[0]["counts"]["body"], 6);
    assert_eq!(coverage[0]["counts"]["risks"].as_array().unwrap().len(), 2);
    assert_eq!(
        coverage[1],
        json!({"page":35,"counts":{"body":0,"risks":[],"failed":1,"rejected":1,"missing_receipts":1}})
    );
    for key in [5, 6] {
        assert!(!doc["topics"].to_string().contains(&state.stable_id(key)));
    }
}

#[test]
fn serialized_snapshot_cannot_authorize_private_context() {
    let mut state = sample();
    let serialized = serde_json::to_vec(&state.input).unwrap();
    assert!(!String::from_utf8_lossy(&serialized).contains("标题🧭"));
    state.input = serde_json::from_slice(&serialized).unwrap();
    assert!(snapshot(&state).is_err());
}

#[test]
fn rejects_changed_page_bytes_wrong_range_and_unsupported_evidence() {
    let mut state = sample();
    let header = ("fake-main".into(), 34);
    let original = state.input.originals[&header].clone();
    state
        .input
        .originals
        .insert(header.clone(), original.replace("标题", "同长").into());
    assert!(snapshot(&state).is_err());
    state.input.originals.insert(header, original);
    let proof = &mut state.input.candidates[0].evidence[0];
    let start = proof.start;
    proof.start = start - 2;
    assert!(block(&state, 1, None).is_err());
    let proof = &mut state.input.candidates[0].evidence[0];
    proof.start = start;
    proof.relation = "qualifies".into();
    assert!(block(&state, 1, None).is_err());
    assert!(block(&state, 6, None).is_err());
}

#[test]
fn only_verified_exports_supply_text_and_edits_invalidate_even_refreshed_hashes() {
    let state = sample();
    let path = std::env::temp_dir().join(format!("noetome-reader-{}", uuid::Uuid::new_v4()));
    let mut notes = render(&state).unwrap();
    fs::create_dir(&path).unwrap();
    for (file, body) in &notes {
        fs::write(path.join(file), body).unwrap()
    }
    let data = read(&state, &path).unwrap();
    assert_eq!(verify(&state, &path).unwrap(), data["check"]);
    assert_eq!(
        data["reader"]["manifest"],
        hash(notes["对账.json"].as_bytes())
    );
    let name = format!("{}.md", topic(&state, 1));
    notes.get_mut(&name).unwrap().push_str("人工批注，未核对。");
    fs::write(path.join(&name), &notes[&name]).unwrap();
    assert!(read(&state, &path).is_err());
    let mut meta: Value = serde_json::from_str(&notes["对账.json"]).unwrap();
    meta["files"][&name] = json!(hash(notes[&name].as_bytes()));
    meta["status"]["human_review"] = json!("signed");
    fs::write(path.join("对账.json"), meta.to_string()).unwrap();
    assert!(read(&state, &path).is_err());
    fs::remove_dir_all(path).unwrap();
}
