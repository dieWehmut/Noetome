//! 账本先于逐项日志落盘时，重新确认已写的内容，禁止重复覆盖。
use super::*;
use serde_json::Value;

fn interrupted(count: usize) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let (base, root, plan, input) = decisions::two();
    let approval = decisions::reviewed(&base, &root, &plan, &input).unwrap();
    let status = std::process::Command::new(std::env::current_exe().expect("current_exe"))
        .args(["--exact", "vault_update::tests::crash_worker", "--ignored"])
        .env("NOETOME_VAULT_CRASH_ROOT", &root)
        .env("NOETOME_VAULT_CRASH_APPROVAL", &approval)
        .env("NOETOME_VAULT_CRASH_AFTER_ENTRIES", count.to_string())
        .status()
        .expect("spawn crash worker");
    assert!(!status.success(), "子进程应异常终止：{status:?}");
    let status = crate::vault_store::status(&root).expect("status");
    assert!(status.contains("needs_recovery"), "{status}");

    let id = sha256(&fs::read(&approval).unwrap());
    let log = root.join("releases").join(id).join(RELEASE_LOG);
    assert_eq!(fs::read_to_string(&log).unwrap().lines().count(), count);
    (base, root, approval, log)
}

#[test]
fn a_missing_final_confirmation_is_rechecked_without_writing_the_note_twice() {
    for empty in [false, true] {
        let (base, root, approval, log) = interrupted(1);
        let first: Value = serde_json::from_slice(&fs::read(&log).unwrap()).unwrap();
        let target = root.join(VAULT).join(first["path"].as_str().unwrap());
        let stamp = fs::metadata(&target).unwrap().modified().unwrap();
        if empty {
            fs::write(&log, b"").unwrap();
        } else {
            fs::remove_file(&log).unwrap();
        }
        publish(&root, &approval).unwrap();
        assert_eq!(fs::metadata(target).unwrap().modified().unwrap(), stamp);
        let text = fs::read_to_string(log).unwrap();
        let rows: Vec<Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(rows.len(), 2);
        for field in [
            "sequence",
            "index",
            "action",
            "path",
            "state",
            "sha256",
            "byte_length",
        ] {
            assert_eq!(rows[0][field], first[field], "{field}");
        }
        for (index, row) in rows.iter().enumerate() {
            let path = row["path"].as_str().unwrap();
            let bytes = fs::read(root.join(VAULT).join(path)).unwrap();
            assert_eq!(row["index"], index);
            assert_eq!(row["state"], STATE_WRITTEN);
            assert_eq!(row["sha256"], sha256(&bytes));
            assert_eq!(bytes, fs::read(base.join("input").join(path)).unwrap());
        }
        assert_ne!(rows[0]["path"], rows[1]["path"]);
        assert!(
            !crate::vault_store::status(&root)
                .unwrap()
                .contains("needs_recovery")
        );
    }
}

#[test]
fn mismatched_or_torn_log_refuses_recovery_without_writing_anything() {
    for torn in [false, true] {
        let (_, root, approval, log) = interrupted(1);
        let line = fs::read_to_string(&log).unwrap();
        let damaged = if torn {
            line.trim_end().to_string()
        } else {
            line.replace(r#""index":0"#, r#""index":1"#)
        };
        assert_ne!(line, damaged);
        fs::write(log, damaged).unwrap();
        let before = snapshot(&root);
        assert_eq!(
            publish(&root, &approval).unwrap_err().code(),
            "VAULT_INTEGRITY"
        );
        assert_eq!(snapshot(&root), before);
    }
}

#[test]
fn a_gap_larger_than_one_or_a_changed_confirmation_is_not_reconstructed() {
    let (_, root, approval, log) = interrupted(2);
    fs::remove_file(log).unwrap();
    let before = snapshot(&root);
    assert_eq!(
        publish(&root, &approval).unwrap_err().code(),
        "VAULT_INTEGRITY"
    );
    assert_eq!(snapshot(&root), before);

    let (_, root, approval, log) = interrupted(1);
    let entry = preplan::json(&log);
    fs::remove_file(log).unwrap();
    preplan::annotate(&root, entry["path"].as_str().unwrap());
    let before = snapshot(&root);
    assert_eq!(
        publish(&root, &approval).unwrap_err().code(),
        "VAULT_COMMIT_MISMATCH"
    );
    assert_eq!(snapshot(&root), before);
}
