//! 在隔离根重建旧版全量绑定的重命名。原计划和批准均保留。
use super::*;

const OLD: &str = "笔记/光学.md";
const SAFE: &str = "归档/普通/新主题.md";
const CONFIG: &str = "归档/.Obsidian/新主题.md";

fn older_rename() -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let base = scratch("legacy-config");
    let root = base.join("root");
    let package = base.join("package");
    let author = package.join("author.json");
    let mut spec = Author::parse(&fs::read(fixture().join("author.json")).unwrap()).unwrap();
    spec.notes.retain(|note| note.path == OLD);
    spec.resources.clear();
    spec.links.clear();
    fs::create_dir_all(package.join("baseline/笔记")).unwrap();
    let source = fixture().join("baseline").join(OLD);
    fs::copy(&source, package.join("baseline").join(OLD)).unwrap();
    fs::write(&author, canonical(&spec).unwrap()).unwrap();
    crate::vault_store::adopt(&author, &root).unwrap();
    let candidate = base.join("candidate");
    fs::create_dir_all(candidate.join("归档/普通")).unwrap();
    fs::copy(source, candidate.join(SAFE)).unwrap();
    let ops = serde_json::json!({"policy":POLICY,"case_id":"rename","summary":"旧版目录改名",
        "operations":[{"kind":"rename","from":OLD,"to":SAFE}]});
    fs::write(candidate.join(OPERATIONS_FILE), ops.to_string()).unwrap();
    let view = base.join("safe.plan");
    let approval = base.join("safe.approval");
    plan(&root, &candidate, &view).unwrap();
    approve(&root, &view, &approval).unwrap();

    // 按旧版规则另存不含 link_scope、目标在配置目录下的版本，重算全部绑定。
    let store = VaultStore::open(&root).unwrap();
    let safe: PlanView = strict(&fs::read(&view).unwrap()).unwrap();
    let row = store.plan_record(&safe.plan_id).unwrap().unwrap();
    let mut old: PlanPayload = strict(row.payload_json.replace(SAFE, CONFIG).as_bytes()).unwrap();
    old.link_scope = None;
    old.impacts_sha256 = sha256(canonical_impacts(&old.impacts).as_bytes());
    let id = store
        .insert_plan(&old.kind, &canonical(&old).unwrap(), &old.created_at)
        .unwrap();
    let upgraded = |input: &Path, name: &str| {
        let output = base.join(name);
        let text = fs::read_to_string(input)
            .unwrap()
            .replace(SAFE, CONFIG)
            .replace(&safe.plan_id, &id)
            .replace(&safe.impacts_sha256, &old.impacts_sha256);
        fs::write(&output, text).unwrap();
        output
    };
    let legacy_plan = upgraded(&view, "old.plan");
    let legacy_approval = upgraded(&approval, "old.approval");
    fs::rename(
        candidate.join("归档/普通"),
        candidate.join("归档/.Obsidian"),
    )
    .unwrap();
    fs::write(
        candidate.join(OPERATIONS_FILE),
        ops.to_string().replace(SAFE, CONFIG),
    )
    .unwrap();
    (base, root, legacy_plan, legacy_approval)
}

#[test]
fn legacy_full_coverage_does_not_grant_access_to_config_directories() {
    let (base, root, legacy, old) = older_rename();
    let before = snapshot(&root);
    let output = base.join("new.approval");
    assert_eq!(
        approve(&root, &legacy, &output).unwrap_err().code(),
        PATH_OUTSIDE
    );
    assert!(!output.exists());
    assert_eq!(publish(&root, &old).unwrap_err().code(), PATH_OUTSIDE);
    assert_eq!(snapshot(&root), before);
    assert!(!root.join(VAULT).join("归档").exists());

    // 模拟旧版已登记 pending、尚未落第一笔。续跑也不能沿用越界权限。
    let bytes = fs::read(&old).unwrap();
    let id = sha256(&bytes);
    let approved: ApprovalRecord = strict(&bytes).unwrap();
    let states = canonical(&states_from(&approved.entries)).unwrap();
    VaultStore::open(&root)
        .unwrap()
        .begin_release(&id, &id, &states, &now().unwrap())
        .unwrap();
    let pending = snapshot(&root);
    assert_eq!(publish(&root, &old).unwrap_err().code(), PATH_OUTSIDE);
    assert_eq!(snapshot(&root), pending);
    assert!(!root.join(VAULT).join("归档").exists());
}
