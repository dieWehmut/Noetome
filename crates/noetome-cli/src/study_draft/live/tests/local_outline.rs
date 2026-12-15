use super::section_flow::{coordinate_packet, prepared_chapter};
use super::*;

fn outline(state: &State) -> Value {
    json!({
        "version": 1,
        "job": state.job,
        "head": state.head,
        "groups": [],
        "topics": [
            [1, "类别的基础", (1..=14).collect::<Vec<_>>(), []],
            [15, "分类与联系", (15..=22).collect::<Vec<_>>(), [1]]
        ]
    })
}

fn checkpoint() -> (Fixture, State) {
    let fixture = prepared_chapter();
    fixture.drive(1, false, coordinate_packet).unwrap();
    let state = fixture.audit().unwrap().state;
    (fixture, state)
}

fn rejected(state: &State, value: &Value) {
    assert!(local::project(state, value.to_string().as_bytes()).is_err());
}

#[test]
fn local_outline_projects_exports_and_keeps_the_projection() {
    let (fixture, state) = checkpoint();
    let database = fs::read(fixture.work.join("draft.sqlite")).unwrap();
    let head = store::open(&fixture.work).unwrap().head;
    let projected = local::project(&state, outline(&state).to_string().as_bytes()).unwrap();
    assert_eq!(projected.head, head);
    let titles = &projected.edition.as_ref().unwrap().titles;
    assert_eq!(titles[&1].as_str(), "类别的基础");
    assert_eq!(titles[&15].as_str(), "分类与联系");
    assert!(projected.roots[&1].iter().any(|member| member.0 == 23));
    let output = fixture.root.join("local-outline");
    vault::export(&projected, &fixture.work, &output).unwrap();
    vault::verify(&projected, &output).unwrap();
    let home = fs::read_to_string(output.join("首页.md")).unwrap();
    assert!(home.contains("本地编排"));
    assert!(home.contains("类别的基础"));
    assert!(home.contains("分类与联系"));
    assert_eq!(
        fs::read(fixture.work.join("draft.sqlite")).unwrap(),
        database
    );
    assert_eq!(store::open(&fixture.work).unwrap().head, head);
}

#[test]
fn reading_choice_binds_exact_export_without_changing_the_local_outline() {
    let (fixture, mut state) = checkpoint();
    let database = fs::read(fixture.work.join("draft.sqlite")).unwrap();
    state.input.candidates[21].run = "fake-overlap".into();
    state.input.candidates[21].page = state.item(16).page;
    state
        .input
        .shared
        .insert((state.item(16).page, hash(b"ExamplecategoryOtherwords.")));
    let mut value = outline(&state);
    value["groups"] = json!([[16, [[22, "condition", "同段不同条件按各自来源保留"]]]]);
    value["topics"][1][2] = json!((15..=21).collect::<Vec<_>>());
    let original = local::project(&state, value.to_string().as_bytes()).unwrap();
    let preview = original.reading_pairs().unwrap();
    assert_eq!(preview["pairs"][0]["member"]["id"], 22);
    assert_eq!(preview["pairs"][0]["kind"], "条件差异");
    assert!(!original.parallel(22));
    let mut chosen = original.clone();
    chosen.select_reading(&[22]).unwrap();
    let plain = fixture.root.join("unselected");
    let compact = fixture.root.join("selected");
    vault::export(&original, &fixture.work, &plain).unwrap();
    vault::export(&chosen, &fixture.work, &compact).unwrap();
    let manifest = |output: &Path| -> Value {
        serde_json::from_slice(&fs::read(output.join("对账.json")).unwrap()).unwrap()
    };
    let a = manifest(&plain);
    let b = manifest(&compact);
    let guide = fs::read_to_string(compact.join("按页阅读.md")).unwrap();
    assert_eq!(guide.matches("同段对读（条件差异） · ").count(), 1);
    let note = fs::read_to_string(compact.join("02-分类与联系.md")).unwrap();
    assert!(note.contains(" · 条件差异 · [[来源索引#^alt-22|查看原解释]]"));
    assert!(a.get("reading").is_none());
    assert_eq!(
        b["reading"],
        json!({"version":1,"digest":preview["digest"],"parallel":[22]})
    );
    for key in [
        "input",
        "status",
        "claims",
        "plan",
        "coordination",
        "local_outline",
        "covered",
        "partial",
    ] {
        assert_eq!(a[key], b[key], "{key}");
    }
    vault::verify(&original, &plain).unwrap();
    vault::verify(&chosen, &compact).unwrap();
    assert!(vault::verify(&chosen, &plain).is_err());
    assert!(vault::verify(&original, &compact).is_err());
    assert_eq!(
        fs::read(fixture.work.join("draft.sqlite")).unwrap(),
        database
    );
    assert_eq!(store::open(&fixture.work).unwrap().head, state.head);
}

#[test]
fn flat_local_edition_is_still_verifiable_but_mixed_layouts_fail() {
    let (fixture, state) = checkpoint();
    let projected = local::project(&state, outline(&state).to_string().as_bytes()).unwrap();
    let output = fixture.root.join("flat");
    vault::export(&projected, &fixture.work, &output).unwrap();
    let path = output.join("对账.json");
    let mut manifest: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(manifest["risk_layout"], "physical_pages_v1");
    assert_eq!(manifest["page_guide"], "claim_links_v1");

    let home_path = output.join("首页.md");
    let home = fs::read_to_string(&home_path).unwrap();
    let index = "[[按页阅读]] · 物理页 [[按页阅读#^read-34|34]] · [[按页阅读#^read-49|49]]\n\n";
    assert_eq!(home.matches(index).count(), 1);
    let guide_path = output.join("按页阅读.md");
    let guide = fs::read_to_string(&guide_path).unwrap();
    assert!(guide.contains("## 第 34 页 ^read-34\n\n正文主张 21 条\n\n"));
    assert!(guide.contains("## 第 49 页 ^read-49\n\n正文主张 2 条\n\n"));
    let breadcrumb =
        "[[首页|学习路径]] · 取材页 [[按页阅读#^read-34|34]] · [[按页阅读#^read-49|49]]\n\n";
    let mut topics = Vec::new();
    for name in ["01-类别的基础.md", "02-分类与联系.md"] {
        let body = fs::read_to_string(output.join(name)).unwrap();
        assert_eq!(body.matches(breadcrumb).count(), 1);
        let second = body.replacen(breadcrumb, "[[首页|学习路径]]\n\n", 1);
        topics.push((name, body, second));
    }

    // Missing or unknown markers, a marker without its page guide, and a
    // third-layout note mixed with older content are not accepted layouts.
    let mut bad = manifest.clone();
    bad.as_object_mut().unwrap().remove("page_guide");
    fs::write(&path, bad.to_string()).unwrap();
    assert!(vault::verify(&projected, &output).is_err());
    bad = manifest.clone();
    bad["page_guide"] = json!("unknown");
    fs::write(&path, bad.to_string()).unwrap();
    assert!(vault::verify(&projected, &output).is_err());
    fs::remove_file(&guide_path).unwrap();
    bad = manifest.clone();
    bad["files"].as_object_mut().unwrap().remove("按页阅读.md");
    fs::write(&path, bad.to_string()).unwrap();
    assert!(vault::verify(&projected, &output).is_err());
    fs::write(&guide_path, &guide).unwrap();
    let mixed_home = home.replacen(index, "", 1);
    fs::write(&home_path, &mixed_home).unwrap();
    bad = manifest.clone();
    bad["files"]["首页.md"] = json!(hash(mixed_home.as_bytes()));
    fs::write(&path, bad.to_string()).unwrap();
    assert!(vault::verify(&projected, &output).is_err());
    fs::write(&home_path, &home).unwrap();
    let (topic_name, topic_body, second_body) = &topics[0];
    let topic_path = output.join(topic_name);
    fs::write(&topic_path, second_body).unwrap();
    bad = manifest.clone();
    bad["files"][*topic_name] = json!(hash(second_body.as_bytes()));
    fs::write(&path, bad.to_string()).unwrap();
    assert!(vault::verify(&projected, &output).is_err());
    fs::write(topic_path, topic_body).unwrap();
    fs::write(output.join("额外.md"), "额外文件").unwrap();
    fs::write(&path, manifest.to_string()).unwrap();
    assert!(vault::verify(&projected, &output).is_err());
    fs::remove_file(output.join("额外.md")).unwrap();
    vault::verify(&projected, &output).unwrap();

    // Restore the second layout by hand: drop the guide file, marker and hash,
    // the home page index paragraph, and the two topic source-page breadcrumbs,
    // then recompute the remaining hashes.
    let second_home = home.replacen(index, "", 1);
    fs::write(&home_path, &second_home).unwrap();
    let mut second = manifest.clone();
    second["files"]["首页.md"] = json!(hash(second_home.as_bytes()));
    for (name, _, body) in topics {
        fs::write(output.join(name), &body).unwrap();
        second["files"][name] = json!(hash(body.as_bytes()));
    }
    second["files"]
        .as_object_mut()
        .unwrap()
        .remove("按页阅读.md");
    second.as_object_mut().unwrap().remove("page_guide");
    fs::remove_file(&guide_path).unwrap();
    fs::write(&path, second.to_string()).unwrap();
    vault::verify(&projected, &output).unwrap();
    manifest = second;
    assert_eq!(manifest["risk_layout"], "physical_pages_v1");

    let risk = output.join("风险清单.md");
    let current = fs::read_to_string(&risk).unwrap();
    // This synthetic checkpoint has no isolated claims or historical failures.
    // Before the page view it ended in exactly one empty history section.
    let flat = format!("{current}## 原始失败、缺回执和未入库候选\n\n");
    fs::write(&risk, &flat).unwrap();
    manifest["files"]["风险清单.md"] = json!(hash(flat.as_bytes()));
    fs::write(&path, manifest.to_string()).unwrap();
    assert!(vault::verify(&projected, &output).is_err());
    manifest.as_object_mut().unwrap().remove("risk_layout");
    fs::write(&path, manifest.to_string()).unwrap();
    vault::verify(&projected, &output).unwrap();
    fs::write(&risk, &current).unwrap();
    manifest["files"]["风险清单.md"] = json!(hash(current.as_bytes()));
    fs::write(&path, manifest.to_string()).unwrap();
    assert!(vault::verify(&projected, &output).is_err());
    manifest["risk_layout"] = json!("unknown");
    fs::write(&path, manifest.to_string()).unwrap();
    assert!(vault::verify(&projected, &output).is_err());
}

#[test]
fn original_page_without_units_stays_visible_after_local_projection() {
    let (fixture, mut state) = checkpoint();
    let sha = state.input.candidates[0].page_sha.clone();
    state.input.sources.push(json!({
        "run": "fake",
        "scope": {"display_name":"合成来源", "source_sha256":hash(b"book")},
        "pages": [{"page":34,"sha":sha},{"page":40,"sha":hash(b"empty")},{"page":49,"sha":sha}]
    }));
    state.input.units = vec![
        json!({"run":"fake","page":34}),
        json!({"run":"fake","page":49}),
    ];
    let projected = local::project(&state, outline(&state).to_string().as_bytes()).unwrap();
    assert_eq!(projected.edition.as_ref().unwrap().missing_pages, [40]);
    let output = fixture.root.join("with-blank");
    vault::export(&projected, &fixture.work, &output).unwrap();
    let guide = fs::read_to_string(output.join("按页阅读.md")).unwrap();
    assert!(
        guide.contains("## 第 40 页 ^read-40\n\n**暂无正文** · [[风险清单#^p-40|查看本页风险]]")
    );
    let risks = fs::read_to_string(output.join("风险清单.md")).unwrap();
    assert!(risks.contains("## 第 40 页 ^p-40\n\n隔离主张 0 条 · 历史失败 0 次 · 未入库候选 0 条"));
    let home = fs::read_to_string(output.join("首页.md")).unwrap();
    assert!(home.contains("物理页 [[风险清单#^p-40|40]] 尚无正文"));
}

#[test]
fn local_outline_rejects_foreign_incomplete_and_unsafe_edits() {
    let (fixture, state) = checkpoint();
    let database = fs::read(fixture.work.join("draft.sqlite")).unwrap();
    let mut cases = Vec::new();
    let mut value = outline(&state);
    value["head"] = json!("stale");
    cases.push(value);
    value = outline(&state);
    value["job"] = json!("other");
    cases.push(value);
    value = outline(&state);
    value["topics"][0][2]
        .as_array_mut()
        .unwrap()
        .push(json!(24));
    cases.push(value);
    value = outline(&state);
    value["topics"][1][2].as_array_mut().unwrap().pop();
    cases.push(value);
    value = outline(&state);
    value["topics"][0][2]
        .as_array_mut()
        .unwrap()
        .push(json!(23));
    cases.push(value);
    value = outline(&state);
    value["groups"] = json!([[2, [[3, "duplicate", "名称相似不能证明重复"]]]]);
    cases.push(value);
    value = outline(&state);
    value["groups"] = json!([[22, [[23, "complement", "已归并来源不得再次归并"]]]]);
    cases.push(value);
    value = outline(&state);
    value["topics"][0][1] = json!("类别[注入](https://bad)");
    cases.push(value);
    value = outline(&state);
    value["topics"][0][1] = json!("类别\n基础");
    cases.push(value);
    value = outline(&state);
    value["topics"][1][1] = json!("类别的基础");
    cases.push(value);
    value = outline(&state);
    value["topics"][0][1] = json!("A 1");
    cases.push(value);
    value = outline(&state);
    value["body"] = json!("伪造正文");
    cases.push(value);
    value = outline(&state);
    value["topics"][1][3] = json!([2]);
    cases.push(value);
    for case in cases {
        rejected(&state, &case);
    }
    let mut supplemented = outline(&state);
    supplemented["groups"] = json!([[2, [[3, "complement", "同一对象的互补细节"]]]]);
    supplemented["topics"][0][2]
        .as_array_mut()
        .unwrap()
        .retain(|id| id.as_u64() != Some(3));
    let projected = local::project(&state, supplemented.to_string().as_bytes()).unwrap();
    assert_eq!(projected.roots[&1][0].0, 23);
    assert_eq!(projected.roots[&2][0].0, 3);
    let groups = &projected.coordination.as_ref().unwrap().groups;
    assert_eq!((groups[0].0, groups[0].1[0].0), (1, 23));
    assert_eq!((groups[1].0, groups[1].1[0].0), (2, 3));
    assert_eq!(
        fs::read(fixture.work.join("draft.sqlite")).unwrap(),
        database
    );
}
