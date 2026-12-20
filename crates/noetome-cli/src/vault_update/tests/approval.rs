//! B20-R03：发布中途的人工改写与第二份批准不得越过待恢复现场。

use super::*;

fn approval_id(path: &Path) -> String {
    crate::text::sha256(&fs::read(path).expect("approval bytes"))
}

fn assert_recovering(root: &Path) {
    let text = crate::vault_store::status(root).expect("status");
    assert!(text.contains("待恢复：是；needs_recovery。"), "{text}");
    assert_eq!(text.matches("status=pending").count(), 1, "{text}");
    assert!(text.contains("与上次生成稿的比较暂缓"), "{text}");
    assert!(!text.contains("status=published"), "{text}");
}

#[test]
fn manual_edit_at_checkpoint_zero_is_rejected_without_overwrite() {
    let (base, root) = fresh("approval-zero");
    let approval = publish_full(&base, &root, "edit-body");
    let target = root.join("vault").join("笔记/力学.md");
    let human = b"manual edit at checkpoint zero\n";
    let before = snapshot(&root.join("vault"));
    let failure = publish_inner(&root, &approval, |confirmed| {
        assert_eq!(confirmed, 0);
        fs::write(&target, human).expect("manual edit");
    })
    .expect_err("checkpoint 0 的人工改写必须拒绝");
    assert_eq!(failure.code(), crate::vault_model::APPROVAL_STALE);
    assert!(failure.to_string().contains("笔记/力学.md"), "{failure}");
    assert_eq!(fs::read(&target).expect("target"), human);
    let mut expected = before;
    expected.insert("笔记/力学.md".to_owned(), human.to_vec());
    assert_eq!(snapshot(&root.join("vault")), expected, "不得改动 vault");
    assert_recovering(&root);
}

#[test]
fn rename_linked_next_pending_edit_is_rejected_and_stays_refused() {
    let (base, root) = fresh("approval-one");
    let approval = publish_full(&base, &root, "rename-linked");
    let json: serde_json::Value =
        serde_json::from_slice(&fs::read(&approval).expect("approval")).expect("approval json");
    let entries = json["entries"].as_array().expect("entries").to_vec();
    assert_eq!(entries.len(), 3, "{entries:?}");
    assert_eq!(entries[1]["action"], "write", "{entries:?}");
    // 下一路径从批准文件的条目顺序取得，不写死具体路径。
    let next = entries[1]["path"].as_str().expect("next path").to_owned();
    let target = root.join("vault").join(&next);
    let human = b"manual edit to the next pending path\n";
    let mut calls = Vec::new();
    let mut after_edit = None;
    let failure = publish_inner(&root, &approval, |confirmed| {
        calls.push(confirmed);
        if confirmed == 1 {
            fs::write(&target, human).expect("manual edit");
            after_edit = Some(snapshot(&root.join("vault")));
        }
    })
    .expect_err("下一条待写路径被人工改写后必须拒绝");
    assert_eq!(calls, vec![0, 1]);
    assert_eq!(failure.code(), crate::vault_model::APPROVAL_STALE);
    assert!(failure.to_string().contains(&next), "{failure}");
    assert_eq!(fs::read(&target).expect("target"), human);
    assert_eq!(
        snapshot(&root.join("vault")),
        after_edit.expect("checkpoint 1")
    );
    let first = entries[0]["path"].as_str().expect("first path");
    assert_eq!(
        fs::read(root.join("vault").join(first)).expect("first entry"),
        fs::read(fixture().join("candidates/rename-linked").join(first)).expect("candidate")
    );
    let before_retry = snapshot(&root.join("vault"));
    publish_inner(&root, &approval, |_| {}).expect_err("重试也必须拒绝");
    assert_eq!(snapshot(&root.join("vault")), before_retry);
    assert_eq!(fs::read(&target).expect("target"), human);
    assert_recovering(&root);
}

#[test]
fn edit_after_confirmed_entry_is_not_published_and_retry_keeps_human() {
    let (base, root) = fresh("approval-written");
    let approval = publish_full(&base, &root, "edit-body");
    let target = root.join("vault").join("笔记/力学.md");
    let human = b"manual edit after the confirmed entry\n";
    let mut calls = Vec::new();
    let failure = publish_inner(&root, &approval, |confirmed| {
        calls.push(confirmed);
        if confirmed == 1 {
            fs::write(&target, human).expect("manual edit");
        }
    })
    .expect_err("已写条目被人工改写后不得标 published");
    assert_eq!(calls, vec![0, 1]);
    assert_eq!(failure.code(), "VAULT_COMMIT_MISMATCH");
    assert!(failure.to_string().contains("笔记/力学.md"), "{failure}");
    assert_eq!(fs::read(&target).expect("target"), human);
    let log = fs::read_to_string(
        root.join("releases")
            .join(approval_id(&approval))
            .join("commit.log"),
    )
    .expect("commit log");
    assert_eq!(log.lines().count(), 1, "{log}");
    assert!(log.contains("\"state\":\"written\""), "{log}");
    let status = crate::vault_store::status(&root).expect("status");
    assert!(status.contains("发布：还没有已发布版本"), "{status}");
    let before_retry = snapshot(&root.join("vault"));
    publish_inner(&root, &approval, |_| {}).expect_err("重试不得覆盖人工字节");
    assert_eq!(snapshot(&root.join("vault")), before_retry);
    assert_eq!(fs::read(&target).expect("target"), human);
    assert_recovering(&root);
}

#[test]
fn another_approval_cannot_open_a_second_release_while_one_is_pending() {
    let (base, root) = fresh("approval-second");
    let first = publish_full(&base, &root, "edit-body");
    let second = publish_full(&base, &root, "add-link");
    let target = root.join("vault").join("笔记/力学.md");
    publish_inner(&root, &first, |confirmed| {
        assert_eq!(confirmed, 0);
        fs::write(&target, "manual edit before recovery\n").expect("manual edit");
    })
    .expect_err("第一份批准应停在待恢复");
    let pending = crate::vault_store::status(&root).expect("status");
    assert!(pending.contains("needs_recovery"), "{pending}");
    assert!(pending.contains(&approval_id(&first)), "{pending}");
    assert_eq!(pending.matches("status=pending").count(), 1, "{pending}");

    let second_id = approval_id(&second);
    assert_ne!(second_id, approval_id(&first));
    let vault_before = snapshot(&root.join("vault"));
    let refused = publish_inner(&root, &second, |_| {}).expect_err("不得成为第二个 release");
    assert_eq!(refused.code(), "VAULT_PENDING");
    assert_eq!(
        crate::vault_store::status(&root).expect("status"),
        pending,
        "第二份批准不得改动待恢复状态"
    );
    assert_eq!(snapshot(&root.join("vault")), vault_before);
    assert!(!root.join("releases").join(&second_id).exists());
}
