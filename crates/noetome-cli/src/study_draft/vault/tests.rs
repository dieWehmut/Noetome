use super::super::tests::ready_state_for_vault_tests;
use super::*;

mod page_guide;
mod reading;
mod split_guide;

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

#[test]
fn local_edition_risks_use_physical_pages_and_reject_page_drift() {
    let mut state = ready_state_for_vault_tests();
    state.input.candidates[4].page = 48;
    state.input.candidates[5].page = 47;
    state.input.units = vec![
        json!({"run":"fake-run","page":34,"unit_id":"unit-1","status":"confirmed"}),
        json!({"run":"fake-run","page":47,"unit_id":"unit-6","status":"confirmed"}),
        json!({"run":"fake-run","page":48,"unit_id":"unit-5","status":"confirmed"}),
        json!({"run":"fake-run","page":49,"unit_id":"failed-unit-49","status":"failed"}),
        json!({"run":"fake-run","page":56,"unit_id":"empty-unit-56","status":"confirmed"}),
    ];
    state.input.attempts.push(json!({
        "run":"fake-run","page":49,"state":"failed",
        "atom":{"concept":"仅失败页"},"reason":"合成失败","request":"fake-failed-page-49"
    }));
    state.input.rejected.push(json!({
        "run":"fake-run","page":48,"atom":{"concept":"未入库候选"},
        "reason":"合成拒绝","request":"fake-rejected-page-48"
    }));
    state.edition = Some(local::Edition {
        digest: "fake-local-edition".into(),
        titles: BTreeMap::from([
            (1, state.item(1).name.clone()),
            (3, state.item(3).name.clone()),
        ]),
        confirmed_packets: 1,
        total_packets: 2,
        confirmed_groups: 2,
        held: BTreeSet::new(),
        parallel: BTreeSet::new(),
        missing_pages: vec![47, 48, 49, 56],
    });

    let notes = render(&state).unwrap();
    audit::check_notes(&state, &notes).unwrap();
    let manifest: Value = serde_json::from_str(&notes["对账.json"]).unwrap();
    assert_eq!(manifest["risk_layout"], json!("physical_pages_v1"));
    assert_eq!(manifest["page_guide"], "claim_links_v1");
    let guide = &notes["按页阅读.md"];
    assert_eq!(guide.matches(" ^read-").count(), 5);
    assert_eq!(guide.matches("**暂无正文**").count(), 4);
    for page in [47, 48, 49, 56] {
        assert!(guide.contains(&format!(
            "## 第 {page} 页 ^read-{page}\n\n**暂无正文** · [[风险清单#^p-{page}|查看本页风险]]"
        )));
    }
    assert!(!guide.contains("[[风险清单#^p-34|"));
    assert!(notes["首页.md"].contains("[[风险清单#^p-47|47]]"));

    let risks = &notes["风险清单.md"];
    for (page, summary) in [
        (47, "隔离主张 1 条 · 历史失败 0 次 · 未入库候选 0 条"),
        (48, "隔离主张 1 条 · 历史失败 0 次 · 未入库候选 1 条"),
        (49, "隔离主张 0 条 · 历史失败 1 次 · 未入库候选 0 条"),
        (56, "隔离主张 0 条 · 历史失败 0 次 · 未入库候选 0 条"),
    ] {
        assert!(risks.contains(&format!("## 第 {page} 页 ^p-{page}\n\n{summary}\n\n")));
    }
    assert_eq!(risks.matches(" ^p-").count(), 4);
    let page47 = risks.find("## 第 47 页").unwrap();
    let page48 = risks.find("## 第 48 页").unwrap();
    let page49 = risks.find("## 第 49 页").unwrap();
    let isolated6 = risks.find("**隔离 6**").unwrap();
    let isolated5 = risks.find("**隔离 5**").unwrap();
    let rejected = risks.find("**未入库** 第 48 页 · 未入库候选").unwrap();
    let failed = risks.find("**历史失败** 第 49 页 · 仅失败页").unwrap();
    assert!(page47 < isolated6 && isolated6 < page48);
    assert!(page48 < isolated5 && isolated5 < rejected && rejected < page49);
    assert!(page49 < failed);

    reject_edit(
        &state,
        "首页.md",
        "[[风险清单#^p-47|47]]",
        "[[风险清单#^p-48|48]]",
    );
    reject_edit(
        &state,
        "风险清单.md",
        "隔离主张 1 条 · 历史失败 0 次 · 未入库候选 0 条",
        "隔离主张 0 条 · 历史失败 0 次 · 未入库候选 0 条",
    );
    reject_edit(
        &state,
        "风险清单.md",
        "## 第 47 页 ^p-47\n\n隔离主张 1 条 · 历史失败 0 次 · 未入库候选 0 条\n\n",
        "## 第 47 页\n\n隔离主张 1 条 · 历史失败 0 次 · 未入库候选 0 条 ^p-47\n\n",
    );
    reject_edit(&state, "风险清单.md", &risks[page49..], "");
    reject_edit(&state, "风险清单.md", " ^p-56", " ^p-57");
    let reordered = format!(
        "{}{}{}{}{}",
        &risks[..isolated6],
        &risks[isolated5..rejected],
        &risks[page48..isolated5],
        &risks[isolated6..page48],
        &risks[rejected..]
    );
    reject_edit(&state, "风险清单.md", risks, &reordered);
    reject_edit(
        &state,
        "风险清单.md",
        "第 49 页 · 仅失败页",
        "第 48 页 · 仅失败页",
    );

    let flat = render_layout(&state, Layout::Flat).unwrap();
    audit::check_notes(&state, &flat).unwrap();
    assert!(!flat["风险清单.md"].contains("^p-"));
    assert!(flat["风险清单.md"].contains("## 原始失败、缺回执和未入库候选\n\n"));
    assert!(!flat["首页.md"].contains("[[风险清单#^p-"));
    let blocks = notes
        .iter()
        .filter(|(name, _)| name.ends_with(".md"))
        .map(|(_, body)| body.matches(" ^").count())
        .sum::<usize>();
    let flat_blocks = flat
        .iter()
        .filter(|(name, _)| name.ends_with(".md"))
        .map(|(_, body)| body.matches(" ^").count())
        .sum::<usize>();
    assert_eq!(blocks, flat_blocks + 4 + 5);
}

#[test]
fn local_known_quantity_binds_display_to_conditions_and_keeps_source_json() {
    let mut state = ready_state_for_vault_tests();
    state.input.candidates[4].page = 47;
    state.input.candidates[5].page = 47;
    state.input.candidates[5].conditions =
        vec!["mmol/L".into(), "温度 < 30 °C".into(), "pH = 7.0".into()];
    let measure = json!({
        "value_status":"known",
        "value":"<1.5>",
        "unit":"mmol/L",
        "conditions":["温度 < 30 °C","pH = 7.0"]
    });
    state.input.candidates[5].measure = measure.clone();
    state.input.units = vec![
        json!({"run":"fake-run","page":34,"unit_id":"unit-1","status":"confirmed"}),
        json!({"run":"fake-run","page":47,"unit_id":"unit-6","status":"confirmed"}),
    ];
    state.edition = Some(local::Edition {
        digest: "fake-local-edition".into(),
        titles: BTreeMap::from([
            (1, state.item(1).name.clone()),
            (3, state.item(3).name.clone()),
        ]),
        confirmed_packets: 1,
        total_packets: 2,
        confirmed_groups: 2,
        held: BTreeSet::new(),
        parallel: BTreeSet::new(),
        missing_pages: vec![47],
    });

    let notes = render(&state).unwrap();
    audit::check_notes(&state, &notes).unwrap();
    let risks = &notes["风险清单.md"];
    assert!(risks.contains("## 第 47 页 ^p-47\n\n"));
    let isolated = risks.find("**隔离 6**").unwrap();
    let block = &risks[isolated..];
    let block = &block[..block.find("\n\n").unwrap()];
    let qualifiers = block.find("**限定**").unwrap();
    let quantity = block.find("**待核量值**").unwrap();
    let reason = block.find("**原因**").unwrap();
    assert!(qualifiers < quantity && quantity < reason);
    for condition in &state.input.candidates[5].conditions {
        assert!(block.contains(&plain(condition)));
    }
    let value = measure["value"].as_str().unwrap();
    let unit = measure["unit"].as_str().unwrap();
    assert!(block.contains(&plain(value)));
    assert!(block.contains(&plain(unit)));
    assert!(block.contains("&#60;1&#46;5&#62;"));
    assert!(block.contains("mmol&#47;L"));
    let sources = &notes["来源索引.md"];
    assert!(sources.contains("**量值**"));
    assert!(!sources.contains("**待核量值**"));
    assert!(sources.contains(&plain(&measure.to_string())));
    let manifest: Value = serde_json::from_str(&notes["对账.json"]).unwrap();
    assert_eq!(manifest["input"]["candidates"][5]["measure"], measure);

    reject_edit(
        &state,
        "风险清单.md",
        "&#60;1&#46;5&#62;",
        "&#60;2&#46;5&#62;",
    );
    reject_edit(&state, "风险清单.md", "&#62; mmol&#47;L", "&#62; mol&#47;L");
    reject_edit(&state, "风险清单.md", "温度 &#60; 30 °C；", "");
    reject_edit(&state, "风险清单.md", "mmol&#47;L；", "");

    let flat = render_layout(&state, Layout::Flat).unwrap();
    audit::check_notes(&state, &flat).unwrap();
    assert!(flat["风险清单.md"].contains("**量值**"));
    assert!(!flat["风险清单.md"].contains("**待核量值**"));
    assert_eq!(notes["来源索引.md"], flat["来源索引.md"]);
    let flat_manifest: Value = serde_json::from_str(&flat["对账.json"]).unwrap();
    assert_eq!(manifest["claims"], flat_manifest["claims"]);
    assert_eq!(manifest["input"], flat_manifest["input"]);

    let mut missing = measure.clone();
    missing
        .as_object_mut()
        .unwrap()
        .remove("conditions")
        .unwrap();
    let malformed = [
        ("extra", json!(true)),
        ("conditions", json!(["温度 < 30 °C", "pH = 8.0"])),
        ("conditions", json!(["pH = 7.0", 2])),
        ("conditions", json!("pH = 7.0")),
        ("unit", json!("mol/L")),
        ("unit", json!("")),
        ("value_status", json!("unknown")),
        ("value", json!("")),
        ("value", json!(" \u{200b}\t")),
        ("value", json!(1.5)),
        ("value", Value::Null),
    ]
    .into_iter()
    .map(|(field, changed)| {
        let mut original = measure.clone();
        original[field] = changed;
        original
    });
    for original in malformed.chain([missing]) {
        let mut fallback = state.clone();
        fallback.input.candidates[5].measure = original.clone();
        let preserved = render(&fallback).unwrap();
        audit::check_notes(&fallback, &preserved).unwrap();
        let raw = plain(&original.to_string());
        assert!(preserved["风险清单.md"].contains("**量值**"));
        assert!(!preserved["风险清单.md"].contains("**待核量值**"));
        assert!(preserved["风险清单.md"].contains(&raw));
        assert!(preserved["来源索引.md"].contains(&raw));
        let ledger: Value = serde_json::from_str(&preserved["对账.json"]).unwrap();
        assert_eq!(ledger["input"]["candidates"][5]["measure"], original);
    }
}
