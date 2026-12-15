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
