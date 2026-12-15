//! 绑定回归：批准前后的计划、候选与只读依赖漂移都必须拒绝发布。

use super::*;
use crate::vault_model::APPROVAL_STALE;

const OPTICS: &str = "笔记/光学.md";
const MECHANICS: &str = "笔记/力学.md";

fn copied(base: &Path) -> PathBuf {
    let folder = base.join("changes");
    copy_tree(&fixture().join("candidates/edit-body"), &folder);
    folder
}

fn planned(base: &Path, root: &Path, candidate: &Path, tag: &str) -> (PathBuf, PathBuf) {
    let view = plans(base).join(format!("{tag}.plan.json"));
    plan(root, candidate, &view).expect("plan");
    let approval = plans(base).join(format!("{tag}.approval.json"));
    approve(root, &view, &approval).expect("approve");
    (view, approval)
}

fn check_dep(view: &Path, path: &str) {
    let view: PlanView = strict(&fs::read(view).expect("view")).expect("view");
    assert!(
        view.affected_paths.iter().any(|p| p.as_str() == path),
        "{path}"
    );
    assert!(
        view.entries.iter().all(|e| e.path.as_str() != path),
        "{path}"
    );
}

#[test]
fn hiding_a_read_only_dependency_in_the_plan_blocks_approval() {
    let (base, root) = fresh("binding-hidden");
    let view = plans(&base).join("hidden.plan.json");
    plan(&root, &fixture().join("candidates/edit-body"), &view).expect("plan");
    check_dep(&view, OPTICS);
    let original: PlanView = strict(&fs::read(&view).expect("view")).expect("view");
    let mut hidden = original.clone();
    hidden.affected_paths.retain(|p| p.as_str() != OPTICS);
    fs::write(&view, canonical(&hidden).unwrap()).expect("write view");
    let approval = base.join("hidden.approval.json");
    let failure = approve(&root, &view, &approval).expect_err("隐藏只读依赖必须拒绝批准");
    assert_eq!(failure.code(), "VAULT_INTEGRITY");
    assert!(!approval.exists());
}

#[test]
fn changed_candidate_summary_after_approval_is_refused_without_release() {
    let (base, root) = fresh("binding-summary");
    let candidate = copied(&base);
    let note = candidate.join(MECHANICS);
    let markdown = fs::read(&note).expect("note");
    let (_, approval) = planned(&base, &root, &candidate, "summary");
    let ops = candidate.join("operations.json");
    let mut record: serde_json::Value =
        serde_json::from_slice(&fs::read(&ops).expect("ops")).expect("json");
    record["summary"] = serde_json::json!("批准后改写说明");
    fs::write(&ops, canonical(&record).unwrap()).expect("write ops");
    assert_eq!(fs::read(&note).unwrap(), markdown, "不得改动 Markdown");
    let vault = snapshot(&root.join(VAULT));
    let failure = publish(&root, &approval).expect_err("候选说明变化必须拒绝");
    assert_eq!(failure.code(), "VAULT_SOURCE_CHANGED");
    assert_eq!(snapshot(&root.join(VAULT)), vault);
    assert_eq!(fs::read(&note).unwrap(), markdown);
    assert!(!root.join("releases").exists(), "拒绝时不得留下 release");
    let status = crate::vault_store::status(&root).expect("status");
    assert!(status.contains("还没有已发布版本"), "{status}");
}

#[test]
fn new_inbound_link_added_after_approval_is_refused_and_preserved() {
    let (base, root) = fresh("binding-inbound");
    let view = plans(&base).join("inbound.plan.json");
    plan(&root, &fixture().join("candidates/edit-body"), &view).expect("plan");
    check_dep(&view, OPTICS);
    let approval = plans(&base).join("inbound.approval.json");
    approve(&root, &view, &approval).expect("approve");
    let optics = root.join(VAULT).join(OPTICS);
    assert!(!fs::read_to_string(&optics).unwrap().contains("力学"));
    let human = "新引 [[力学]] 有效入链\n".as_bytes();
    fs::write(&optics, human).expect("manual link");
    let before = snapshot(&root.join(VAULT));
    let failure = publish(&root, &approval).expect_err("批准后新增有效入链必须拒绝");
    assert_eq!(failure.code(), APPROVAL_STALE);
    assert!(failure.to_string().contains(OPTICS), "{failure}");
    assert_eq!(fs::read(&optics).unwrap(), human);
    assert_eq!(snapshot(&root.join(VAULT)), before);
    assert!(!root.join("releases").exists(), "拒绝时不得留下 release");
}

#[test]
fn changed_rollback_dependency_after_approval_is_refused() {
    let (base, root) = fresh("binding-reverse");
    let candidate = copied(&base);
    let target = candidate.join(MECHANICS);
    let mut body = fs::read_to_string(&target).expect("target");
    body.push_str("\n新段落 ^part-1\n");
    fs::write(&target, body).expect("anchor");
    let (_, approval) = planned(&base, &root, &candidate, "before-reverse");
    publish(&root, &approval).expect("publish");
    let view = plans(&base).join("reverse.plan.json");
    rollback(&root, &view).expect("rollback plan");
    check_dep(&view, OPTICS);
    let reverse = plans(&base).join("reverse.approval.json");
    approve(&root, &view, &reverse).expect("approve rollback");
    let optics = root.join(VAULT).join(OPTICS);
    let human = "新段落链接 [[力学#^part-1]]\n".as_bytes();
    fs::write(&optics, human).expect("manual link");
    let before = snapshot(&root.join(VAULT));
    let failure = publish(&root, &reverse).expect_err("旧反向批准不得越过新依赖");
    assert_eq!(failure.code(), APPROVAL_STALE);
    assert!(failure.to_string().contains(OPTICS), "{failure}");
    assert_eq!(fs::read(&optics).unwrap(), human);
    assert_eq!(snapshot(&root.join(VAULT)), before);
    let status = crate::vault_store::status(&root).expect("status");
    assert!(status.contains("已发布 1 个版本"), "{status}");
    assert!(status.contains("待恢复：否"), "{status}");
}
