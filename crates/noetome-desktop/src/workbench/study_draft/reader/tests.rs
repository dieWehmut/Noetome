use super::super::Request;
use super::{LIMIT, inventory};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NEXT_ROOT: AtomicU64 = AtomicU64::new(0);

struct TestDir {
    path: PathBuf,
}

impl TestDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "noetome-desktop-reader-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT_ROOT.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir(&path).unwrap();
        Self {
            path: path.canonicalize().unwrap(),
        }
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn inventory_returns_name_digest_map() {
    let root = TestDir::new();
    fs::write(root.path.join("b.md"), b"# B\n").unwrap();
    fs::write(root.path.join("a.md"), b"# A\n").unwrap();
    fs::write(root.path.join("对账.json"), b"{\"files\":{}}\n").unwrap();
    let files = inventory(&root.path).unwrap();
    assert_eq!(
        files.keys().map(String::as_str).collect::<Vec<_>>(),
        vec!["a.md", "b.md", "对账.json"]
    );
    assert_eq!(
        files,
        BTreeMap::from([
            (
                "a.md".to_owned(),
                "aa1237b773c38dbddef583c4868aaea7a44c5237ea7923aecca5513764b42d80".to_owned(),
            ),
            (
                "b.md".to_owned(),
                "a81d3fbddd441e2d690b9c03c18251323a295c8eb8ebbfb81ca45b63bf8d5a06".to_owned(),
            ),
            (
                "对账.json".to_owned(),
                "715669b6894789f736958ebc7cc70c9fe25b4ee509cccc38d0908dcd1c6268af".to_owned(),
            ),
        ])
    );
}

#[test]
fn inventory_changes_digest_when_same_name_bytes_change() {
    let root = TestDir::new();
    let note = root.path.join("note.md");
    fs::write(&note, b"# A\n").unwrap();
    let before = inventory(&root.path).unwrap();
    fs::write(&note, b"# X\n").unwrap();
    let after = inventory(&root.path).unwrap();
    assert_eq!(
        before.get("note.md").map(String::as_str),
        Some("aa1237b773c38dbddef583c4868aaea7a44c5237ea7923aecca5513764b42d80")
    );
    assert_eq!(
        after.get("note.md").map(String::as_str),
        Some("4605d4841be9e35e7f1dcea81f69d9d53ac11ad424e3015f90b7f54985ce27d9")
    );
    assert_ne!(before, after);
}

#[test]
fn inventory_accepts_empty_directory() {
    let root = TestDir::new();
    assert!(inventory(&root.path).unwrap().is_empty());
}

#[test]
fn inventory_rejects_unsupported_files_and_directories() {
    let file_root = TestDir::new();
    fs::write(file_root.path.join("notes.txt"), b"not allowed").unwrap();
    assert!(inventory(&file_root.path).is_err());

    let dir_root = TestDir::new();
    fs::create_dir(dir_root.path.join("nested.md")).unwrap();
    assert!(inventory(&dir_root.path).is_err());
}

#[test]
fn inventory_rejects_oversized_file() {
    let root = TestDir::new();
    {
        let file = File::create(root.path.join("large.md")).unwrap();
        file.set_len(LIMIT + 1).unwrap();
    }
    assert!(inventory(&root.path).is_err());
}

#[test]
fn inventory_rejects_hard_links() {
    let outside = TestDir::new();
    let target = outside.path.join("target.md");
    fs::write(&target, b"shared bytes").unwrap();
    let root = TestDir::new();
    let alias = root.path.join("alias.md");
    fs::hard_link(&target, &alias).unwrap();
    assert!(
        inventory(&root.path).is_err(),
        "hard links must be rejected on every platform"
    );
}

#[test]
fn inventory_rejects_symbolic_links() {
    let outside = TestDir::new();
    let target = outside.path.join("target.md");
    fs::write(&target, b"target").unwrap();
    let root = TestDir::new();
    let alias = root.path.join("alias.md");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&target, &alias).unwrap();
    #[cfg(windows)]
    {
        if std::os::windows::fs::symlink_file(&target, &alias).is_err() {
            let _ = fs::remove_file(&alias);
            let alias_text = alias.to_str().unwrap();
            let outside_text = outside.path.to_str().unwrap();
            let status = std::process::Command::new("cmd.exe")
                .args(["/D", "/C", "mklink", "/J"])
                .arg(alias_text.strip_prefix(r"\\?\").unwrap_or(alias_text))
                .arg(outside_text.strip_prefix(r"\\?\").unwrap_or(outside_text))
                .output()
                .unwrap();
            assert!(
                status.status.success(),
                "synthetic junction setup: {}",
                String::from_utf8_lossy(&status.stderr)
            );
        }
    }
    assert!(inventory(&root.path).is_err());
    #[cfg(unix)]
    let _ = fs::remove_file(&alias);
    #[cfg(windows)]
    {
        let _ = fs::remove_file(&alias);
        let _ = fs::remove_dir(&alias);
    }
}

#[test]
fn request_read_and_read_check_deserialize_expected_shapes() {
    let read: Request = serde_json::from_value(json!({
        "study_draft": "read",
        "output": r"C:\synthetic\reading",
        "parallel": [29, 30, 131]
    }))
    .unwrap();
    assert!(matches!(
        read,
        Request::Read { output, parallel }
            if output == r"C:\synthetic\reading" && parallel == vec![29, 30, 131]
    ));

    let default_read: Request = serde_json::from_value(json!({
        "study_draft": "read",
        "output": "/synthetic/reading"
    }))
    .unwrap();
    assert!(matches!(
        default_read,
        Request::Read { output, parallel }
            if output == "/synthetic/reading" && parallel.is_empty()
    ));

    let check: Request = serde_json::from_value(json!({
        "study_draft": "read_check",
        "manifest": "sha256:synthetic"
    }))
    .unwrap();
    assert!(matches!(
        check,
        Request::ReadCheck { manifest } if manifest == "sha256:synthetic"
    ));
}

#[test]
fn request_read_and_read_check_reject_unknown_and_missing_fields() {
    for invalid in [
        json!({"study_draft": "read", "output": "reading", "manifest": "m"}),
        json!({"study_draft": "read", "output": "reading", "extra": true}),
        json!({"study_draft": "read", "output": "reading", "parallel": [1], "extra": true}),
        json!({"study_draft": "read", "output": 1}),
        json!({"study_draft": "read"}),
        json!({"study_draft": "read_check", "manifest": "m", "output": "reading"}),
        json!({"study_draft": "read_check", "manifest": "m", "parallel": []}),
        json!({"study_draft": "read_check", "manifest": "m", "extra": true}),
        json!({"study_draft": "read_check", "manifest": null}),
        json!({"study_draft": "read_check"}),
    ] {
        assert!(
            serde_json::from_value::<Request>(invalid.clone()).is_err(),
            "unexpectedly accepted: {invalid}"
        );
    }
}

#[test]
fn binding_confirm_rejects_same_size_same_mtime_changes_and_wrong_manifest() {
    let root = TestDir::new();
    let main = root.path.join("main");
    let overlap = root.path.join("overlap");
    let work = root.path.join("work");
    let output = root.path.join("output");
    for dir in [&main, &overlap, &work, &output] {
        fs::create_dir(dir).unwrap();
    }
    for project in [&main, &overlap] {
        fs::create_dir(project.join(".noetome-compile")).unwrap();
        fs::create_dir(project.join(".noetome-corpus")).unwrap();
        fs::write(project.join(".noetome-compile/compile.sqlite"), b"abc").unwrap();
        fs::write(project.join(".noetome-corpus/corpus.sqlite"), b"abc").unwrap();
    }
    let work_files = [
        ("draft.v1", &b"one"[..], &b"two"[..]),
        ("draft.sqlite", &b"db1"[..], &b"db2"[..]),
        ("local-outline.v1.json", &b"{}"[..], &b"[]"[..]),
    ];
    for &(name, body, _) in &work_files {
        fs::write(work.join(name), body).unwrap();
    }
    let exports = [
        ("note.md", &b"# A"[..], &b"# B"[..]),
        ("对账.json", &b"{}"[..], &b"[]"[..]),
    ];
    for &(name, body, _) in &exports {
        fs::write(output.join(name), body).unwrap();
    }
    let paths = super::Paths {
        main,
        overlap,
        work,
    };
    let files = inventory(&output).unwrap();
    let manifest = files["对账.json"].clone();
    let wrong = "wrong-manifest".to_owned();
    let binding = super::Binding {
        root: output.clone(),
        files,
        versions: super::inputs(&paths).unwrap(),
    };
    assert!(binding.confirm(&paths, &manifest).is_ok());
    assert!(binding.confirm(&paths, &wrong).is_err());
    fn write_mtime(path: &std::path::Path, body: &[u8], modified: SystemTime) {
        fs::write(path, body).unwrap();
        fs::OpenOptions::new()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(modified)
            .unwrap();
    }
    let check_change = |path: &std::path::Path, before: &[u8], after: &[u8]| {
        assert_eq!(before.len(), after.len());
        let modified = fs::metadata(path).unwrap().modified().unwrap();
        write_mtime(path, after, modified);
        let meta = fs::metadata(path).unwrap();
        assert_eq!(meta.len(), before.len() as u64);
        assert_eq!(meta.modified().unwrap(), modified);
        assert!(binding.confirm(&paths, &manifest).is_err());
        write_mtime(path, before, modified);
        assert!(binding.confirm(&paths, &manifest).is_ok());
    };
    for project in [&paths.main, &paths.overlap] {
        for file in [
            ".noetome-compile/compile.sqlite",
            ".noetome-corpus/corpus.sqlite",
        ] {
            check_change(&project.join(file), b"abc", b"abx");
        }
    }
    for &(name, before, after) in &work_files {
        check_change(&paths.work.join(name), before, after);
    }
    for &(name, before, after) in &exports {
        check_change(&output.join(name), before, after);
    }
}
