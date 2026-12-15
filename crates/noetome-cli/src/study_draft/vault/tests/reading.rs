use super::*;

// Synthetic local edition: key 4 is a complement member from the overlap run.
// Its support quote is the shorter unique witness shared on page 34, so an
// explicit selection can offer it as an optional same-passage reading pair.
fn reading_state() -> State {
    let mut state = ready_state_for_vault_tests();
    let quote = "Nonpolar groups cluster in water";
    state.input.candidates[3].run = "fake-overlap".into();
    state.input.candidates[3].conditions = vec!["在低温下".into()];
    state.input.candidates[3].evidence[0].quote = quote.into();
    state.input.candidates[3].evidence[0].end =
        state.input.candidates[3].evidence[0].start + quote.len();
    state
        .input
        .shared
        .insert((34, hash("Nonpolargroupsclusterinwater".as_bytes())));
    state.edition = Some(local::Edition {
        digest: "fake-reading".into(),
        titles: BTreeMap::from([
            (1, state.item(1).name.clone()),
            (3, state.item(3).name.clone()),
        ]),
        confirmed_packets: 1,
        total_packets: 2,
        confirmed_groups: 2,
        held: BTreeSet::new(),
        parallel: BTreeSet::new(),
        missing_pages: vec![],
    });
    state
}

fn reject_manifest(state: &State, edit: impl FnOnce(&mut Value)) {
    let mut notes = render(state).unwrap();
    audit::check_notes(state, &notes).unwrap();
    let mut manifest: Value = serde_json::from_str(&notes["对账.json"]).unwrap();
    edit(&mut manifest);
    notes.insert("对账.json".into(), manifest.to_string());
    assert!(
        audit::check_notes(state, &notes).is_err(),
        "accepted tampered reading manifest"
    );
}

#[test]
fn reading_selection_links_body_index_and_binds_the_manifest() {
    let mut state = reading_state();
    let before: Value = serde_json::from_str(&render(&state).unwrap()["对账.json"]).unwrap();
    state.select_reading(&[4]).unwrap();
    assert_eq!(state.reading, BTreeSet::from([4]));
    assert!(state.parallel(4));

    let notes = render(&state).unwrap();
    let report = audit::check_notes(&state, &notes).unwrap();
    assert_eq!(report["covered"], 6);
    assert_eq!(report["total"], 8);
    assert_eq!(report["partial"], 0);
    assert_eq!(report["isolated"], 2);

    let topic_file = format!("{}.md", topic(&state, 3));
    let line = notes[&topic_file]
        .lines()
        .find(|line| line.starts_with("**同段对读** 疏水效应"))
        .expect("缺少同段对读正文行");
    assert!(line.contains(" **限定** 在低温下"));
    assert!(line.contains("[[来源索引#^alt-4|查看原解释]]"));
    assert!(line.contains(&format!(
        "[[来源索引#^{}|{}]]",
        proof_id(state.item(4), 1),
        citation_number(4, state.item(4), 1)
    )));
    assert!(line.ends_with(&format!(" ^{}", state.stable_id(4))));

    let sources = &notes["来源索引.md"];
    let alt = format!(
        "**同段另一表述** {} · [[{}#^{}|返回对读段落]] ^alt-4\n\n",
        plain(&state.claims[&4].detail),
        topic(&state, 3),
        state.stable_id(4)
    );
    let at = sources.find(&alt).unwrap();
    assert!(sources[at + alt.len()..].starts_with(&format!("去向 {}\n\n", concept(&state, 3, 3))));
    assert_eq!(sources.matches(" ^alt-").count(), 1);

    let manifest: Value = serde_json::from_str(&notes["对账.json"]).unwrap();
    assert_eq!(
        manifest["reading"],
        json!({"version":1,"digest":"fake-reading","parallel":[4]})
    );
    assert_eq!(manifest["local_outline"], before["local_outline"]);
    assert!(before.get("reading").is_none());
    assert!(notes["首页.md"].contains(
        "> **同段对读** · 本次另收起 1 条解释。点“查看原解释”可对照两种表述。引文重合不代表含义相同。\n\n"
    ));
    assert!(
        notes["首页.md"]
            .contains("正文涉及 6 / 8 个已存候选，其中 0 个仅部分收录。共 8 条主张，隔离 2 条。")
    );
}

#[test]
fn reading_audit_rejects_wrong_links_lost_detail_qualifier_and_count() {
    let mut state = reading_state();
    state.select_reading(&[4]).unwrap();
    let topic_file = format!("{}.md", topic(&state, 3));

    reject_edit(
        &state,
        &topic_file,
        "[[来源索引#^alt-4|查看原解释]]",
        "[[来源索引#^alt-3|查看原解释]]",
    );
    reject_edit(&state, &topic_file, "查看原解释", "查看原文");
    reject_edit(&state, &topic_file, " · 互补 · ", " · 条件差异 · ");
    reject_edit(
        &state,
        "按页阅读.md",
        "同段对读（互补）",
        "同段对读（条件差异）",
    );
    reject_edit(&state, &topic_file, " **限定** 在低温下", "");
    reject_edit(
        &state,
        "首页.md",
        "本次另收起 1 条解释",
        "本次另收起 2 条解释",
    );
    reject_edit(
        &state,
        "来源索引.md",
        &format!(
            "[[{}#^{}|返回对读段落]]",
            topic(&state, 3),
            state.stable_id(4)
        ),
        &format!(
            "[[{}#^{}|返回对读段落]]",
            topic(&state, 3),
            state.stable_id(3)
        ),
    );
    reject_edit(&state, "来源索引.md", "返回对读段落", "返回原文");
    reject_edit(&state, "来源索引.md", &plain(&state.claims[&4].detail), "");
    reject_edit(&state, "来源索引.md", " ^alt-4", " ^alt-5");
}

#[test]
fn reading_manifest_tampering_and_old_downgrade_are_rejected() {
    let mut selected = reading_state();
    selected.select_reading(&[4]).unwrap();

    reject_manifest(&selected, |manifest| {
        manifest["reading"]["parallel"] = json!([3])
    });
    reject_manifest(&selected, |manifest| {
        manifest["reading"]["digest"] = json!("other")
    });
    reject_manifest(&selected, |manifest| {
        manifest["reading"]["version"] = json!(2)
    });
    reject_manifest(&selected, |manifest| {
        manifest.as_object_mut().unwrap().remove("reading");
    });
    reject_manifest(&selected, |manifest| {
        manifest["page_guide"] = json!("claim_links_v2")
    });

    let old = reading_state();
    let old_notes = render(&old).unwrap();
    assert!(old_notes["对账.json"].find("\"reading\"").is_none());
    assert!(audit::check_notes(&selected, &old_notes).is_err());
    let selected_notes = render(&selected).unwrap();
    assert!(audit::check_notes(&old, &selected_notes).is_err());
}

#[test]
fn unselected_local_edition_has_no_reading_and_keeps_its_old_body() {
    let state = reading_state();
    assert!(state.reading.is_empty());
    assert!(!state.parallel(4));
    let notes = render(&state).unwrap();
    audit::check_notes(&state, &notes).unwrap();
    let manifest: Value = serde_json::from_str(&notes["对账.json"]).unwrap();
    assert!(manifest.get("reading").is_none());
    assert_eq!(manifest["local_outline"]["parallel"], json!([]));
    assert!(!notes["首页.md"].contains("同段对读"));
    assert!(!notes["来源索引.md"].contains("alt-4"));
    assert!(!notes["来源索引.md"].contains("**同段另一表述**"));
    assert!(notes[&format!("{}.md", topic(&state, 3))].contains("**互补** 疏水效应"));
}
