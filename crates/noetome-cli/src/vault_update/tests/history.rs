//! 历史来源不可核实时保留现场；旧计划不能自证已经逐项审阅。
use super::preplan::{NOTE, annotate, json};
use super::*;
use crate::vault_store::{CONTROL, DATABASE};

fn db(root: &Path) -> rusqlite::Connection {
    rusqlite::Connection::open(root.join(CONTROL).join(DATABASE)).unwrap()
}

#[test]
fn missing_or_corrupt_publication_cannot_silently_fall_back_to_adoption() {
    for sql in [
        "DELETE FROM releases",
        "UPDATE releases SET status='lost'",
        "UPDATE releases SET approval_sha256='unknown'",
        "UPDATE releases SET entries_json=replace(entries_json,'written','pending')",
        "UPDATE releases SET sequence=3",
        "DELETE FROM plans",
    ] {
        let (base, root) = fresh("history-loss");
        let approval = publish_full(&base, &root, "edit-body");
        publish(&root, &approval).unwrap();
        db(&root).execute(sql, []).unwrap();
        let before = snapshot(&root);
        for path in ["new", "rb"] {
            let output = base.join(path);
            let result = if path == "new" {
                plan(&root, &fixture().join("candidates/rename-linked"), &output)
            } else {
                rollback(&root, &output)
            };
            assert!(result.is_err(), "{sql} {path}");
            assert_eq!(snapshot(&root), before, "{sql} {path}");
            assert!(!output.exists());
        }
    }
}

#[test]
fn an_incomplete_keep_cannot_reactivate_an_older_approval() {
    for kind in ["managed-vault-kept-choices-v1", "managed-vault-hold-v1"] {
        let (base, root) = fresh("lost-keep");
        annotate(&root, NOTE);
        let old = base.join("prior.plan");
        let new = base.join("later.plan");
        let input = fixture().join("candidates/edit-body");
        plan(&root, &input, &old).unwrap();
        let approval =
            decisions::reviewed(&base, &root, &old, &decisions::choices(&json(&old))).unwrap();
        let saved = base.join("prior.approval");
        fs::rename(approval, &saved).unwrap();
        let different = base.join("different");
        copy_tree(&input, &different);
        let path = different.join(NOTE);
        fs::write(
            &path,
            [fs::read(&path).unwrap(), b"\nRevision B\n".to_vec()].concat(),
        )
        .unwrap();
        plan(&root, &different, &new).unwrap();
        let mut keep = decisions::choices(&json(&new));
        assert_ne!(keep["plan_sha256"], json(&old)["plan_sha256"]);
        keep["decisions"][0]["decision"] = serde_json::json!("keep");
        assert_eq!(
            decisions::reviewed(&base, &root, &new, &keep)
                .unwrap_err()
                .code(),
            "manual-review-kept"
        );
        assert_eq!(
            db(&root)
                .execute("DELETE FROM plans WHERE kind=?1", [kind])
                .unwrap(),
            1
        );
        let before = snapshot(&root);
        assert_eq!(
            publish(&root, &saved).unwrap_err().code(),
            "VAULT_INTEGRITY",
            "{kind}"
        );
        assert_eq!(snapshot(&root), before);
    }
}

#[test]
fn reviewed_approval_needs_its_ledger_record_even_when_the_file_is_complete() {
    let (base, root) = fresh("history-receipt");
    annotate(&root, NOTE);
    let path = plans(&base).join("p.json");
    plan(&root, &fixture().join("candidates/edit-body"), &path).unwrap();
    let approval =
        decisions::reviewed(&base, &root, &path, &decisions::choices(&json(&path))).unwrap();
    assert_eq!(
        db(&root)
            .execute("DELETE FROM plans WHERE kind=?1", [manual::REVIEW_POLICY])
            .unwrap(),
        1
    );
    let before = snapshot(&root);
    assert_eq!(
        publish(&root, &approval).unwrap_err().code(),
        "manual-review-invalid"
    );
    assert_eq!(snapshot(&root), before);
}

#[test]
fn legacy_plan_with_no_manual_list_is_stale_when_it_would_replace_an_annotation() {
    let (base, root) = fresh("history-legacy");
    annotate(&root, NOTE);
    let path = plans(&base).join("p.json");
    plan(&root, &fixture().join("candidates/edit-body"), &path).unwrap();
    let mut view: PlanView = strict(&fs::read(&path).unwrap()).unwrap();
    let approval =
        decisions::reviewed(&base, &root, &path, &decisions::choices(&json(&path))).unwrap();
    let mut old: ApprovalRecord = strict(&fs::read(approval).unwrap()).unwrap();
    let store = VaultStore::open(&root).unwrap();
    let row = store.plan_record(&view.plan_sha256).unwrap().unwrap();
    let mut payload: PlanPayload = strict(row.payload_json.as_bytes()).unwrap();
    payload.manual_edits.clear();
    let id = store
        .insert_plan(
            &payload.kind,
            &canonical(&payload).unwrap(),
            &payload.created_at,
        )
        .unwrap();
    assert_ne!(id, view.plan_id);
    drop(store);
    view.manual_edits.clear();
    view.plan_id = id.clone();
    view.plan_sha256 = id.clone();
    old.plan_id = id.clone();
    old.plan_sha256 = id;
    old.reviewed = None;
    let old_plan = base.join("old-plan");
    let old_approval = base.join("old-approval");
    fs::write(&old_plan, canonical(&view).unwrap()).unwrap();
    fs::write(&old_approval, canonical(&old).unwrap()).unwrap();
    let before = snapshot(&root);
    assert_eq!(
        approve(&root, &old_plan, &base.join("unbound"))
            .unwrap_err()
            .code(),
        "approval-stale"
    );
    assert_eq!(
        publish(&root, &old_approval).unwrap_err().code(),
        "approval-stale"
    );
    assert_eq!(before, snapshot(&root));
}

#[test]
fn missing_current_and_deleted_candidate_require_explicit_nulls() {
    for case in ["edit-body", "rename-linked"] {
        let (base, root) = fresh("history-missing");
        let field = if case == "edit-body" {
            fs::remove_file(root.join(VAULT).join(NOTE)).unwrap();
            "current_sha256"
        } else {
            annotate(&root, preplan::OTHER);
            "candidate_sha256"
        };
        let path = plans(&base).join("p.json");
        plan(&root, &fixture().join("candidates").join(case), &path).unwrap();
        let good = decisions::choices(&json(&path));
        let mut missing = good.clone();
        assert!(
            missing["decisions"][0]
                .as_object_mut()
                .unwrap()
                .remove(field)
                .unwrap()
                .is_null()
        );
        assert_eq!(
            decisions::reviewed(&base, &root, &path, &missing)
                .unwrap_err()
                .code(),
            "manual-review-invalid"
        );
        let approval = decisions::reviewed(&base, &root, &path, &good).unwrap();
        publish(&root, &approval).unwrap();
        assert_eq!(
            fs::read(root.join(VAULT).join(NOTE)).unwrap(),
            fs::read(fixture().join("candidates").join(case).join(NOTE)).unwrap()
        );
    }
}
