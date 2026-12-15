//! 本文只使用 B07 合成作者包和临时目录，禁止依赖真实作业。
use super::*;
use crate::vault_model::{APPROVAL_STALE, LINK_WOULD_BREAK, MANAGED_CONFLICT};

const SRC: &str = "笔记/光学.md";
const DST: &str = "笔记/力学.md";

fn prepare(base: &Path, root: &Path) -> PathBuf {
    fs::write(root.join(VAULT).join(DST), "原文甲。 ^part-1\n\n[[光学]]").unwrap();
    let folder = base.join("changes");
    copy_tree(&fixture().join("candidates/add-link"), &folder);
    fs::write(folder.join(SRC), "参考 [[力学#^part-1|原文]]。\n").unwrap();
    let view = base.join("view.json");
    plan(root, &folder, &view).unwrap();
    view
}

#[test]
fn unchanged_target_is_bound_even_when_the_anchor_survives() {
    for late in [false, true] {
        let (base, root) = fresh("wiki-stamp");
        let view = prepare(&base, &root);
        let approval = base.join("approve.json");
        if late {
            approve(&root, &view, &approval).unwrap();
        }
        let vault = root.join(VAULT);
        fs::write(vault.join(DST), "我的新解释。 ^part-1\n\n[[光学]]").unwrap();
        let before = snapshot(&vault);
        let failure = if late {
            publish(&root, &approval)
        } else {
            approve(&root, &view, &approval)
        }
        .unwrap_err();
        assert_eq!(failure.code(), APPROVAL_STALE);
        assert_eq!(approval.exists(), late);
        assert_eq!(snapshot(&vault), before);
    }
}

#[test]
fn a_new_incoming_link_must_not_be_broken_by_rollback() {
    let (base, root) = fresh("wiki-rollback");
    let folder = base.join("changes");
    copy_tree(&fixture().join("candidates/edit-body"), &folder);
    fs::write(folder.join(DST), "说明。 ^key\n\n[保留原声明](光学.md)\n").unwrap();
    let view = base.join("plan.json");
    let approval = base.join("approve.json");
    plan(&root, &folder, &view).unwrap();
    approve(&root, &view, &approval).unwrap();
    publish(&root, &approval).unwrap();
    let vault = root.join(VAULT);
    fs::write(vault.join(SRC), "我的新注释 [[力学#^key]]").unwrap();
    let before = snapshot(&vault);
    let reverse = base.join("reverse.json");
    assert_eq!(
        rollback(&root, &reverse).unwrap_err().code(),
        LINK_WOULD_BREAK
    );
    assert!(!reverse.exists());
    assert_eq!(before, snapshot(&vault));
}

#[test]
fn a_rename_must_not_take_over_a_personal_note() {
    let (base, root) = fresh("occupied");
    let vault = root.join(VAULT);
    fs::write(vault.join("笔记/几何光学.md"), "我的笔记").unwrap();
    let before = snapshot(&vault);
    let view = base.join("view.json");
    let error = plan(&root, &fixture().join("candidates/rename-linked"), &view).unwrap_err();
    assert_eq!(error.code(), MANAGED_CONFLICT);
    assert!(!view.exists());
    assert_eq!(before, snapshot(&vault));
}

#[test]
fn a_new_ambiguous_name_outside_the_managed_set_blocks_publication() {
    let (base, root) = fresh("other-name");
    let view = prepare(&base, &root);
    let approval = base.join("approve.json");
    approve(&root, &view, &approval).unwrap();
    let vault = root.join(VAULT);
    // 文件内容无需打开或解析。
    fs::write(vault.join("力学.md"), [0xff, 0x00]).unwrap();
    let before = snapshot(&vault);
    assert_eq!(
        publish(&root, &approval).unwrap_err().code(),
        LINK_WOULD_BREAK
    );
    assert_eq!(before, snapshot(&vault));
}

#[test]
fn approval_refuses_a_changed_candidate_or_incomplete_affected_paths() {
    for changed_bytes in [true, false] {
        let (base, root) = fresh("wiki-view");
        let view = prepare(&base, &root);
        if changed_bytes {
            fs::write(base.join("changes").join(SRC), "[[力学#^错]]").unwrap();
        } else {
            let mut body: PlanView = strict(&fs::read(&view).unwrap()).unwrap();
            body.affected_paths.clear();
            fs::write(&view, canonical(&body).unwrap()).unwrap();
        }
        let approval = base.join("approve.json");
        let before = snapshot(&root.join(VAULT));
        assert!(approve(&root, &view, &approval).is_err());
        assert!(!approval.exists());
        assert_eq!(before, snapshot(&root.join(VAULT)));
    }
}

#[test]
fn rollback_lists_only_the_note_with_a_real_link_delta() {
    let (base, root) = fresh("deltas");
    let candidate = base.join("pair");
    fs::create_dir_all(candidate.join("笔记")).unwrap();
    let ops = serde_json::json!({
        "policy": POLICY, "case_id": "pair", "summary": "两处正文，一处链接",
        "operations": [{"kind":"edit","path":SRC},{"kind":"edit","path":DST}]
    });
    fs::write(candidate.join("operations.json"), canonical(&ops).unwrap()).unwrap();
    fs::write(candidate.join(DST), "新段落。 ^a\n\n[光学](光学.md)\n").unwrap();
    fs::write(candidate.join(SRC), "新说明。[[力学#^a|相关段落]]\n").unwrap();
    let forward = base.join("forward.json");
    let reverse = base.join("reverse.json");
    let approval = base.join("forward-approval.json");
    plan(&root, &candidate, &forward).unwrap();
    approve(&root, &forward, &approval).unwrap();
    publish(&root, &approval).unwrap();
    rollback(&root, &reverse).unwrap();

    let read = |path: &Path| {
        let view: PlanView = strict(&fs::read(path).unwrap()).unwrap();
        assert_eq!(view.entries.len(), 2);
        let effects: Vec<_> = view
            .impacts
            .iter()
            .filter(|i| i.category == "link")
            .collect();
        assert_eq!(effects.len(), 1);
        assert_eq!(effects[0].path, SRC);
        effects[0].detail.clone()
    };
    let undo = read(&reverse);
    let apply = read(&forward);
    assert!(apply.contains("新增 [[力学#^a]]"), "{apply}");
    assert!(undo.contains("移除 [[力学#^a]]"), "{undo}");
}

#[test]
fn planning_and_approving_do_not_write_inside_the_vault_or_candidate() {
    let (base, root) = fresh("review-outputs");
    let folder = base.join("changes");
    copy_tree(&fixture().join("candidates/edit-body"), &folder);
    let plan_file = base.join("outside.json");
    plan(&root, &folder, &plan_file).unwrap();
    let vault = root.join(VAULT);
    fs::create_dir_all(vault.join(".obsidian")).unwrap();
    let destinations = [vault.join(".obsidian"), vault.clone(), folder.clone()];
    for dir in &destinations {
        let out = dir.join("operation.json");
        let before = snapshot(dir);
        assert!(plan(&root, &folder, &out).is_err());
        assert!(approve(&root, &plan_file, &out).is_err());
        assert_eq!(before, snapshot(dir));
    }
    let approval = base.join("allowed.json");
    approve(&root, &plan_file, &approval).unwrap();
    publish(&root, &approval).unwrap();
    let before = snapshot(&vault);
    assert!(rollback(&root, &vault.join("undo.json")).is_err());
    assert_eq!(snapshot(&vault), before);
}

#[test]
fn a_body_only_change_to_an_independent_note_does_not_invalidate_approval() {
    let (base, root) = fresh("independent");
    let target = root.join(VAULT).join(DST);
    fs::write(&target, "手写内容，已去掉原来的引用。").unwrap();
    let candidate = base.join("independent");
    copy_tree(&fixture().join("candidates/add-link"), &candidate);
    let ops = serde_json::json!({
        "policy": POLICY, "case_id":"independent", "summary":"只改一篇",
        "operations":[{"kind":"edit","path":SRC}]
    });
    fs::write(candidate.join("operations.json"), canonical(&ops).unwrap()).unwrap();
    fs::write(candidate.join(SRC), "另一组独立内容。").unwrap();
    let view = base.join("proposal.json");
    plan(&root, &candidate, &view).unwrap();
    let body: PlanView = strict(&fs::read(&view).unwrap()).unwrap();
    assert_eq!(body.affected_paths, [SRC]);
    let approval = base.join("approve.json");
    approve(&root, &view, &approval).unwrap();
    fs::write(&target, "新的个人内容。").unwrap();
    publish(&root, &approval).unwrap();
    assert_eq!(fs::read_to_string(&target).unwrap(), "新的个人内容。");
    assert_eq!(
        fs::read(root.join(VAULT).join(SRC)).unwrap(),
        fs::read(candidate.join(SRC)).unwrap()
    );
}

#[test]
fn a_new_same_name_note_in_an_unmanaged_subdirectory_blocks_approval_without_reading_it() {
    let (base, root) = fresh("approve-subdir-name");
    let view = prepare(&base, &root);
    let vault = root.join(VAULT);
    fs::create_dir_all(vault.join("个人")).unwrap();
    // 新计划之后、approve 之前出现同名非托管笔记；内容无需打开或解析。
    fs::write(vault.join("个人").join("力学.md"), [0xff, 0x00]).unwrap();
    let before = snapshot(&vault);
    let approval = base.join("approve.json");
    assert_eq!(
        approve(&root, &view, &approval).unwrap_err().code(),
        LINK_WOULD_BREAK
    );
    assert!(!approval.exists());
    assert_eq!(before, snapshot(&vault));
}
