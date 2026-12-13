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
