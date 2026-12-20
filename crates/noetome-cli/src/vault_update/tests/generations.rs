//! 受管文件的最后生成版本随已完成的写入变化，不能只盯接管副本或最新一次发布。
use super::preplan::{NOTE, annotate, json};
use super::*;

fn setup(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
    let (base, root) = fresh(tag);
    let first = publish_full(&base, &root, "edit-body");
    publish(&root, &first).unwrap();
    let input = base.join("next");
    copy_tree(&fixture().join("candidates/edit-body"), &input);
    let path = input.join(NOTE);
    let mut text = fs::read_to_string(&path).unwrap();
    text.push_str("\n新一版的内容。\n");
    fs::write(&path, text).unwrap();
    (base, root, input)
}

#[test]
fn status_separates_the_adopted_baseline_from_each_last_publication() {
    let (_, root, _) = setup("status-baseline");
    let before = snapshot(&root);
    let text = crate::vault_store::status(&root).unwrap();
    assert!(
        text.contains("当前差异：1 项") && text.contains("与上次生成稿不同：0 项"),
        "{text}"
    );
    assert_eq!(snapshot(&root), before);
    fs::copy(
        fixture().join("baseline").join(NOTE),
        root.join(VAULT).join(NOTE),
    )
    .unwrap();
    let current = snapshot(&root);
    let text = crate::vault_store::status(&root).unwrap();
    assert!(
        text.contains("当前差异：0 项") && text.contains("与上次生成稿不同：1 项"),
        "{text}"
    );
    assert!(text.contains("笔记/力学.md 内容变化") && !text.contains("即已发布态"));
    assert_eq!(snapshot(&root), current);
}

#[test]
fn status_reports_missing_blocks_and_damage_without_guessing_a_clean_state() {
    let (_, root, _) = setup("status-links");
    fs::write(root.join(VAULT).join(NOTE), b"[[absent#^block]]\n").unwrap();
    let text = crate::vault_store::status(&root).unwrap();
    assert!(text.contains("0 条可解析，1 条待核"), "{text}");
    let row = VaultStore::open_readonly(&root)
        .unwrap()
        .releases()
        .unwrap()
        .pop()
        .unwrap();
    let record = root
        .join("releases")
        .join(row.release_id)
        .join(RELEASE_RECORD);
    fs::write(record, "{}").unwrap();
    let before = snapshot(&root);
    let text = crate::vault_store::status(&root).unwrap();
    assert!(
        text.contains("无法核实上次生成稿") && !text.contains("与上次生成稿不同：0 项"),
        "{text}"
    );
    assert_eq!(before, snapshot(&root));
}

#[test]
fn renamed_publication_is_visible_to_status_without_adopting_other_notes() {
    let (base, root) = fresh("status-rename");
    let approval = publish_full(&base, &root, "rename-linked");
    publish(&root, &approval).unwrap();
    let target = "笔记/几何光学.md";
    let path = root.join(VAULT).join(target);
    let other = root.join(VAULT).join("个人记录.md");
    fs::write(&other, [0xff]).unwrap();
    let check = |expected: &str, links: &str| {
        let before = snapshot(&root);
        let text = crate::vault_store::status(&root).unwrap();
        assert_eq!(snapshot(&root), before);
        assert!(text.contains(expected), "{text}");
        assert!(text.contains(links), "{text}");
        assert!(text.contains("无关内容：1 个（个人记录.md"), "{text}");
    };
    check("与上次生成稿不同：0 项", "1 条可解析，0 条待核");
    fs::write(&path, "我的注释 [[缺少的解释]]").unwrap();
    check("笔记/几何光学.md 内容变化", "1 条可解析，1 条待核");
    let input = base.join("unapproved");
    copy_tree(&fixture().join("candidates/edit-body"), &input);
    let mut ops = json(&input.join(OPERATIONS_FILE));
    ops["operations"][0]["path"] = target.into();
    fs::rename(input.join(NOTE), input.join(target)).unwrap();
    fs::write(
        input.join(OPERATIONS_FILE),
        serde_json::to_vec(&ops).unwrap(),
    )
    .unwrap();
    plan(&root, &input, &base.join("no.plan")).expect_err("status must not extend ownership");
    fs::rename(&path, base.join("kept.md")).unwrap();
    check("笔记/几何光学.md 缺失", "0 条可解析，1 条待核");
    fs::write(root.join(VAULT).join("笔记/光学.md"), "人工恢复的原名").unwrap();
    check("笔记/光学.md 重新出现", "0 条可解析，1 条待核");
}

#[test]
fn prior_publication_is_generated_even_after_an_unrelated_update() {
    let (base, root, input) = setup("gen-other");
    let second = publish_full(&base, &root, "add-link");
    publish(&root, &second).unwrap();
    let path = plans(&base).join("third.json");
    plan(&root, &input, &path).unwrap();
    assert!(json(&path).get("manual_edits").is_none());
    let approved = base.join("approval.json");
    approve(&root, &path, &approved).unwrap();
    publish(&root, &approved).unwrap();
    assert_eq!(
        fs::read(root.join(VAULT).join(NOTE)).unwrap(),
        fs::read(input.join(NOTE)).unwrap()
    );
}

#[test]
fn manual_restore_to_adopted_contents_is_an_edit_since_publication() {
    let (base, root, input) = setup("gen-restore");
    let note = root.join(VAULT).join(NOTE);
    let generated = fs::read(&note).unwrap();
    let second = publish_full(&base, &root, "add-link");
    publish(&root, &second).unwrap();
    let original = fs::read(fixture().join("baseline").join(NOTE)).unwrap();
    assert_ne!(original, generated);
    fs::write(&note, &original).unwrap();
    let path = plans(&base).join("new.json");
    plan(&root, &input, &path).unwrap();
    let value = json(&path);
    assert_eq!(
        value["manual_edits"],
        serde_json::json!([{
            "path":NOTE, "generation":1,"generated_sha256":sha256(&generated),
            "current_sha256":sha256(&original),
            "candidate_sha256":sha256(&fs::read(input.join(NOTE)).unwrap())
        }])
    );
    let out = base.join("refused.json");
    assert_eq!(
        approve(&root, &path, &out).unwrap_err().code(),
        "manual-review-required"
    );
    assert!(!out.exists());
    assert_eq!(fs::read(note).unwrap(), original);
}

#[test]
fn a_reviewed_update_becomes_the_origin_for_the_next_annotation() {
    let (base, root, input) = setup("gen-repeated-review");
    annotate(&root, NOTE);
    let first = plans(&base).join("first.json");
    plan(&root, &input, &first).unwrap();
    let view = json(&first);
    assert_eq!(view["manual_edits"][0]["generation"], 1);
    let approval = decisions::reviewed(&base, &root, &first, &decisions::choices(&view)).unwrap();
    publish(&root, &approval).unwrap();
    let saved = base.join("old.approval");
    fs::rename(approval, &saved).unwrap();
    let latest = fs::read(input.join(NOTE)).unwrap();
    let current = annotate(&root, NOTE);
    let next = plans(&base).join("next.json");
    plan(&root, &fixture().join("candidates/edit-body"), &next).unwrap();
    let second = json(&next);
    let edit = &second["manual_edits"][0];
    assert_eq!(edit["generation"], 2);
    assert_eq!(edit["generated_sha256"], sha256(&latest));
    assert_eq!(edit["current_sha256"], sha256(&current));
    let mut keep = decisions::choices(&second);
    keep["decisions"][0]["decision"] = serde_json::json!("keep");
    assert_eq!(
        decisions::reviewed(&base, &root, &next, &keep)
            .unwrap_err()
            .code(),
        "manual-review-kept"
    );
    let before = snapshot(&root);
    assert!(publish(&root, &saved).unwrap().contains("已发布过"));
    assert_eq!(snapshot(&root), before);
    assert_eq!(fs::read(root.join(VAULT).join(NOTE)).unwrap(), current);
}

#[test]
fn successful_rollback_is_a_new_generation_and_later_edits_are_protected() {
    let (base, root, input) = setup("gen-rollback");
    let reverse = plans(&base).join("rb.json");
    let approved = base.join("reverse.approval");
    rollback(&root, &reverse).unwrap();
    approve(&root, &reverse, &approved).unwrap();
    publish(&root, &approved).unwrap();
    let clean = plans(&base).join("clean.json");
    plan(&root, &input, &clean).unwrap();
    assert!(json(&clean).get("manual_edits").is_none());
    approve(&root, &clean, &base.join("clean.approval")).unwrap();
    let original = fs::read(root.join(VAULT).join(NOTE)).unwrap();
    let current = annotate(&root, NOTE);
    let edited = plans(&base).join("edited.json");
    plan(&root, &input, &edited).unwrap();
    let value = json(&edited);
    assert_eq!(value["manual_edits"][0]["generation"], 2);
    assert_eq!(
        value["manual_edits"][0]["generated_sha256"],
        sha256(&original)
    );
    assert_eq!(value["manual_edits"][0]["current_sha256"], sha256(&current));
    assert_eq!(
        approve(&root, &edited, &base.join("refused"))
            .unwrap_err()
            .code(),
        "manual-review-required"
    );
    assert_eq!(
        rollback(&root, &base.join("rb-fail")).unwrap_err().code(),
        ROLLBACK_CONFLICT
    );
}
