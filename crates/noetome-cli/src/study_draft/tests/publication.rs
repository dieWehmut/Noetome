use super::*;

fn move_open_directory(from: &Path, to: &Path) -> bool {
    match fs::rename(from, to) {
        Ok(()) => true,
        // NTFS can deny renaming a parent of an open child. In that case
        // exercise the cancellation path and check that our files survive.
        #[cfg(windows)]
        Err(e) if matches!(e.raw_os_error(), Some(5 | 32)) => false,
        Err(e) => panic!("cannot set up replacement: {e}"),
    }
}

#[test]
fn fake_publish_only_removes_its_own_empty_failed_stage() {
    let fixture = Fixture::new();
    let mut stage_path = None;
    let error = files::publish(&fixture.output, &[], |stage| -> Result<()> {
        stage_path = Some(stage.to_path_buf());
        Err("cancelled before first write".into())
    })
    .unwrap_err();
    assert_eq!(error.to_string(), "cancelled before first write");
    assert!(!fixture.output.try_exists().unwrap());
    assert!(!stage_path.unwrap().try_exists().unwrap());
}

#[cfg(unix)]
#[test]
fn fake_publish_cannot_remove_an_empty_replacement_on_error() {
    let fixture = Fixture::new();
    let saved = fixture.root.join("saved-stage");
    let mut stage_path = None;
    let error = files::publish(&fixture.output, &[], |stage| -> Result<()> {
        stage_path = Some(stage.to_path_buf());
        fs::rename(stage, &saved)?;
        fs::create_dir(stage)?;
        Err("cancelled after replacement".into())
    })
    .unwrap_err();
    assert_eq!(error.to_string(), "cancelled after replacement");
    assert!(saved.is_dir());
    assert!(stage_path.unwrap().is_dir());
    assert!(!fixture.output.try_exists().unwrap());
}

#[test]
fn fake_publish_failure_preserves_unrelated_file_and_original_error() {
    let fixture = Fixture::new();
    let manual = b"unrelated manual bytes".as_slice();
    let mut stage_path = None;
    let error = files::publish(&fixture.output, &[], |stage| -> Result<()> {
        stage_path = Some(stage.to_path_buf());
        files::write(&stage.join("manual.txt"), manual)?;
        Err("original build failure".into())
    })
    .unwrap_err();
    assert_eq!(error.to_string(), "original build failure");
    let stage_path = stage_path.unwrap();
    assert!(!fixture.output.exists());
    assert_eq!(
        fs::read(stage_path.join("manual.txt")).unwrap().as_slice(),
        manual
    );
}

#[test]
fn fake_publish_rejects_a_stage_moved_into_another_parent_at_the_same_path() {
    let fixture = Fixture::new();
    let parent = fixture.root.join("selected");
    let original = fixture.root.join("moved");
    fs::create_dir(&parent).unwrap();
    let target = parent.join("vault");
    let mut stage_path = None;
    let mut moved = false;
    let result = files::publish(&target, &[], |stage| {
        stage_path = Some(stage.to_owned());
        files::write(&stage.join("manual.md"), b"must survive")?;
        moved = move_open_directory(&parent, &original);
        if !moved {
            return Err("parent rename denied".into());
        }
        fs::create_dir(&parent).unwrap();
        fs::rename(original.join(stage.file_name().unwrap()), stage).unwrap();
        Ok(())
    });
    assert!(result.is_err());
    assert_eq!(original.is_dir(), moved);
    assert!(!target.try_exists().unwrap());
    assert!(!original.join("vault").try_exists().unwrap());
    assert_eq!(
        fs::read(stage_path.unwrap().join("manual.md")).unwrap(),
        b"must survive"
    );
}

#[cfg(unix)]
#[test]
fn fake_publish_refuses_a_symlink_back_to_the_original_directory() {
    let fixture = Fixture::new();
    let saved = fixture.root.join("saved-stage");
    let mut stage_path = None;
    let result = files::publish(&fixture.output, &[], |stage| {
        stage_path = Some(stage.to_owned());
        files::write(&stage.join("manual.md"), b"must survive")?;
        fs::rename(stage, &saved).unwrap();
        std::os::unix::fs::symlink(&saved, stage).unwrap();
        Ok(())
    });
    assert!(result.is_err());
    assert!(!fixture.output.try_exists().unwrap());
    assert!(stage_path.unwrap().is_symlink());
    assert_eq!(fs::read(saved.join("manual.md")).unwrap(), b"must survive");
}

#[test]
fn fake_publish_rejects_stage_replacement_before_publication() {
    let fixture = Fixture::new();
    let saved = fixture.root.join("saved-stage");
    let owned = b"owned stage bytes".as_slice();
    let manual = b"replacement manual bytes".as_slice();
    let mut stage_path = None;
    let mut moved = false;
    let result = files::publish(&fixture.output, &[], |stage| -> Result<()> {
        stage_path = Some(stage.to_path_buf());
        files::write(&stage.join("owned.txt"), owned)?;
        moved = move_open_directory(stage, &saved);
        if moved {
            fs::create_dir(stage)?;
            files::write(&stage.join("manual.txt"), manual)?;
            Ok(())
        } else {
            files::write(&stage.join("manual.txt"), manual)?;
            Err("rename denied during replacement test".into())
        }
    });
    assert!(result.is_err());
    let stage_path = stage_path.unwrap();
    assert!(!fixture.output.exists());
    assert_eq!(
        fs::read(stage_path.join("manual.txt")).unwrap().as_slice(),
        manual
    );
    let original_stage = if moved { saved } else { stage_path.clone() };
    assert_eq!(
        fs::read(original_stage.join("owned.txt"))
            .unwrap()
            .as_slice(),
        owned
    );
}

#[test]
fn fake_publish_rechecks_late_protection_markers_and_target() {
    let manual = b"late manual bytes".as_slice();
    for case in ["marker", "target"] {
        let fixture = Fixture::new();
        let mut stage_path = None;
        let result = files::publish(&fixture.output, &[], |stage| -> Result<()> {
            stage_path = Some(stage.to_path_buf());
            files::write(&stage.join("manual.txt"), manual)?;
            match case {
                "marker" => fs::create_dir(fixture.root.join(".obsidian"))?,
                "target" => {
                    fs::create_dir(&fixture.output)?;
                    files::write(&fixture.output.join("sentinel.txt"), b"existing target")?;
                }
                _ => unreachable!(),
            }
            Ok(())
        });
        assert!(result.is_err());
        let stage_path = stage_path.unwrap();
        assert_eq!(
            fs::read(stage_path.join("manual.txt")).unwrap().as_slice(),
            manual
        );
        match case {
            "marker" => {
                assert!(!fixture.output.exists());
                assert!(fixture.root.join(".obsidian").is_dir());
            }
            "target" => assert_eq!(
                fs::read(fixture.output.join("sentinel.txt"))
                    .unwrap()
                    .as_slice(),
                b"existing target"
            ),
            _ => unreachable!(),
        }
    }
    #[cfg(unix)]
    {
        for link_is_target in [false, true] {
            let fixture = Fixture::new();
            let link = if link_is_target {
                fixture.output.clone()
            } else {
                fixture.root.join(".obsidian")
            };
            std::os::unix::fs::symlink(fixture.root.join("missing"), &link).unwrap();
            let mut called = false;
            assert!(
                files::publish(&fixture.output, &[], |_| {
                    called = true;
                    Ok(())
                })
                .is_err()
            );
            assert!(!called);
            assert!(
                fs::symlink_metadata(&link)
                    .unwrap()
                    .file_type()
                    .is_symlink()
            );
        }
        let fixture = Fixture::new();
        let mut stage_path = None;
        let result = files::publish(&fixture.output, &[], |stage| -> Result<()> {
            stage_path = Some(stage.to_path_buf());
            files::write(&stage.join("manual.txt"), manual)?;
            std::os::unix::fs::symlink(
                fixture.root.join("missing-marker"),
                fixture.root.join(".obsidian"),
            )?;
            Ok(())
        });
        assert!(result.is_err());
        let stage_path = stage_path.unwrap();
        assert!(!fixture.output.exists());
        assert_eq!(
            fs::read(stage_path.join("manual.txt")).unwrap().as_slice(),
            manual
        );
        assert!(
            fs::symlink_metadata(fixture.root.join(".obsidian"))
                .unwrap()
                .file_type()
                .is_symlink()
        );
    }
}
