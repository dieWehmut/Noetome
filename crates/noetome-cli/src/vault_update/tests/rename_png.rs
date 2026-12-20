//! 只使用 B07 合成作者包和临时目录，验证 PNG 附件跨安全目录重命名。
use super::*;
use crate::vault_model::CANDIDATE_INVALID;

const SRC: &str = "附件/光谱.png";
const DST: &str = "资料/光谱.bin";

fn candidate(base: &Path, tag: &str, bytes: &[u8]) -> PathBuf {
    let folder = base.join(tag);
    fs::create_dir_all(folder.join("资料")).unwrap();
    let ops = serde_json::json!({
        "policy": POLICY,
        "case_id": tag,
        "summary": "重命名 PNG 附件",
        "operations": [{"kind": "rename", "from": SRC, "to": DST}]
    });
    fs::write(folder.join("operations.json"), canonical(&ops).unwrap()).unwrap();
    fs::write(folder.join(DST), bytes).unwrap();
    folder
}

#[test]
fn rename_png_rejects_non_png_bytes_without_writing() {
    let (base, root) = fresh("rename-png-bad");
    let folder = candidate(&base, "rename-png-bad", b"not a png");
    let view = base.join("plan.json");
    let before = snapshot(&root);
    assert_eq!(
        plan(&root, &folder, &view).unwrap_err().code(),
        CANDIDATE_INVALID
    );
    assert!(!view.exists());
    assert_eq!(snapshot(&root), before);
}

#[test]
fn rename_png_to_safe_directory_round_trips_bytes() {
    let (base, root) = fresh("rename-png-ok");
    let png = fs::read(fixture().join("baseline/附件/光谱.png")).unwrap();
    let folder = candidate(&base, "rename-png-ok", &png);
    let view = base.join("plan.json");
    let approval = base.join("approve.json");
    plan(&root, &folder, &view).unwrap();
    approve(&root, &view, &approval).unwrap();
    let summary = publish(&root, &approval).expect("publish");
    assert!(summary.contains("status=published"), "{summary}");
    let vault = root.join(VAULT);
    assert!(!vault.join(SRC).exists());
    assert_eq!(fs::read(vault.join(DST)).unwrap(), png);
}
