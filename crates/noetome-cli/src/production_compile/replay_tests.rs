//! Offline replay of saved B20-T01 attempts. Authored harness only: no model,
//! network, budget, PDF parsing or scientific proof.
use super::*;
use std::{
    env, fs,
    path::{Path, PathBuf},
};

fn fixture_root() -> PathBuf {
    PathBuf::from(
        env::var("B20_T01_FIXTURES")
            .expect("set B20_T01_FIXTURES to the extracted external fixture directory"),
    )
}

fn config() -> CompileConfig {
    CompileConfig {
        schema_version: 1,
        endpoint: "https://ai-ext.diesw.tech/v1/chat/completions".into(),
        model: "DeepSeek-Flash".into(),
        credential_env: "NOETOME_DIESW_API_KEY".into(),
        credential_mode: Some("env".into()),
        reasoning_effort: Some("none".into()),
        transport_mode: "live".into(),
        usage_ledger: "unused-b20-t01-replay.usage.json".into(),
        max_chunk_bytes: 768,
        max_output_tokens: 8192,
        request_timeout_ms: 60000,
        request_strategy_version: Some(6),
    }
}

fn cases(root: &Path) -> Vec<PathBuf> {
    let mut dirs: Vec<_> = fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.join("case.json").is_file())
        .collect();
    dirs.sort();
    dirs
}

struct Replayed {
    unit_id: String,
    page: u64,
    expected: String,
    actual: String,
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn replay(dir: &Path) -> Replayed {
    let case = read_json(&dir.join("case.json"));
    let unit_id = case["unit_id"].as_str().unwrap().to_string();
    let page = case["page_number"].as_u64().unwrap();
    let expected = case["failure_code"].as_str().unwrap().to_string();
    let request_id = case["request_id"].as_str().unwrap().to_string();
    let unit: Unit = serde_json::from_slice(&fs::read(dir.join("unit.json")).unwrap()).unwrap();
    let page_value = read_json(&dir.join("page.json"));
    let prepared = provider::prepare_with_source_page(
        "b20-t01-replay-project",
        "b20-t01-replay-run",
        &request_id,
        &unit,
        &config(),
        &[],
        &page_value,
    )
    .unwrap();

    // The saved envelope and the reconstructed envelope must agree on the
    // scientific payload. The only accepted difference is the model alias
    // case: the frozen run recorded deepseek-flash, current live validation
    // pins DeepSeek-Flash.
    let request_bytes = fs::read(dir.join("request-body.json")).unwrap();
    assert_eq!(
        crate::text::sha256(&request_bytes),
        case["request_sha256"].as_str().unwrap(),
        "{unit_id}: saved request hash"
    );
    let saved: Value = serde_json::from_slice(&request_bytes).unwrap();
    let rebuilt: Value = serde_json::from_slice(&prepared.body).unwrap();
    assert!(
        saved["model"]
            .as_str()
            .is_some_and(|model| model.eq_ignore_ascii_case(&config().model)),
        "{unit_id}: saved model is not an alias-case variant of the pinned model"
    );
    let saved_inner: Value =
        serde_json::from_str(saved["messages"][1]["content"].as_str().unwrap()).unwrap();
    let rebuilt_inner: Value =
        serde_json::from_str(rebuilt["messages"][1]["content"].as_str().unwrap()).unwrap();
    let mut saved_envelope = saved.clone();
    let mut rebuilt_envelope = rebuilt.clone();
    saved_envelope.as_object_mut().unwrap().remove("messages");
    rebuilt_envelope.as_object_mut().unwrap().remove("messages");
    saved_envelope["model"] = json!("DeepSeek-Flash");
    assert_eq!(
        saved_envelope, rebuilt_envelope,
        "{unit_id}: envelope changed beyond model alias case"
    );
    assert_eq!(
        saved_inner["request_id"], rebuilt_inner["request_id"],
        "{unit_id}: request id"
    );
    assert_eq!(
        saved_inner["source_lines"], rebuilt_inner["source_lines"],
        "{unit_id}: anchors changed"
    );
    if saved["messages"][0] != rebuilt["messages"][0] {
        println!("B20_T01_PROMPT_DRIFT {unit_id}");
    }

    let response = fs::read(dir.join("response.bin")).unwrap_or_default();
    assert_eq!(
        crate::text::sha256(&response),
        case["response_sha256"].as_str().unwrap(),
        "{unit_id}: saved response hash"
    );
    let actual = if response.is_empty() {
        let receipt = read_json(&dir.join("receipt.json"));
        assert_eq!(
            receipt["complete"],
            json!(false),
            "{unit_id}: empty response receipt"
        );
        assert_eq!(
            receipt["failure_code"],
            json!("EXTRACT_TIMEOUT"),
            "{unit_id}: empty response receipt code"
        );
        assert_eq!(
            receipt["response_bytes"],
            json!(0),
            "{unit_id}: empty response bytes"
        );
        assert_eq!(
            crate::text::sha256(&response),
            receipt["response_sha256"].as_str().unwrap(),
            "{unit_id}: empty response hash"
        );
        "TRANSPORT_EMPTY".to_string()
    } else {
        match provider::decode(&response, &prepared, &request_id) {
            Ok(candidates) if candidates.atoms.is_empty() => "COMPILE_NO_ATOMS".into(),
            Ok(_) => "DECODE_ACCEPTED".into(),
            Err(error) => error.code().to_string(),
        }
    };
    Replayed {
        unit_id,
        page,
        expected,
        actual,
    }
}

#[test]
#[ignore]
fn b20_t01_replay_saved_failure_taxonomy() {
    let root = fixture_root();
    let mut counts = std::collections::BTreeMap::new();
    for dir in cases(&root) {
        let result = replay(&dir);
        println!(
            "B20_T01_CASE {}",
            json!({"unit_id":result.unit_id,"page":result.page,"expected":result.expected,"actual":result.actual})
        );
        *counts.entry(result.actual.clone()).or_insert(0usize) += 1;
    }
    assert_eq!(counts.get("TRANSPORT_EMPTY").copied(), Some(13));
    assert_eq!(counts.get("EXTRACT_API_INCOMPLETE").copied(), Some(9));
    assert_eq!(counts.get("COMPILE_NO_ATOMS").copied(), Some(1));
    assert_eq!(counts.get("COMPILE_EVIDENCE").copied(), Some(1));
    assert_eq!(counts.get("DECODE_ACCEPTED").copied(), Some(1));
    assert_eq!(
        counts.values().sum::<usize>(),
        25,
        "unexpected replay outcome distribution: {counts:?}"
    );
    for dir in cases(&root) {
        let result = replay(&dir);
        match result.expected.as_str() {
            "EXTRACT_TIMEOUT" => assert_eq!(
                result.actual, "TRANSPORT_EMPTY",
                "{}: saved timeout",
                result.unit_id
            ),
            "EXTRACT_KNOWLEDGE" => assert_eq!(
                result.actual, "DECODE_ACCEPTED",
                "{}: fixed false reject",
                result.unit_id
            ),
            expected => assert_eq!(
                result.actual, expected,
                "{}: saved taxonomy",
                result.unit_id
            ),
        }
    }
}

#[test]
#[ignore]
fn b20_t01_replay_plain_text_false_reject_is_green() {
    let root = fixture_root();
    let result = replay(&root.join("41e292fd-b44b-46ed-8513-05cddb756222"));
    assert_eq!(
        result.actual, "DECODE_ACCEPTED",
        "{}: {}",
        result.unit_id, result.actual
    );
}

#[test]
#[ignore]
fn b20_t01_replay_whole_unit_model_violation_stays_red() {
    let root = fixture_root();
    let result = replay(&root.join("4e759fff-b893-4f42-8541-b522f30d6144"));
    assert_eq!(
        result.actual, "COMPILE_EVIDENCE",
        "{}: {}",
        result.unit_id, result.actual
    );
}
