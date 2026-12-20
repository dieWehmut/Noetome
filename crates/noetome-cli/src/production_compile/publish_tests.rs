use super::TempDir;
use crate::production_compile::export::{
    directory_identity, publish_checked, publish_directory_noreplace,
};
use crate::project::ProjectError;
use std::{fs, path::Path};

fn simulated(code: i32) -> ProjectError {
    ProjectError::file_io(Path::new("test"), std::io::Error::from_raw_os_error(code))
}

#[test]
fn publish_retries_only_lock_errors_and_stops_at_the_limit() {
    let temp = TempDir::new();
    let target = temp.path().join("target");
    let dir = temp.path().join("stage");
    fs::create_dir(&dir).unwrap();
    let parent = directory_identity(temp.path()).unwrap();
    let id = directory_identity(&dir).unwrap();

    for code in [32, 33, 5, 2, 183] {
        let mut attempts = 0;
        let mut waits = Vec::new();
        let err = publish_checked(
            &dir,
            &target,
            id,
            parent,
            |_, _| {
                attempts += 1;
                Err(simulated(code))
            },
            |ms| waits.push(ms),
        )
        .unwrap_err();
        assert_eq!(err.raw_os_error(), Some(code));
        assert_eq!(attempts, if matches!(code, 32 | 33) { 7 } else { 1 });
        assert_eq!(waits.len(), attempts - 1);
        assert!(waits.iter().sum::<u64>() <= 500);
        assert!(!target.exists());
    }
    let mut attempts = 0;
    publish_checked(
        &dir,
        &target,
        id,
        parent,
        |a, b| {
            attempts += 1;
            if attempts == 1 {
                Err(simulated(33))
            } else {
                publish_directory_noreplace(a, b)
            }
        },
        |_| {},
    )
    .unwrap();
    assert_eq!(attempts, 2);
    assert!(target.is_dir() && !dir.exists());
}

#[test]
fn publish_after_wait_never_adopts_a_replacement_or_overwrites_a_reader() {
    for change in ["staging", "parent", "target", "vault"] {
        let temp = TempDir::new();
        let root = temp.path().join("output");
        let dir = root.join("stage");
        let target = root.join("target");
        let kept = temp.path().join("kept");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("note"), b"draft").unwrap();
        let id = directory_identity(&dir).unwrap();
        let parent = directory_identity(&root).unwrap();
        let mut attempts = 0;
        let mut waits = 0;
        let result = publish_checked(
            &dir,
            &target,
            id,
            parent,
            |a, b| {
                attempts += 1;
                if attempts == 1 {
                    Err(simulated(32))
                } else {
                    publish_directory_noreplace(a, b)
                }
            },
            |_| {
                waits += 1;
                assert_eq!(waits, 1);
                match change {
                    "staging" => {
                        fs::rename(&dir, &kept).unwrap();
                        fs::create_dir(&dir).unwrap();
                        fs::write(dir.join("note"), b"personal").unwrap();
                    }
                    "parent" => {
                        fs::rename(&root, &kept).unwrap();
                        fs::create_dir(&root).unwrap();
                        fs::rename(kept.join("stage"), &dir).unwrap();
                    }
                    "target" => {
                        fs::create_dir(&target).unwrap();
                        fs::write(target.join("note"), b"personal").unwrap();
                    }
                    "vault" => fs::create_dir(root.join(".obsidian")).unwrap(),
                    _ => unreachable!(),
                }
            },
        );
        assert!(result.is_err(), "{change}");
        assert_eq!(waits, 1);
        assert_eq!(attempts, if change == "target" { 2 } else { 1 }, "{change}");
        if change == "target" {
            assert_eq!(fs::read(target.join("note")).unwrap(), b"personal");
        } else {
            assert!(!target.exists());
        }
        if change == "staging" {
            assert_eq!(fs::read(kept.join("note")).unwrap(), b"draft");
            assert_eq!(fs::read(dir.join("note")).unwrap(), b"personal");
        } else {
            assert_eq!(fs::read(dir.join("note")).unwrap(), b"draft");
        }
    }
}

#[cfg(windows)]
#[test]
fn publish_windows_releases_real_sharing_lock_during_backoff() {
    use std::os::windows::fs::OpenOptionsExt;
    let temp = TempDir::new();
    let dir = temp.path().join("stage");
    let target = temp.path().join("new");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("note"), b"same bytes").unwrap();
    let parent = directory_identity(temp.path()).unwrap();
    let id = directory_identity(&dir).unwrap();
    // A real directory handle without FILE_SHARE_DELETE deterministically
    // makes MoveFile return ERROR_SHARING_VIOLATION until it is dropped.
    let mut held = Some(
        fs::OpenOptions::new()
            .read(true)
            .share_mode(1 | 2)
            .custom_flags(0x0200_0000)
            .open(&dir)
            .unwrap(),
    );
    let mut sleeps = 0;
    publish_checked(
        &dir,
        &target,
        id,
        parent,
        publish_directory_noreplace,
        |ms| {
            assert!(dir.exists() && !target.exists());
            sleeps += 1;
            drop(held.take());
            std::thread::sleep(std::time::Duration::from_millis(ms));
        },
    )
    .unwrap();
    assert!((1..=6).contains(&sleeps));
    assert!(!dir.exists());
    assert_eq!(fs::read(target.join("note")).unwrap(), b"same bytes");
}
