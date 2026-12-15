use super::*;

// Synthetic local edition: candidate 7 keeps two independent body claims
// (keys 7 and 15) and one isolated split (key 23); candidate 2 is a
// cross-page overlap member, candidate 4 a parallel member with a second
// qualifying evidence, and page 36 has no body.
fn split_guide_state() -> State {
    let mut state = ready_state_for_vault_tests();
    let total = state.input.candidates.len();

    state.input.candidates[1].page = 35;
    state.input.units = vec![
        json!({"run":"fake-overlap","page":35,"unit_id":"unit-2","status":"confirmed"}),
        json!({"run":"fake-main","page":36,"unit_id":"unit-3","status":"confirmed"}),
        json!({"run":"fake-overlap","page":34,"unit_id":"unit-1","status":"confirmed"}),
        json!({"run":"fake-main","page":34,"unit_id":"unit-4","status":"confirmed"}),
    ];

    let mut extra = state.input.candidates[3].evidence[0].clone();
    extra.id = "fake-3-qualifies".into();
    extra.quote = "frees water molecules".into();
    extra.start = 10;
    extra.end = 10 + extra.quote.len();
    extra.relation = "qualifies".into();
    state.input.candidates[3].evidence.push(extra);
    state.claims.get_mut(&4).unwrap().refs = vec![1, 2];

    let mut split = state.claims[&7].clone();
    split.detail =
        "蛋白质由氨基酸组成，这是拆分后的第二条主张详解，用于验证按页清单保留精确主张编号。".into();
    state.claims.insert(7 + total, split);
    state
        .roots
        .get_mut(&7)
        .unwrap()
        .push((7 + total, Kind::Complement, "同候选拆分成员".into()));

    let mut isolated = state.claims[&7].clone();
    isolated.detail = "蛋白质由氨基酸组成，这是拆分后被隔离的主张，不应出现在按页清单正文。".into();
    state.claims.insert(7 + 2 * total, isolated);
    state.risks.insert(7 + 2 * total, "合成拆分隔离".into());

    state.edition = Some(local::Edition {
        digest: "fake-split-guide".into(),
        titles: BTreeMap::from([
            (1, state.item(1).name.clone()),
            (3, state.item(3).name.clone()),
        ]),
        confirmed_packets: 1,
        total_packets: 2,
        confirmed_groups: 2,
        held: BTreeSet::new(),
        parallel: BTreeSet::from([4]),
        missing_pages: vec![36],
    });
    state
}

#[test]
fn page_guide_counts_split_members_and_exact_citations() {
    let state = split_guide_state();
    let notes = render(&state).unwrap();
    audit::check_notes(&state, &notes).unwrap();

    let manifest: Value = serde_json::from_str(&notes["对账.json"]).unwrap();
    assert_eq!(manifest["partial"], 1);
    assert_eq!(manifest["covered"], 6);
    assert_eq!(manifest["risk_layout"], json!("physical_pages_v1"));
    assert_eq!(manifest["page_guide"], json!("claim_links_v1"));

    let home = &notes["首页.md"];
    let gap = "尚无正文。请结合原书和[[风险清单]]阅读。\n\n";
    let start = home.find(gap).unwrap() + gap.len();
    let list = format!("1. {}", lesson(&state, 1));
    let end = home.find(&list).unwrap();
    assert_eq!(
        &home[start..end],
        "[[按页阅读]] · 物理页 [[按页阅读#^read-34|34]] · [[按页阅读#^read-35|35]] · [[按页阅读#^read-36|36]]\n\n"
    );

    for (head, links) in [
        (1, "[[按页阅读#^read-34|34]] · [[按页阅读#^read-35|35]]"),
        (3, "[[按页阅读#^read-34|34]]"),
    ] {
        let note = &notes[&format!("{}.md", topic(&state, head))];
        let header = page(&lesson_title(&state, head));
        assert!(note.starts_with(&format!("{header}[[首页|学习路径]] · 取材页 {links}\n\n")));
    }

    let risks = &notes["风险清单.md"];
    assert!(
        risks.contains("## 第 34 页 ^p-34\n\n隔离主张 3 条 · 历史失败 0 次 · 未入库候选 0 条\n\n")
    );
    assert!(risks.contains("**隔离 23**"));

    let guide = notes.get("按页阅读.md").expect("缺少按页阅读.md");
    let rest = guide
        .strip_prefix(&page("按页阅读"))
        .expect("按页阅读页眉不符");
    let rest = rest
        .strip_prefix("[[首页|学习路径]] · [[来源索引]] · [[风险清单]]\n\n")
        .expect("按页阅读导航不符");
    let at = rest.find("## 第 34 页 ^read-34\n\n").unwrap();
    assert!(at >= 2, "按页阅读缺少说明段");
    let expected = [
        "## 第 34 页 ^read-34\n\n正文主张 6 条 · [[风险清单#^p-34|查看本页风险]]\n\n".into(),
        page_guide::topic_block(&state, 1, &[(1, ""), (8, "")]),
        page_guide::topic_block(
            &state,
            3,
            &[(3, ""), (4, "同段对读 · "), (7, ""), (15, "互补 · ")],
        ),
        "## 第 35 页 ^read-35\n\n正文主张 1 条\n\n".into(),
        page_guide::topic_block(&state, 1, &[(2, "重复来源 · ")]),
        "## 第 36 页 ^read-36\n\n**暂无正文** · [[风险清单#^p-36|查看本页风险]]\n\n".into(),
    ]
    .concat();
    assert_eq!(&rest[at..], expected);
    assert_eq!(guide.matches("|〔7〕]]").count(), 2);
    assert!(guide.contains("|〔4·1〕]]"));
    assert!(guide.contains("|〔4·2〕]]"));
    assert!(!guide.contains(&state.stable_id(23)));
}

#[test]
fn page_guide_rejects_adjacent_evidence_and_member_target_edits() {
    let state = split_guide_state();
    reject_edit(
        &state,
        "按页阅读.md",
        &proof_id(state.item(4), 1),
        &proof_id(state.item(4), 2),
    );
    reject_edit(
        &state,
        "按页阅读.md",
        &proof_id(state.item(4), 1),
        &proof_id(state.item(3), 1),
    );
    reject_edit(
        &state,
        "按页阅读.md",
        &concept(&state, 3, 15),
        &concept(&state, 3, 7),
    );
    reject_edit(
        &state,
        "按页阅读.md",
        &concept(&state, 3, 15),
        &concept(&state, 3, 4),
    );
    reject_edit(&state, "按页阅读.md", "正文主张 6 条", "正文主张 5 条");
}
