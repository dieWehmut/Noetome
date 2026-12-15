use super::*;

// Synthetic local edition: key 2 is a cross-page duplicate member, key 4 is a
// parallel member, keys 2 and 7 are two runs on page 35, pages 38 and 39 are
// isolated-only and zero-candidate pages, and units repeat pages 34 and 35.
fn page_guide_state() -> State {
    let mut state = ready_state_for_vault_tests();
    state.input.candidates[0].page = 34;
    state.input.candidates[1].page = 35;
    state.input.candidates[2].page = 36;
    state.input.candidates[3].page = 36;
    state.input.candidates[4].page = 34;
    state.input.candidates[5].page = 38;
    state.input.candidates[6].page = 35;
    state.input.candidates[7].page = 34;
    state.input.units = vec![
        json!({"run":"fake-run","page":34,"unit_id":"unit-34-a","status":"confirmed"}),
        json!({"run":"fake-run","page":34,"unit_id":"unit-34-b","status":"confirmed"}),
        json!({"run":"fake-run","page":35,"unit_id":"unit-35-a","status":"confirmed"}),
        json!({"run":"fake-run","page":35,"unit_id":"unit-35-b","status":"confirmed"}),
        json!({"run":"fake-run","page":36,"unit_id":"unit-36","status":"confirmed"}),
        json!({"run":"fake-run","page":38,"unit_id":"unit-38","status":"failed"}),
        json!({"run":"fake-run","page":39,"unit_id":"unit-39","status":"confirmed"}),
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
        parallel: BTreeSet::from([4]),
        missing_pages: vec![38, 39],
    });
    state
}

fn citations(state: &State, key: usize) -> String {
    let item = state.item(key);
    let number = (key - 1) % state.input.candidates.len() + 1;
    state.claims[&key]
        .refs
        .iter()
        .map(|&slot| {
            format!(
                " [[来源索引#^{}|{}]]",
                proof_id(item, slot),
                citation_number(number, item, slot)
            )
        })
        .collect()
}

fn claim_line(state: &State, head: usize, key: usize, role: &str) -> String {
    format!(
        "- {}{}{}",
        role,
        concept(state, head, key),
        citations(state, key)
    )
}

pub(super) fn topic_block(state: &State, head: usize, claims: &[(usize, &str)]) -> String {
    let lines = claims
        .iter()
        .map(|&(key, role)| claim_line(state, head, key, role))
        .collect::<Vec<_>>()
        .join("\n");
    format!("**{}**\n\n{}\n\n", lesson(state, head), lines)
}

fn page_links(pages: &[usize]) -> String {
    pages
        .iter()
        .map(|n| format!("[[按页阅读#^read-{n}|{n}]]"))
        .collect::<Vec<_>>()
        .join(" · ")
}

#[test]
fn page_guide_lists_exact_claim_lines_by_page_topic_and_role() {
    let state = page_guide_state();
    assert_ne!(state.item(1).page, state.item(2).page);
    assert_eq!(state.item(2).page, state.item(7).page);
    assert_ne!(state.item(2).run, state.item(7).run);
    assert!(state.parallel(4));
    let notes = render(&state).unwrap();
    audit::check_notes(&state, &notes).unwrap();
    let guide = &notes["按页阅读.md"];
    assert!(guide.starts_with(&format!(
        "{}[[首页|学习路径]] · [[来源索引]] · [[风险清单]]\n\n",
        page("按页阅读")
    )));
    let expected = [
        format!(
            "## 第 34 页 ^read-34\n\n正文主张 2 条 · [[风险清单#^p-34|查看本页风险]]\n\n{}",
            topic_block(&state, 1, &[(1, ""), (8, "")])
        ),
        format!(
            "## 第 35 页 ^read-35\n\n正文主张 2 条\n\n{}{}",
            topic_block(&state, 1, &[(2, "重复来源 · ")]),
            topic_block(&state, 3, &[(7, "")])
        ),
        format!(
            "## 第 36 页 ^read-36\n\n正文主张 2 条\n\n{}",
            topic_block(&state, 3, &[(3, ""), (4, "同段对读 · ")])
        ),
        "## 第 38 页 ^read-38\n\n**暂无正文** · [[风险清单#^p-38|查看本页风险]]\n\n".into(),
        "## 第 39 页 ^read-39\n\n**暂无正文** · [[风险清单#^p-39|查看本页风险]]\n\n".into(),
    ]
    .concat();
    let start = guide.find("## 第 34 页 ^read-34").unwrap();
    assert_eq!(&guide[start..], expected);
    assert_eq!(guide.matches("## 第 34 页 ^read-34").count(), 1);

    let home = &notes["首页.md"];
    let guide_line = format!(
        "[[按页阅读]] · 物理页 {}\n\n",
        page_links(&[34, 35, 36, 38, 39])
    );
    let guide_at = home.find(&guide_line).unwrap();
    assert!(home.find("> **阅读缺口**").unwrap() < guide_at);
    assert!(guide_at < home.find("1. ").unwrap());
    assert_eq!(home.matches("[[按页阅读#^read-34|34]]").count(), 1);

    let topic1 = &notes[&format!("{}.md", topic(&state, 1))];
    assert!(topic1.starts_with(&format!(
        "{}[[首页|学习路径]] · 取材页 {}\n\n",
        page(&lesson_title(&state, 1)),
        page_links(&[34, 35])
    )));
    let topic3 = &notes[&format!("{}.md", topic(&state, 3))];
    assert!(topic3.starts_with(&format!(
        "{}[[首页|学习路径]] · 取材页 {}\n\n",
        page(&lesson_title(&state, 3)),
        page_links(&[35, 36])
    )));
    let manifest: Value = serde_json::from_str(&notes["对账.json"]).unwrap();
    assert_eq!(manifest["risk_layout"], json!("physical_pages_v1"));
    assert_eq!(manifest["page_guide"], json!("claim_links_v1"));
}

#[test]
fn page_guide_marks_empty_risk_isolated_and_zero_candidate_pages() {
    let state = page_guide_state();
    let notes = render(&state).unwrap();
    audit::check_notes(&state, &notes).unwrap();
    let guide = &notes["按页阅读.md"];
    let risks = &notes["风险清单.md"];
    assert!(
        risks.contains("## 第 34 页 ^p-34\n\n隔离主张 1 条 · 历史失败 0 次 · 未入库候选 0 条\n\n")
    );
    assert!(
        risks.contains("## 第 39 页 ^p-39\n\n隔离主张 0 条 · 历史失败 0 次 · 未入库候选 0 条\n\n")
    );
    assert!(guide.contains("正文主张 2 条 · [[风险清单#^p-34|查看本页风险]]\n\n"));
    assert!(
        guide
            .contains("## 第 38 页 ^read-38\n\n**暂无正文** · [[风险清单#^p-38|查看本页风险]]\n\n")
    );
    assert!(
        guide
            .contains("## 第 39 页 ^read-39\n\n**暂无正文** · [[风险清单#^p-39|查看本页风险]]\n\n")
    );
    for page in [35, 36] {
        assert!(!guide.contains(&format!("[[风险清单#^p-{page}|")));
    }
    assert!(!guide.contains(&state.stable_id(5)));
    assert!(!guide.contains(&state.stable_id(6)));
    assert!(!guide.contains(&state.item(5).name));
}

#[test]
fn page_guide_audit_rejects_cross_page_links_role_tampering_and_missing_topic_pages() {
    let state = page_guide_state();
    let notes = render(&state).unwrap();
    audit::check_notes(&state, &notes).unwrap();

    reject_edit(
        &state,
        "首页.md",
        "[[按页阅读#^read-34|34]]",
        "[[按页阅读#^read-35|35]]",
    );
    reject_edit(
        &state,
        "按页阅读.md",
        "## 第 34 页 ^read-34",
        "## 第 34 页 ^read-35",
    );
    reject_edit(&state, "按页阅读.md", "同段对读 · ", "互补 · ");
    let root = format!("- {}", concept(&state, 1, 1));
    reject_edit(
        &state,
        "按页阅读.md",
        &root,
        &format!("- 互补 · {}", concept(&state, 1, 1)),
    );
    let topic1 = format!("{}.md", topic(&state, 1));
    reject_edit(&state, &topic1, " · [[按页阅读#^read-35|35]]", "");
    reject_edit(
        &state,
        "按页阅读.md",
        "## 第 39 页 ^read-39\n\n**暂无正文** · [[风险清单#^p-39|查看本页风险]]\n\n",
        "",
    );
}

#[test]
fn verify_legacy_gaps_use_the_historic_unit_scope() {
    let mut state = page_guide_state();
    for row in &mut state.input.units {
        row["run"] = json!("fake-main");
    }
    for run in ["fake-main", "fake-overlap"] {
        let pages: Vec<_> = [34, 35, 36, 37, 38, 39]
            .iter()
            .map(|n| json!({"page":n,"sha":hash(b"fake")}))
            .collect();
        state.input.sources.push(json!({
            "run":run,"pages":pages,
            "scope":{"display_name":"合成来源","source_sha256":hash(b"book")}
        }));
    }
    let mut current = state.clone();
    current
        .edition
        .as_mut()
        .unwrap()
        .missing_pages
        .insert(0, 37);
    for layout in [Layout::Flat, Layout::RiskPages] {
        let old = render_layout(&state, layout).unwrap();
        assert!(!old.contains_key("按页阅读.md"));
        let folder = std::env::temp_dir().join(format!("legacy-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&folder).unwrap();
        for (name, body) in &old {
            files::write(&folder.join(name), body.as_bytes()).unwrap();
        }
        verify(&current, &folder).unwrap();
        for name in old.keys() {
            fs::remove_file(folder.join(name)).unwrap();
        }
        fs::remove_dir(folder).unwrap();
    }
    assert_eq!(current.edition.unwrap().missing_pages, [37, 38, 39]);
}
