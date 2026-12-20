//! 模拟旧版只绑定写入及影响路径的计划。使用新行，不改原计划。
use super::*;
use crate::vault_model::APPROVAL_STALE;

const MECHANICS: &str = "笔记/力学.md";
const OPTICS: &str = "笔记/光学.md";

struct Legacy {
    base: PathBuf,
    root: PathBuf,
    view: PathBuf,
    approval: PathBuf,
}

fn legacy(tag: &str, all_managed: bool) -> Legacy {
    let (base, root) = fresh(tag);
    let source = plans(&base).join("source.json");
    let original = base.join("source-approval.json");
    plan(&root, &fixture().join("candidates/edit-body"), &source).unwrap();
    approve(&root, &source, &original).unwrap();

    let mut view: PlanView = strict(&fs::read(&source).unwrap()).unwrap();
    let mut approval: ApprovalRecord = strict(&fs::read(&original).unwrap()).unwrap();
    let store = VaultStore::open(&root).unwrap();
    let row = store.plan_record(&view.plan_id).unwrap().unwrap();
    let mut payload: PlanPayload = strict(row.payload_json.as_bytes()).unwrap();
    assert_eq!(payload.link_scope.as_deref(), Some("direct-v1"));
    payload.link_scope = None;
    let paths = if all_managed {
        store.author.managed()
    } else {
        let written = payload.entries.iter().map(|e| e.path.clone());
        let affected = payload.impacts.iter().map(|i| i.path.clone());
        let paths = written.chain(affected).collect::<BTreeSet<_>>();
        assert_eq!(paths, BTreeSet::from([MECHANICS.to_owned()]));
        paths
    };
    payload.stamps = store.stamps(&paths).unwrap();
    let json = canonical(&payload).unwrap();
    let id = store
        .insert_plan(&payload.kind, &json, &payload.created_at)
        .unwrap();
    assert_ne!(id, row.plan_id);
    assert_eq!(
        store
            .plan_record(&row.plan_id)
            .unwrap()
            .unwrap()
            .payload_json,
        row.payload_json
    );

    view.stamps = payload.stamps.clone();
    view.affected_paths = paths.into_iter().collect();
    view.plan_id = id.clone();
    view.plan_sha256 = id.clone();
    approval.stamps = payload.stamps;
    approval.plan_id = id.clone();
    approval.plan_sha256 = id;
    let plan_path = base.join("legacy.json");
    let approval_path = base.join("legacy-approval.json");
    fs::write(&plan_path, canonical(&view).unwrap()).unwrap();
    fs::write(&approval_path, canonical(&approval).unwrap()).unwrap();
    Legacy {
        base,
        root,
        view: plan_path,
        approval: approval_path,
    }
}

fn edit_optics_body(root: &Path) {
    let path = root.join(VAULT).join(OPTICS);
    let mut body = fs::read_to_string(&path).expect("optics");
    body.push_str("\n课堂补充：正文改写，原链接仍正确。\n");
    fs::write(&path, body).expect("edit optics");
}

#[test]
fn legacy_plan_approve_is_stale_after_a_read_only_neighbour_body_edit() {
    let legacy = legacy("legacy-approve", false);
    edit_optics_body(&legacy.root);
    let before = snapshot(&legacy.root.join(VAULT));
    let out = legacy.base.join("new-approval.json");
    let failure = approve(&legacy.root, &legacy.view, &out)
        .expect_err("旧版计划没有绑定只读邻居，批准必须报 stale");
    assert_eq!(failure.code(), APPROVAL_STALE);
    assert!(!out.exists(), "拒绝时不得写出批准文件");
    assert_eq!(
        snapshot(&legacy.root.join(VAULT)),
        before,
        "拒绝时不得改动 vault/"
    );
}

#[test]
fn legacy_approval_publish_is_stale_after_a_read_only_neighbour_body_edit() {
    let legacy = legacy("legacy-publish", false);
    edit_optics_body(&legacy.root);
    let before = snapshot(&legacy.root.join(VAULT));
    let failure = publish(&legacy.root, &legacy.approval)
        .expect_err("旧版批准没有绑定只读邻居，发布必须报 stale");
    assert_eq!(failure.code(), APPROVAL_STALE);
    assert_eq!(
        snapshot(&legacy.root.join(VAULT)),
        before,
        "拒绝时不得改动 vault/"
    );
    assert!(
        !legacy.root.join("releases").exists(),
        "拒绝时不得留下 release"
    );
    let status = crate::vault_store::status(&legacy.root).expect("status");
    assert!(status.contains("还没有已发布版本"), "{status}");
}

#[test]
fn legacy_plan_binding_every_managed_path_still_approves_and_publishes() {
    let legacy = legacy("legacy-all-managed", true);
    let approval = legacy.base.join("all.approval.json");
    approve(&legacy.root, &legacy.view, &approval).expect("旧版全量绑定应仍可批准");
    let summary = publish(&legacy.root, &approval).expect("旧版全量绑定应仍可发布");
    assert!(summary.contains("status=published"), "{summary}");
    assert_eq!(
        fs::read(legacy.root.join(VAULT).join(MECHANICS)).expect("mechanics"),
        fs::read(fixture().join("candidates/edit-body").join(MECHANICS)).expect("candidate")
    );
}

#[test]
fn a_legacy_approval_cannot_publish_from_inside_the_vault() {
    let old = legacy("legacy-internal", true);
    let source = old.root.join(VAULT).join("incoming");
    copy_tree(&fixture().join("candidates/edit-body"), &source);
    let mut record: ApprovalRecord = strict(&fs::read(&old.approval).unwrap()).unwrap();
    let store = VaultStore::open(&old.root).unwrap();
    let row = store.plan_record(&record.plan_id).unwrap().unwrap();
    let mut payload: PlanPayload = strict(row.payload_json.as_bytes()).unwrap();
    payload.source.root = absolute(&source).unwrap();
    record.source = payload.source.clone();
    record.plan_id = store
        .insert_plan(
            &payload.kind,
            &canonical(&payload).unwrap(),
            &payload.created_at,
        )
        .unwrap();
    record.plan_sha256 = record.plan_id.clone();
    drop(store);
    let internal = old.base.join("inside-source.json");
    fs::write(&internal, canonical(&record).unwrap()).unwrap();
    let before = snapshot(&old.root);
    assert_eq!(
        publish(&old.root, &internal).unwrap_err().code(),
        "VAULT_ARGUMENT"
    );
    assert_eq!(snapshot(&old.root), before);
}

#[test]
fn already_published_legacy_approval_reports_without_rewriting() {
    let old = legacy("legacy-published", true);
    publish(&old.root, &old.approval).unwrap();
    edit_optics_body(&old.root);
    let before = snapshot(&old.root);
    let summary = publish(&old.root, &old.approval).unwrap();
    assert!(summary.contains("已发布过"), "{summary}");
    assert_eq!(snapshot(&old.root), before);
    let store = VaultStore::open(&old.root).unwrap();
    assert_eq!(store.releases().unwrap().len(), 1);
}

#[test]
fn unknown_link_scope_never_inherits_the_old_fallback() {
    let old = legacy("legacy-scope", true);
    let view: PlanView = strict(&fs::read(&old.view).unwrap()).unwrap();
    let store = VaultStore::open(&old.root).unwrap();
    let row = store.plan_record(&view.plan_id).unwrap().unwrap();
    let mut payload: PlanPayload = strict(row.payload_json.as_bytes()).unwrap();
    payload.link_scope = Some("unknown".into());
    let err = super::super::legacy::require_link_scope(&store, &payload).unwrap_err();
    assert_eq!(err.code(), "VAULT_INTEGRITY");
}
