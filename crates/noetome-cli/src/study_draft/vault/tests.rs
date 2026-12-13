use super::super::tests::ready_state_for_vault_tests;
use super::*;

// Refresh the manifest after each mutation, so byte equality and checksum
// checks alone cannot satisfy these assertions.
fn reject_edit(state: &State, file: &str, from: &str, to: &str) {
    let mut notes = render(state).unwrap();
    audit::check_notes(state, &notes).unwrap();
    let text = notes.get_mut(file).unwrap();
    let edited = text.replacen(from, to, 1);
    assert_ne!(&edited, text);
    *text = edited;
    let mut manifest: Value = serde_json::from_str(&notes["对账.json"]).unwrap();
    manifest["files"][file] = json!(hash(notes[file].as_bytes()));
    notes.insert("对账.json".into(), manifest.to_string());
    assert!(
        audit::check_notes(state, &notes).is_err(),
        "accepted wrong {file} link or content"
    );
}

#[test]
fn rejects_real_but_unrelated_targets_and_incorrect_learning_order() {
    let state = ready_state_for_vault_tests();
    let first = format!("{}.md", topic(&state, 1));
    let second = format!("{}.md", topic(&state, 3));
    reject_edit(
        &state,
        &first,
        &proof_id(state.item(1), 1),
        &proof_id(state.item(3), 1),
    );
    reject_edit(&state, "首页.md", &lesson(&state, 1), &lesson(&state, 3));
    reject_edit(&state, &second, &lesson(&state, 1), &lesson(&state, 3));
    reject_edit(
        &state,
        "来源索引.md",
        &concept(&state, 1, 1),
        &concept(&state, 1, 8),
    );
}

#[test]
fn rejects_swapped_risks_page_drift_lost_condition_and_duplicate_blocks() {
    let state = ready_state_for_vault_tests();
    let second = format!("{}.md", topic(&state, 3));
    reject_edit(&state, "来源索引.md", "第 34 页", "第 35 页");
    reject_edit(&state, "风险清单.md", "#^a-5", "#^a-6");
    reject_edit(&state, &second, " **限定** 在水中", "");
    reject_edit(&state, &second, &state.stable_id(4), &state.stable_id(3));
    reject_edit(
        &state,
        &second,
        &plain(&state.claims[&3].detail),
        &plain(&state.claims[&5].detail),
    );
}
