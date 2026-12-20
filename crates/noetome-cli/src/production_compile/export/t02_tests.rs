use super::*;

const FIRST_CONCEPT_ID: &str = "123e4567-e89b-42d3-a456-426614174000";
const SECOND_CONCEPT_ID: &str = "123e4567-e89b-42d3-a456-426614174001";

fn fixture_concepts() -> Vec<Value> {
    vec![
        json!({"concept_id": FIRST_CONCEPT_ID, "canonical_name": "First", "aliases": [], "revision": 1}),
        json!({"concept_id": SECOND_CONCEPT_ID, "canonical_name": "Second", "aliases": [], "revision": 1}),
    ]
}

fn fixture_atom(concept_ids: Vec<&str>) -> Value {
    json!({
        "atom_id": "one",
        "content": "X",
        "concept_ids": concept_ids,
        "kind": "statement",
        "qualifiers": ["Q"],
        "revision": 1,
        "evidence_links": [{"relation": "supports", "evidence_id": "e"}],
    })
}

fn fixture_evidence() -> BTreeMap<String, Value> {
    BTreeMap::from([("e".to_string(), json!({"page_number": 34, "quote": "Z"}))])
}

#[test]
fn precise_fans_out_and_legacy_uses_first_concept() {
    let concepts = fixture_concepts();
    let evidence = fixture_evidence();
    let atoms = [fixture_atom(vec![SECOND_CONCEPT_ID, FIRST_CONCEPT_ID])];

    let mut precise = Vec::new();
    render_notes(&concepts, &atoms, &evidence, true, None, |note| {
        precise.push(note);
        Ok(())
    })
    .unwrap();

    assert_eq!(precise.len(), 2);
    for concept in &concepts {
        let id = concept["concept_id"].as_str().unwrap();
        let note = precise
            .iter()
            .find(|note| note.note_id.as_str() == id)
            .expect("missing precise note");
        assert_eq!(note.blocks.len(), 1);
        for text in ["X", "Q", "Z"] {
            assert!(note.body.contains(text), "missing {text}: {}", note.body);
        }
    }

    let mut legacy = Vec::new();
    render_notes(&concepts, &atoms, &evidence, false, None, |note| {
        legacy.push(note);
        Ok(())
    })
    .unwrap();

    // v1 still writes a note for each concept, but emits the atom only once.
    assert_eq!(legacy.len(), 2);
    assert_eq!(legacy[0].note_id.as_str(), FIRST_CONCEPT_ID);
    assert_eq!(legacy[0].blocks.len(), 1);
    assert_eq!(legacy[1].note_id.as_str(), SECOND_CONCEPT_ID);
    assert!(legacy[1].blocks.is_empty());
    assert!(!legacy[1].body.contains("<!-- noetome-block"));
}

#[test]
fn each_note_keeps_its_subsequence_of_shared_and_exclusive_claims() {
    let mut first = fixture_atom(vec![SECOND_CONCEPT_ID, FIRST_CONCEPT_ID]);
    first["atom_id"] = json!("z");
    let middle = fixture_atom(vec![FIRST_CONCEPT_ID]);
    let mut last = fixture_atom(vec![FIRST_CONCEPT_ID, SECOND_CONCEPT_ID]);
    last["atom_id"] = json!("a");
    let mut order = Vec::new();
    render_notes(
        &fixture_concepts(),
        &[first, middle, last],
        &fixture_evidence(),
        true,
        None,
        |note| {
            let mut ids = Vec::new();
            for (i, block) in note.blocks.iter().enumerate() {
                assert_eq!(block["block_ordinal"], i);
                assert_eq!(block["note_id"], note.note_id);
                ids.push(block["atom_id"].clone());
            }
            order.push(Value::Array(ids));
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(order, [json!(["z", "one", "a"]), json!(["z", "a"])]);
}

#[test]
fn expanded_note_stops_at_the_first_oversized_quote() {
    let mut body = "a".repeat(MAX_NOTE_BYTES as usize);
    check_note_size(&body).unwrap();
    let atom = json!({"evidence_links":[
        {"relation":"supports","evidence_id":"e"},
        {"relation":"supports","evidence_id":"never-reached"}
    ]});
    let failure = append_precise_details(&mut body, &atom, &fixture_evidence(), None).unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(failure.to_string().contains("大小上限"));
    assert!(body.ends_with("Z\n\n"));
}

#[test]
fn precise_rejects_duplicate_and_unknown_concept_ids() {
    let concepts = fixture_concepts();
    let evidence = fixture_evidence();
    let unknown = "123e4567-e89b-42d3-a456-426614174999";

    for ids in [
        vec![FIRST_CONCEPT_ID, FIRST_CONCEPT_ID],
        vec![FIRST_CONCEPT_ID, unknown],
    ] {
        let atom = fixture_atom(ids);
        let result = render_notes(&concepts, &[atom], &evidence, true, None, |_| Ok(()));
        assert!(result.is_err());
    }
}

#[test]
fn whole_rejection_requires_its_own_unique_issue_in_standalone_exports() {
    let request = "123e4567-e89b-42d3-a456-426614174007";
    let unit = json!({
        "unit_id":"unit","source_id":"source","source_sha256":"1".repeat(64),
        "page_number":1,"page_sha256":"2".repeat(64),"status":"confirmed"
    });
    let row = json!({
        "schema_version":1,"semantic_status":"unverified","run_id":"run",
        "request_id":request,"unit_id":"unit","source_id":"source","source_sha256":"1".repeat(64),
        "page_number":1,"page_sha256":"2".repeat(64),
        "request_sha256":"3".repeat(64),"response_sha256":"4".repeat(64),
        "disposition":"rejected","evidence_location":"not_confirmed","atom_id":null,"local_id":null,
        "original_count":2,"original_ordinal":1,
        "rejection":{"code":"EXTRACT_SUPPORT","reason":"Missing support"}
    });
    let mut batch = row.clone();
    batch["original_ordinal"] = json!(2);
    batch["rejection"]["code"] = json!("EXTRACT_MEASUREMENT");
    let rows = vec![row, batch];
    let issue = json!({
        "scope":"unit:unit","code":"EXTRACT_MEASUREMENT",
        "detail":{"unit_id":"unit","request_id":request}
    });
    let check = |rows: &[Value], issues: &[Value]| {
        validate_dispositions(
            "run",
            rows,
            std::slice::from_ref(&unit),
            &[],
            &BTreeMap::new(),
            issues,
        )
    };
    for scope in ["unit:unit".to_string(), format!("request:{request}")] {
        let mut valid = issue.clone();
        valid["scope"] = json!(scope);
        check(&rows, std::slice::from_ref(&valid)).unwrap();
        for key in [
            "request",
            "unit",
            "scope",
            "code",
            "none",
            "duplicate",
            "unrepresented",
        ] {
            let mut bad = valid.clone();
            let mut altered = rows.clone();
            match key {
                "request" => bad["detail"]["request_id"] = json!("foreign"),
                "unit" => bad["detail"]["unit_id"] = json!("foreign"),
                "scope" => bad["scope"] = json!("unit:foreign"),
                "code" => bad["code"] = json!("COMPILE_EVIDENCE"),
                "unrepresented" => altered[1]["rejection"]["code"] = json!("EXTRACT_SUPPORT"),
                _ => (),
            }
            let issues = match key {
                "none" => vec![],
                "duplicate" => vec![valid.clone(), bad],
                _ => vec![bad],
            };
            assert!(
                check(&altered, &issues).is_err(),
                "accepted {key} for {scope}"
            );
        }
    }
}
