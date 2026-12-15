//! 计划生成前已经存在的编辑、删除与附件替换都需要单独决定。
use super::*;

pub(super) const NOTE: &str = "笔记/力学.md";
pub(super) const OTHER: &str = "笔记/光学.md";

pub(super) fn annotate(root: &Path, name: &str) -> Vec<u8> {
    let file = root.join(VAULT).join(name);
    let mut data = fs::read(&file).unwrap();
    data.extend_from_slice("\n自己的笔记，请保留这行。📝\n".as_bytes());
    fs::write(file, &data).unwrap();
    data
}

pub(super) fn json(path: &Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn protected(name: &str, case: &str, deleted: bool) {
    let (base, root) = fresh("preplan");
    let target = root.join(VAULT).join(name);
    let generated = sha256(&fs::read(&target).unwrap());
    let current = if deleted {
        fs::remove_file(&target).unwrap();
        None
    } else {
        Some(sha256(&annotate(&root, name)))
    };
    let input = fixture().join("candidates").join(case);
    let candidate = fs::read(input.join(name)).ok().map(|v| sha256(&v));
    let before = snapshot(&root.join(VAULT));
    let path = plans(&base).join("plan.json");
    plan(&root, &input, &path).unwrap();
    let expected = serde_json::json!([{
        "path":name, "generation":0, "generated_sha256":generated,
        "current_sha256":current, "candidate_sha256":candidate
    }]);
    let view = json(&path);
    let approval = base.join("approval.json");
    let result = approve(&root, &path, &approval);
    assert_eq!(snapshot(&root.join(VAULT)), before);
    assert_eq!(view["manual_edits"], expected, "{case}");
    assert_eq!(result.unwrap_err().code(), "manual-review-required");
    assert!(!approval.exists());
}

#[test]
fn preplan_annotation_cannot_be_approved_in_bulk() {
    protected(NOTE, "edit-body", false);
}

#[test]
fn preplan_deleted_note_cannot_be_restored_in_bulk() {
    protected(NOTE, "edit-body", true);
}

#[test]
fn preplan_replaced_attachment_also_needs_a_decision() {
    protected("附件/光谱.png", "replace-attachment", false);
}

#[test]
fn preplan_rename_would_remove_an_annotated_original() {
    protected(OTHER, "rename-linked", false);
}

#[test]
fn preplan_changed_read_only_link_target_can_stay_untouched() {
    let (base, root) = fresh("preplan-unrelated");
    let personal = annotate(&root, OTHER);
    let approval = publish_full(&base, &root, "edit-body");
    publish(&root, &approval).unwrap();
    assert_eq!(fs::read(root.join(VAULT).join(OTHER)).unwrap(), personal);
}

#[test]
fn preplan_unchanged_candidate_is_not_a_write_even_when_annotated() {
    let (base, root) = fresh("preplan-noop");
    let personal = annotate(&root, OTHER);
    let candidate = base.join("input");
    copy_tree(&fixture().join("candidates/edit-body"), &candidate);
    fs::write(candidate.join(OTHER), &personal).unwrap();
    let ops = candidate.join(OPERATIONS_FILE);
    let mut changes = json(&ops);
    changes["operations"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({"kind":"edit","path":OTHER}));
    fs::write(ops, serde_json::to_vec(&changes).unwrap()).unwrap();
    let path = plans(&base).join("p.json");
    let approval = base.join("a.json");
    plan(&root, &candidate, &path).unwrap();
    assert!(json(&path).get("manual_edits").is_none());
    approve(&root, &path, &approval).unwrap();
    publish(&root, &approval).unwrap();
    assert_eq!(fs::read(root.join(VAULT).join(OTHER)).unwrap(), personal);
}
