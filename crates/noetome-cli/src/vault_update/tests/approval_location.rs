//! 批准与计划文件不得位于 Vault 内；拒绝时不得改动根目录或额外内容。
use super::*;

#[test]
fn approval_inside_vault_is_rejected_and_can_publish_once_outside() {
    let (base, root) = fresh("approval-location");
    let approval = publish_full(&base, &root, "edit-body");
    let vault = root.join(VAULT);
    let nested = vault.join("sub");
    fs::create_dir_all(&nested).unwrap();
    let inside = nested.join("approval.json");
    fs::copy(&approval, &inside).unwrap();

    let before_root = snapshot(&root);
    let before_original = fs::read(&approval).unwrap();
    let before_inside = fs::read(&inside).unwrap();
    assert_eq!(
        publish(&root, &inside).unwrap_err().code(),
        "VAULT_ARGUMENT"
    );
    assert_eq!(snapshot(&root), before_root);
    assert_eq!(fs::read(&approval).unwrap(), before_original);
    assert_eq!(fs::read(&inside).unwrap(), before_inside);

    let restored = base.join("restored-approval.json");
    fs::rename(&inside, &restored).unwrap();
    fs::remove_dir(&nested).unwrap();
    publish(&root, &restored).unwrap();
}

#[test]
fn plan_inside_vault_cannot_be_approved() {
    let (base, root) = fresh("plan-location");
    let plan_file = base.join("plan.json");
    plan(&root, &fixture().join("candidates/edit-body"), &plan_file).unwrap();
    let inside = root.join(VAULT).join("plan.json");
    fs::copy(&plan_file, &inside).unwrap();
    let approval = base.join("approval.json");
    let before = snapshot(&root);
    assert_eq!(
        approve(&root, &inside, &approval).unwrap_err().code(),
        "VAULT_ARGUMENT"
    );
    assert!(!approval.exists());
    assert_eq!(snapshot(&root), before);
}

#[test]
fn reviewed_decisions_inside_vault_are_rejected_and_can_approve_outside() {
    let (base, root, plan, decisions) = super::decisions::two();
    let bytes = serde_json::to_vec(&decisions).unwrap();
    let inside = root.join(VAULT).join("review-decisions.json");
    assert!(!inside.exists());
    fs::write(&inside, &bytes).unwrap();
    let approval = base.join("approval.json");
    let before = snapshot(&root);
    assert_eq!(
        approve_reviewed(&root, &plan, &inside, &approval)
            .unwrap_err()
            .code(),
        "VAULT_ARGUMENT"
    );
    assert!(!approval.exists());
    assert_eq!(snapshot(&root), before);

    let outside = base.join("review-decisions.json");
    fs::write(&outside, &bytes).unwrap();
    approve_reviewed(&root, &plan, &outside, &approval).unwrap();
    assert!(approval.exists());
}
