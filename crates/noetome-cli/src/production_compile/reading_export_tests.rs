use super::*;

#[test]
fn reading_export_recomputes_saved_candidates_and_rejects_resealed_fake_notes() {
    let text = "Diffusion and transport.";
    let mut fixture = Fixture::new(&[(text, "text_ready")]);
    fixture.config.request_strategy_version = Some(PRECISE_REQUEST_STRATEGY);
    drop(fixture.authority());
    let (store, run) = fixture.run();
    let unit = fixture.prepare_all(&store, &run).remove(0);
    let (attempt, batch) = fixture.sealed(&store, &run, &unit, &[], |candidates| {
        let mut second = candidates.concepts[0].clone();
        second.concept_id = "local_transport".into();
        second.canonical_name = "Transport".into();
        candidates.atoms[0]
            .atom
            .concept_ids
            .push(second.concept_id.clone());
        candidates.concepts.push(second);
    });
    store.commit_batch(&run, &unit, &attempt, batch).unwrap();
    crate::production_compile::finish_run(&store, &run).unwrap();
    drop(store);
    let original_output = fixture._temp.path().join("reading-export-original");
    let report =
        crate::production_compile::export(&fixture.project, &run, &original_output).unwrap();
    let summary: RunSummary = serde_json::from_value(report["summary"].clone()).unwrap();
    assert_eq!((summary.concepts, summary.atoms), (2, 1));
    let original_files = manifest_files(&original_output);
    let original_report_bytes = fs::read(original_output.join("处理范围.json")).unwrap();
    let original_report: Value = serde_json::from_slice(&original_report_bytes).unwrap();
    assert_eq!(
        original_report["notes_style"].as_str(),
        Some("detailed_supported_candidates")
    );
    let original_note = fs::read(original_output.join("学习笔记.md")).unwrap();

    let reading_output = fixture._temp.path().join("reading-export");
    let stale = crate::production_compile::export_reading_at(
        &fixture.project,
        &run,
        &reading_output,
        summary.ir_revision + 1,
    )
    .unwrap_err();
    assert_eq!(stale.code(), "COMPILE_READING_CHANGED");
    assert!(!reading_output.exists());
    let exported = crate::production_compile::export_reading(
        &fixture.project,
        &summary.run_id,
        &reading_output,
    )
    .unwrap();
    let reading_summary: RunSummary = serde_json::from_value(exported["summary"].clone()).unwrap();

    assert_eq!(
        fs::read(original_output.join("处理范围.json")).unwrap(),
        original_report_bytes
    );
    assert_eq!(
        fs::read(original_output.join("学习笔记.md")).unwrap(),
        original_note
    );
    assert_eq!(manifest_files(&original_output), original_files);

    let reading_report: Value =
        serde_json::from_slice(&fs::read(reading_output.join("处理范围.json")).unwrap()).unwrap();
    assert_eq!(
        reading_report["notes_style"].as_str(),
        Some("reading_candidates_v2")
    );

    let overview = fs::read_to_string(reading_output.join("学习笔记.md")).unwrap();
    assert_eq!(overview.matches(text).count(), 1);
    assert!(overview.contains("语义未核验"));

    let reading_files = manifest_files(&reading_output);
    let concept_paths = reading_files
        .iter()
        .filter_map(|entry| entry["path"].as_str())
        .filter(|path| path.starts_with("知识/") && path.ends_with(".md"))
        .collect::<Vec<_>>();
    assert_eq!(concept_paths.len(), 2);
    assert_eq!(overview.matches(" ^nt-").count(), 1);
    for &path in &concept_paths {
        let body = fs::read_to_string(reading_output.join(path)).unwrap();
        assert!(body.starts_with("---\naliases: ["));
        let link = body
            .lines()
            .find(|l| l.starts_with("[返回学习笔记]"))
            .unwrap();
        let id = link.split_once("#^").unwrap().1.strip_suffix(')').unwrap();
        assert!(overview.contains(&format!(" ^{id}")));
        assert!(path.starts_with("知识/001-") || path.starts_with("知识/002-"));
        assert!(reading_output.join(path).is_file());
        assert!(body.contains(&format!(" ^{id}")));
        assert!(body.contains("原文（"));
        assert!(body.contains(&summary.sources[0].display_name));
        assert!(
            overview.contains(&format!("]({path}#^{id})")),
            "学习笔记缺少概念链接：{path}"
        );
    }

    crate::production_compile::export::validate_export_bundle_with_project(
        Some(fixture.project.as_path()),
        &reading_output,
        &reading_summary.run_id,
        &reading_summary,
        &reading_files,
    )
    .unwrap();

    let reading_files_before_repeat = reading_files.clone();
    let repeated = crate::production_compile::export_reading(
        &fixture.project,
        &summary.run_id,
        &reading_output,
    );
    assert!(repeated.is_err());
    assert_eq!(manifest_files(&reading_output), reading_files_before_repeat);

    // A re-sealed detail file must not be allowed to redirect a reader to
    // another paragraph, even if it still points to a valid overview file.
    let detail_path = concept_paths[0];
    let original_detail = fs::read_to_string(reading_output.join(detail_path)).unwrap();
    let forged_detail = original_detail.replacen("学习笔记.md#^nt-", "学习笔记.md#^bad-", 1);
    assert_ne!(forged_detail, original_detail);
    let forged_files =
        rewrite_artifact_and_report(&reading_output, detail_path, forged_detail.as_bytes());
    let failure = crate::production_compile::export::validate_export_bundle_with_project(
        Some(fixture.project.as_path()),
        &reading_output,
        &run,
        &reading_summary,
        &forged_files,
    )
    .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(failure.to_string().contains("笔记正文"), "{failure}");
    let restored =
        rewrite_artifact_and_report(&reading_output, detail_path, original_detail.as_bytes());
    crate::production_compile::export::validate_export_bundle_with_project(
        Some(fixture.project.as_path()),
        &reading_output,
        &run,
        &reading_summary,
        &restored,
    )
    .unwrap();
    crate::production_compile::export::validate_export_bundle_with_project(
        Some(fixture.project.as_path()),
        &original_output,
        &run,
        &summary,
        &original_files,
    )
    .unwrap();
    let mut tampered_note = overview.into_bytes();
    tampered_note.extend_from_slice("\n伪造知识：无证据断言。\n".as_bytes());
    let tampered_files =
        rewrite_artifact_and_report(&reading_output, "学习笔记.md", &tampered_note);
    let failure = crate::production_compile::export::validate_export_bundle_with_project(
        Some(fixture.project.as_path()),
        &reading_output,
        &reading_summary.run_id,
        &reading_summary,
        &tampered_files,
    )
    .unwrap_err();
    assert_eq!(failure.code(), "COMPILE_EXPORT_INTEGRITY");
    assert!(
        failure.to_string().contains("学习草稿与已保存"),
        "{failure}"
    );
}

#[test]
fn reading_export_shared_concept_preserves_both_directions_for_every_claim() {
    let mut fixture = Fixture::new(&[("A meter is 100 cm. A meter is 1000 mm.", "text_ready")]);
    fixture.config.request_strategy_version = Some(PRECISE_REQUEST_STRATEGY);
    drop(fixture.authority());
    let (store, run) = fixture.run();
    let unit = fixture.prepare_all(&store, &run).remove(0);
    let (attempt, batch) = fixture.sealed(&store, &run, &unit, &[], |c| {
        c.concepts[0].canonical_name = "Meter".into();
        c.atoms[0].atom.content = "1 m = 100 cm".into();
        let mut second = c.atoms[0].clone();
        second.atom.atom_id = "second_local_atom".into();
        second.atom.content = "1 m = 1000 mm".into();
        c.atoms.push(second);
    });
    store.commit_batch(&run, &unit, &attempt, batch).unwrap();
    crate::production_compile::finish_run(&store, &run).unwrap();
    drop(store);
    let output = fixture._temp.path().join("shared");
    let saved = crate::production_compile::export_reading(&fixture.project, &run, &output).unwrap();
    let summary: RunSummary = serde_json::from_value(saved["summary"].clone()).unwrap();
    assert_eq!((summary.concepts, summary.atoms), (1, 2));
    let overview = fs::read_to_string(output.join("学习笔记.md")).unwrap();
    let detail = fs::read_to_string(output.join("知识/001-Meter.md")).unwrap();
    let blocks = fs::read_to_string(output.join(".noetome-index/note-blocks.ndjson")).unwrap();
    let mut anchors = BTreeSet::new();
    for row in blocks.lines() {
        let block: Value = serde_json::from_str(row).unwrap();
        let anchor = format!("nt-{}", block["atom_id"].as_str().unwrap());
        assert!(anchors.insert(anchor.clone()));
        assert_eq!(
            overview
                .matches(&format!("](知识/001-Meter.md#^{anchor}) ^{anchor}"))
                .count(),
            1
        );
        assert_eq!(detail.matches(&format!(" ^{anchor}")).count(), 1);
        assert_eq!(
            detail
                .matches(&format!("](../学习笔记.md#^{anchor})"))
                .count(),
            1
        );
    }
    assert_eq!(anchors.len(), 2);
    for content in ["1 m = 100 cm", "1 m = 1000 mm"] {
        assert_eq!(overview.matches(content).count(), 1);
        assert_eq!(detail.matches(content).count(), 1);
    }
}
