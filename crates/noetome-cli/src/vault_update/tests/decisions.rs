//! 逐项决定的绑定、拒绝与发布重试。
use super::preplan::{NOTE, OTHER, annotate, json};
use super::*;
use serde_json::{Value, json};

pub(super) fn two() -> (PathBuf, PathBuf, PathBuf, Value) {
    let (base, root) = fresh("decisions");
    for name in [NOTE, OTHER] {
        annotate(&root, name);
    }
    let input = base.join("input");
    copy_tree(&fixture().join("candidates/edit-body"), &input);
    let ops = input.join(OPERATIONS_FILE);
    let mut updated = json(&ops);
    updated["operations"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind":"edit","path":OTHER}));
    fs::write(ops, serde_json::to_vec(&updated).unwrap()).unwrap();
    fs::copy(
        fixture().join("candidates/add-link").join(OTHER),
        input.join(OTHER),
    )
    .unwrap();
    let path = plans(&base).join("p.json");
    plan(&root, &input, &path).unwrap();
    let plan = json(&path);
    let decisions = choices(&plan);
    assert_eq!(decisions["decisions"].as_array().unwrap().len(), 2);
    (base, root, path, decisions)
}

pub(super) fn choices(plan: &Value) -> Value {
    let list: Vec<_> = plan["manual_edits"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .map(|item| {
            json!({"path":item["path"],"current_sha256":item["current_sha256"],
            "candidate_sha256":item["candidate_sha256"],"decision":"replace"})
        })
        .collect();
    json!({"policy":"managed-vault-review-v1","plan_sha256":plan["plan_sha256"],"decisions":list})
}

pub(super) fn reviewed(
    base: &Path,
    root: &Path,
    plan: &Path,
    input: &Value,
) -> Result<PathBuf, ProjectError> {
    let decisions = base.join("意见.json");
    fs::write(&decisions, serde_json::to_vec_pretty(&input).unwrap()).unwrap();
    let approval = base.join("a.approval.json");
    approve_reviewed(root, plan, &decisions, &approval)?;
    Ok(approval)
}

#[test]
fn rejects_missing_duplicate_and_unrelated_choices_and_wrong_digests() {
    let (base, root, plan, good) = two();
    let before = snapshot(&root);
    let mut mutations = Vec::new();
    for pointer in [
        "/policy",
        "/plan_sha256",
        "/decisions/0/path",
        "/decisions/1/current_sha256",
        "/decisions/1/candidate_sha256",
        "/decisions/1/decision",
    ] {
        let mut input = good.clone();
        *input.pointer_mut(pointer).unwrap() = json!("incorrect");
        mutations.push(input);
    }
    let mut extra = good.clone();
    extra["forced"] = json!(true);
    mutations.push(extra);
    for items in [
        json!([]),
        json!([good["decisions"][0]]),
        json!([good["decisions"][0], good["decisions"][0]]),
        json!([
            good["decisions"][0],
            good["decisions"][1],
            good["decisions"][1]
        ]),
    ] {
        let mut input = good.clone();
        input["decisions"] = items;
        mutations.push(input);
    }
    for input in mutations {
        assert_eq!(
            reviewed(&base, &root, &plan, &input).unwrap_err().code(),
            "manual-review-invalid"
        );
        assert!(!base.join("a.approval.json").exists());
    }
    let next = base.join("second.json");
    super::plan(&root, &base.join("input"), &next).unwrap();
    assert_ne!(json(&next)["plan_id"], good["plan_sha256"]);
    let snap_after_plan = snapshot(&root);
    assert_eq!(
        reviewed(&base, &root, &next, &good).unwrap_err().code(),
        "manual-review-invalid"
    );
    assert_eq!(snap_after_plan, snapshot(&root));
    assert_eq!(
        before.get(&format!("vault/{NOTE}")),
        snap_after_plan.get(&format!("vault/{NOTE}"))
    );
}

#[test]
fn keep_only_records_the_hold_and_allows_an_independent_replan() {
    let (base, root, plan, mut input) = two();
    let before = snapshot(&root);
    input["decisions"][0]["decision"] = json!("keep");
    assert_eq!(
        reviewed(&base, &root, &plan, &input).unwrap_err().code(),
        "manual-review-kept"
    );
    let mut expected = before.clone();
    let database = "control/vault.sqlite";
    let actual = snapshot(&root);
    assert_ne!(actual[database], expected[database]);
    expected.insert(database.to_owned(), actual[database].clone());
    assert_eq!(actual, expected);
    let store = VaultStore::open_readonly(&root).unwrap();
    assert_eq!(
        manual::require_open(&store, input["plan_sha256"].as_str().unwrap())
            .unwrap_err()
            .code(),
        "manual-review-kept"
    );
    let decisions: manual::Decisions = serde_json::from_value(input.clone()).unwrap();
    let saved = canonical(&decisions).unwrap();
    let event = store
        .plan_record(&sha256(saved.as_bytes()))
        .unwrap()
        .unwrap();
    assert_eq!(event.kind, "managed-vault-kept-choices-v1");
    assert_eq!(event.payload_json, saved);
    drop(store);
    assert!(!base.join("a.approval.json").exists());
    let other = publish_full(&base, &root, "replace-attachment");
    publish(&root, &other).unwrap();
    for name in [NOTE, OTHER] {
        let file = format!("vault/{name}");
        assert_eq!(fs::read(root.join(&file)).unwrap(), before[&file]);
    }
}

#[test]
fn submitting_keep_cancels_all_unpublished_approvals_for_that_plan() {
    let (base, root, plan, all) = two();
    let first = reviewed(&base, &root, &plan, &all).unwrap();
    let second = base.join("second.approval.json");
    let decisions = base.join("意见.json");
    approve_reviewed(&root, &plan, &decisions, &second).unwrap();
    let old = base.join("archived.json");
    fs::rename(&first, &old).unwrap();
    let mut keep = all.clone();
    keep["decisions"][1]["decision"] = json!("keep");
    let before = snapshot(&root.join(VAULT));
    assert_eq!(
        reviewed(&base, &root, &plan, &keep).unwrap_err().code(),
        "manual-review-kept"
    );
    let after_hold = snapshot(&root);
    for file in [&old, &second] {
        assert_eq!(
            publish(&root, file).unwrap_err().code(),
            "manual-review-kept"
        );
    }
    assert_eq!(
        reviewed(&base, &root, &plan, &all).unwrap_err().code(),
        "manual-review-kept"
    );
    assert!(!first.exists());
    assert_eq!(snapshot(&root), after_hold);
    assert_eq!(snapshot(&root.join(VAULT)), before);
    let fresh = base.join("another.plan");
    super::plan(&root, &base.join("input"), &fresh).unwrap();
    assert_eq!(
        reviewed(&base, &root, &fresh, &all).unwrap_err().code(),
        "manual-review-invalid"
    );
    let new = reviewed(&base, &root, &fresh, &choices(&json(&fresh))).unwrap();
    publish(&root, &new).unwrap();
}

#[test]
fn keep_retires_other_plans_for_the_same_annotation_but_not_independent_updates() {
    let (base, root, first, all) = two();
    let replace = reviewed(&base, &root, &first, &all).unwrap();
    let old = base.join("old.json");
    fs::rename(replace, &old).unwrap();
    let independent = publish_full(&base, &root, "replace-attachment");
    let before = snapshot(&root.join(VAULT));

    // A second plan writes only ONE of the two files. The first approval also
    // writes that file, so it must no longer be publishable as a batch.
    let second = base.join("only-note.plan");
    plan(&root, &fixture().join("candidates/edit-body"), &second).unwrap();
    let mut keep = choices(&json(&second));
    assert_eq!(keep["decisions"][0]["path"], NOTE);
    keep["decisions"][0]["decision"] = json!("keep");
    assert_eq!(
        reviewed(&base, &root, &second, &keep).unwrap_err().code(),
        "manual-review-kept"
    );
    let held = snapshot(&root);
    assert_eq!(
        publish(&root, &old).unwrap_err().code(),
        "manual-review-kept"
    );
    assert_eq!(
        reviewed(&base, &root, &first, &all).unwrap_err().code(),
        "manual-review-kept"
    );
    assert_eq!(snapshot(&root), held);
    assert_eq!(snapshot(&root.join(VAULT)), before);
    publish(&root, &independent).unwrap();
    assert_eq!(fs::read(root.join(VAULT).join(NOTE)).unwrap(), before[NOTE]);

    let fresh = base.join("fresh.plan");
    plan(&root, &base.join("input"), &fresh).unwrap();
    let approval = reviewed(&base, &root, &fresh, &choices(&json(&fresh))).unwrap();
    publish(&root, &approval).unwrap();
    assert_eq!(
        fs::read(root.join(VAULT).join(NOTE)).unwrap(),
        fs::read(base.join("input").join(NOTE)).unwrap()
    );
}

#[test]
fn keep_does_not_retire_prior_reviews_of_the_other_file_in_the_same_decision_list() {
    let (base, root, joint, mut decisions) = two();
    let other = base.join("other.plan");
    plan(&root, &fixture().join("candidates/add-link"), &other).unwrap();
    let replace = choices(&json(&other));
    assert_eq!(replace["decisions"][0]["path"], OTHER);
    let approved = reviewed(&base, &root, &other, &replace).unwrap();
    let old = base.join("other.approval");
    fs::rename(approved, &old).unwrap();
    let before = fs::read(root.join(VAULT).join(NOTE)).unwrap();
    let note = decisions["decisions"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|item| item["path"] == NOTE)
        .unwrap();
    note["decision"] = json!("keep");
    assert_eq!(
        reviewed(&base, &root, &joint, &decisions)
            .unwrap_err()
            .code(),
        "manual-review-kept"
    );
    publish(&root, &old).unwrap();
    assert_eq!(fs::read(root.join(VAULT).join(NOTE)).unwrap(), before);
    assert_eq!(
        fs::read(root.join(VAULT).join(OTHER)).unwrap(),
        fs::read(fixture().join("candidates/add-link").join(OTHER)).unwrap()
    );
}

#[test]
fn an_invalid_keep_file_does_not_cancel_an_existing_approval() {
    let (base, root, plan, mut input) = two();
    let approval = reviewed(&base, &root, &plan, &input).unwrap();
    let before = snapshot(&root);
    input["decisions"][0]["decision"] = json!("keep");
    input["decisions"][1]["current_sha256"] = json!("bad");
    let source = base.join("bad.json");
    fs::write(&source, serde_json::to_vec(&input).unwrap()).unwrap();
    assert_eq!(
        approve_reviewed(&root, &plan, &source, &base.join("refused"))
            .unwrap_err()
            .code(),
        "manual-review-invalid"
    );
    assert_eq!(before, snapshot(&root));
    publish(&root, &approval).unwrap();
}

#[test]
fn cannot_hide_manual_edits_or_forge_an_approval_by_rewriting_its_json() {
    let (base, root, plan, input) = two();
    let mut bad: PlanView = strict(&fs::read(&plan).unwrap()).unwrap();
    bad.manual_edits.clear();
    let fake = base.join("altered.json");
    fs::write(&fake, canonical(&bad).unwrap()).unwrap();
    assert!(approve(&root, &fake, &base.join("approval")).is_err());
    let good = reviewed(&base, &root, &plan, &input).unwrap();
    let before = snapshot(&root);
    let original: ApprovalRecord = strict(&fs::read(&good).unwrap()).unwrap();
    let mut missing = original.clone();
    missing.reviewed = None;
    fs::write(&fake, canonical(&missing).unwrap()).unwrap();
    assert_eq!(
        publish(&root, &fake).unwrap_err().code(),
        "manual-review-required"
    );
    let mut changed = original;
    changed.created_at.push('0');
    fs::write(&fake, canonical(&changed).unwrap()).unwrap();
    assert_eq!(
        publish(&root, &fake).unwrap_err().code(),
        "manual-review-invalid"
    );
    assert_eq!(snapshot(&root), before);
    publish(&root, &good).unwrap();
    let after = snapshot(&root);
    assert!(publish(&root, &good).unwrap().contains("已发布过"));
    assert_eq!(snapshot(&root), after);
}

#[test]
fn changes_after_an_explicit_choice_are_still_stale() {
    let (base, root, plan, input) = two();
    let good = reviewed(&base, &root, &plan, &input).unwrap();
    annotate(&root, OTHER);
    let before = snapshot(&root);
    assert_eq!(publish(&root, &good).unwrap_err().code(), "approval-stale");
    assert_eq!(snapshot(&root), before);
}

#[test]
fn reviewed_approval_resumes_after_one_written_entry_with_original_decisions() {
    let (base, root, plan, input) = two();
    let good = reviewed(&base, &root, &plan, &input).unwrap();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "vault_update::tests::crash_worker", "--ignored"])
        .env("NOETOME_VAULT_CRASH_ROOT", &root)
        .env("NOETOME_VAULT_CRASH_APPROVAL", &good)
        .env("NOETOME_VAULT_CRASH_AFTER_ENTRIES", "1")
        .status()
        .unwrap();
    assert!(!status.success());
    assert!(
        crate::vault_store::status(&root)
            .unwrap()
            .contains("needs_recovery")
    );
    let pending = snapshot(&root);
    let mut bad: ApprovalRecord = strict(&fs::read(&good).unwrap()).unwrap();
    bad.reviewed = None;
    let fake = base.join("bad.json");
    fs::write(&fake, canonical(&bad).unwrap()).unwrap();
    assert!(publish(&root, &fake).is_err());
    assert_eq!(pending, snapshot(&root));
    let id = release_id(&publish(&root, &good).unwrap());
    assert_eq!(
        fs::read_to_string(root.join("releases").join(&id).join(RELEASE_LOG))
            .unwrap()
            .lines()
            .count(),
        2
    );
    for name in [NOTE, OTHER] {
        assert_eq!(
            fs::read(root.join(VAULT).join(name)).unwrap(),
            fs::read(base.join("input").join(name)).unwrap()
        );
    }
    rollback(&root, &base.join("reverse")).unwrap();
}
