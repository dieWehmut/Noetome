use super::*;

#[test]
fn local_actions_reject_invalid_output_before_creating_the_work_lock() {
    let fixture = Fixture::new();
    let work = fixture.root.join("work");
    let main = fixture.root.join("main");
    let overlap = fixture.root.join("overlap");
    fs::create_dir(&main).unwrap();
    fs::create_dir(&overlap).unwrap();
    let digest = "0".repeat(64);
    for action in ["local-export", "local-verify"] {
        for output in [
            Path::new("relative-vault"),
            Path::new(r"relative\vault"),
            Path::new(r"C:relative-vault"),
        ] {
            let result = execute(&[
                action.into(),
                work.as_os_str().into(),
                main.as_os_str().into(),
                overlap.as_os_str().into(),
                output.as_os_str().into(),
                digest.as_str().into(),
            ]);
            assert!(
                !work.join("live.lock").try_exists().unwrap(),
                "{action} 拒绝 {} 前不得创建 live.lock",
                output.display()
            );
            assert_eq!(result.unwrap_err().to_string(), "需要本机绝对路径");
        }
    }
}

#[test]
fn local_path_rejects_relative_unc_and_device_paths_without_touching_them() {
    for text in [
        "relative-vault",
        r"relative\vault",
        r"..\escape",
        r"\rooted-without-drive",
        r"C:relative-vault",
        r"\\b20-r02-invalid-host\share\vault",
        r"\\?\UNC\b20-r02-invalid-host\share\vault",
        r"\\.\NUL",
        r"\\?\GLOBALROOT\Device\b20-r02-synthetic",
    ] {
        assert!(
            local_path(Path::new(text)).is_err(),
            "local_path 必须拒绝 {text}"
        );
    }
    assert!(local_path(Path::new("")).is_err());
}

#[test]
fn local_pairs_and_parallel_actions_reject_relative_paths_before_creating_the_work_lock() {
    let fixture = Fixture::new();
    let main = fixture.root.join("main");
    let overlap = fixture.root.join("overlap");
    fs::create_dir(&main).unwrap();
    fs::create_dir(&overlap).unwrap();
    let paths = [
        fixture.root.join("work"),
        main,
        overlap,
        fixture.root.join("output"),
    ];
    let digest = "0".repeat(64);
    for action in ["local-pairs", "local-export", "local-verify"] {
        let limit = if action == "local-pairs" { 3 } else { 4 };
        for relative in 0..limit {
            let mut paths = paths.clone();
            paths[relative] = "relative-vault".into();
            let mut args = vec![OsString::from(action)];
            args.extend(
                paths[..limit]
                    .iter()
                    .map(|path| path.as_os_str().to_owned()),
            );
            args.push(digest.as_str().into());
            if action != "local-pairs" {
                args.push("--parallel".into());
                args.push("29,30".into());
            }
            let result = execute(&args);
            assert!(
                !fixture.work.join("live.lock").try_exists().unwrap(),
                "{action} 拒绝相对路径前不得创建 live.lock"
            );
            assert_eq!(result.unwrap_err().to_string(), "需要本机绝对路径");
        }
    }
}

#[test]
fn local_parallel_actions_reject_invalid_selection_before_creating_the_work_lock() {
    let fixture = Fixture::new();
    let work = fixture.root.join("work");
    let main = fixture.root.join("main");
    let overlap = fixture.root.join("overlap");
    fs::create_dir(&main).unwrap();
    fs::create_dir(&overlap).unwrap();
    let output = fixture.root.join("output");
    let digest = "0".repeat(64);
    let selections: &[&[&str]] = &[
        &["--parallel"],
        &["--parallel", ""],
        &["--parallel", "0"],
        &["--parallel", "1,1"],
        &["--parallel", "1,,2"],
        &["--parallel", "01"],
        &["--parallel", "455"],
        &["--parallel", "abc"],
        &["--parallel=1"],
        &["--other", "1"],
        &["--parallel", "1", "2"],
    ];
    for action in ["local-export", "local-verify"] {
        for selection in selections {
            let mut args: Vec<OsString> = vec![
                action.into(),
                work.as_os_str().into(),
                main.as_os_str().into(),
                overlap.as_os_str().into(),
                output.as_os_str().into(),
                digest.as_str().into(),
            ];
            args.extend(selection.iter().map(|text| OsString::from(*text)));
            let result = execute(&args);
            assert!(
                !fixture.work.join("live.lock").try_exists().unwrap(),
                "{action} 拒绝非法选择 {selection:?} 前不得创建 live.lock"
            );
            assert_eq!(result.unwrap_err().to_string(), "同段对读选择无效");
        }
    }
}
