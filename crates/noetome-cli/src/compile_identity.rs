//! Persistent identity of an actual ordinary file/directory handle.

use std::fs::OpenOptions;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::project::{self, ProjectError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "platform", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Identity {
    Unix { device: u64, inode: u64 },
    Windows { volume: u64, index: u64 },
}

/// Mutable SQLite files must not be opened/closed outside SQLite's VFS on Unix:
/// POSIX close() can release this process's advisory locks on the same inode.
pub(crate) fn sqlite_identity(path: &Path) -> Result<Identity, ProjectError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        project::check_components(path)?;
        let metadata =
            std::fs::symlink_metadata(path).map_err(|e| ProjectError::file_io(path, e))?;
        if project::is_link(&metadata) || !metadata.is_file() {
            return Err(ProjectError::unsafe_path(path));
        }
        if metadata.nlink() != 1 {
            return Err(ProjectError::new(
                "COMPILE_INTEGRITY",
                3,
                "SQLite拥有文件必须只有一个硬链接；已保留现场。",
            ));
        }
        Ok(Identity::Unix {
            device: metadata.dev(),
            inode: metadata.ino(),
        })
    }
    #[cfg(not(unix))]
    {
        identity(path)
    }
}

/// WAL and rollback sidecars may vanish when a concurrent reader releases the
/// last connection. This exception never applies to the database or its owner.
pub(crate) fn sqlite_sidecars(database: &Path) -> Result<(), ProjectError> {
    for suffix in ["-journal", "-wal", "-shm"] {
        let mut name = database.as_os_str().to_os_string();
        name.push(suffix);
        retry_sidecar(|| check_sidecar(Path::new(&name), sqlite_identity))?;
    }
    Ok(())
}

// Windows can briefly return ACCESS_DENIED, SHARING_VIOLATION,
// LOCK_VIOLATION or DELETE_PENDING as another SQLite connection closes.
// Re-run the entire check, including path and link validation. Do not retry
// integrity failures, a database open, a transaction or a provider call.
fn retry_sidecar(mut check: impl FnMut() -> Result<(), ProjectError>) -> Result<(), ProjectError> {
    let mut result = check();
    if cfg!(windows) {
        for delay_ms in [1, 4, 16, 32] {
            match &result {
                Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33 | 303)) => {
                    std::thread::sleep(std::time::Duration::from_millis(delay_ms));
                    result = check();
                }
                _ => break,
            }
        }
    }
    result
}

fn sidecar_present(path: &Path) -> Result<bool, ProjectError> {
    project::check_components(path)?;
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() && !project::is_link(&metadata) => Ok(true),
        Ok(_) => Err(ProjectError::unsafe_path(path)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(ProjectError::file_io(path, e)),
    }
}

fn check_sidecar(
    path: &Path,
    inspect: impl FnOnce(&Path) -> Result<Identity, ProjectError>,
) -> Result<(), ProjectError> {
    if sidecar_present(path)? {
        match inspect(path) {
            Ok(_) => {}
            Err(e) if e.is_not_found() => {
                // A newly created sidecar still has to pass all identity checks.
                if sidecar_present(path)? {
                    sqlite_identity(path)?;
                }
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

pub(crate) fn identity(path: &Path) -> Result<Identity, ProjectError> {
    project::check_components(path)?;
    let before = std::fs::symlink_metadata(path).map_err(|e| ProjectError::file_io(path, e))?;
    if project::is_link(&before) || !(before.is_file() || before.is_dir()) {
        return Err(ProjectError::unsafe_path(path));
    }
    let initial = same_file::Handle::from_path(path).map_err(|e| ProjectError::file_io(path, e))?;
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(3).custom_flags(0x02200000);
    }
    let file = options
        .open(path)
        .map_err(|e| ProjectError::file_io(path, e))?;
    let metadata = file
        .metadata()
        .map_err(|e| ProjectError::file_io(path, e))?;
    if project::is_link(&metadata) || metadata.is_dir() != before.is_dir() {
        return Err(ProjectError::unsafe_path(path));
    }
    let opened = same_file::Handle::from_file(
        file.try_clone()
            .map_err(|e| ProjectError::file_io(path, e))?,
    )
    .map_err(|e| ProjectError::file_io(path, e))?;
    let current = same_file::Handle::from_path(path).map_err(|e| ProjectError::file_io(path, e))?;
    project::check_components(path)?;
    if initial != opened || current != opened {
        return Err(ProjectError::new(
            "COMPILE_INTEGRITY",
            3,
            "读取持久身份期间文件或目录被替换；已保留现场。",
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let after = file
            .metadata()
            .map_err(|e| ProjectError::file_io(path, e))?;
        if after.is_file() && after.nlink() != 1 {
            return Err(ProjectError::new(
                "COMPILE_INTEGRITY",
                3,
                "拥有的普通文件必须只有一个硬链接；已保留现场。",
            ));
        }
        Ok(Identity::Unix {
            device: after.dev(),
            inode: after.ino(),
        })
    }
    #[cfg(windows)]
    {
        let information =
            winapi_util::file::information(&file).map_err(|e| ProjectError::file_io(path, e))?;
        if information.file_attributes() & 0x400 != 0
            || (metadata.is_file() && information.number_of_links() != 1)
        {
            return Err(ProjectError::new(
                "COMPILE_INTEGRITY",
                3,
                "持久身份拒绝reparse或多硬链接文件；已保留现场。",
            ));
        }
        Ok(Identity::Windows {
            volume: information.volume_serial_number(),
            index: information.file_index(),
        })
    }
    #[cfg(not(any(unix, windows)))]
    Err(ProjectError::new(
        "COMPILE_IDENTITY_UNSUPPORTED",
        3,
        "当前平台没有已确认的持久文件身份实现。",
    ))
}

/// Close a completed writer and retain the same file as a strict read capability.
/// The independent, read-only identity receipt bridges the close/reopen interval.
pub(crate) fn read_after_write(
    path: &Path,
    writer: std::fs::File,
) -> Result<std::fs::File, ProjectError> {
    read_after_write_inner(path, writer, || {})
}

fn read_after_write_inner(
    path: &Path,
    writer: std::fs::File,
    after_close: impl FnOnce(),
) -> Result<std::fs::File, ProjectError> {
    let changed = || {
        ProjectError::new(
            "COMPILE_INTEGRITY",
            3,
            "写入后读回期间文件身份变化；已保留现场。",
        )
    };
    project::check_components(path)?;
    project::checked_file(path)?;
    let receipt = same_file::Handle::from_path(path).map_err(|e| ProjectError::io(path, e))?;
    let written =
        same_file::Handle::from_file(writer.try_clone().map_err(|e| ProjectError::io(path, e))?)
            .map_err(|e| ProjectError::io(path, e))?;
    if written != receipt {
        return Err(changed());
    }
    crate::sidecar_workspace::check_links(&writer, "COMPILE_INTEGRITY").map_err(|_| changed())?;
    // A clone of the writer still holds WRITE access on Windows. Release both
    // writing handles before opening the deny-write/deny-delete read guard.
    drop(written);
    drop(writer);
    after_close();
    let reader = project::read_guard(path)?;
    let opened =
        same_file::Handle::from_file(reader.try_clone().map_err(|e| ProjectError::io(path, e))?)
            .map_err(|e| ProjectError::io(path, e))?;
    let current = same_file::Handle::from_path(path).map_err(|e| ProjectError::io(path, e))?;
    project::check_components(path)?;
    project::checked_file(path)?;
    crate::sidecar_workspace::check_links(&reader, "COMPILE_INTEGRITY").map_err(|_| changed())?;
    if opened != receipt || current != receipt {
        return Err(changed());
    }
    Ok(reader)
}

#[cfg(test)]
mod write_read_tests {
    use super::*;
    use std::fs;
    use std::io::Write;
    use std::path::PathBuf;

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let root =
                std::env::temp_dir().join(format!("noetome-write-read-{}", uuid::Uuid::new_v4()));
            fs::create_dir(&root).unwrap();
            Self(root)
        }
        fn path(&self) -> PathBuf {
            self.0.join("笔记 with spaces.md")
        }
        fn writer(&self) -> fs::File {
            let mut writer = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(self.path())
                .unwrap();
            writer.write_all(b"identical saved bytes\n").unwrap();
            writer.sync_all().unwrap();
            writer
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn sqlite_only_tolerates_a_disappearing_optional_sidecar() {
        let fixture = Fixture::new();
        let path = fixture.0.join("compile.sqlite-shm");
        fs::write(&path, b"").unwrap();
        check_sidecar(&path, |p| {
            fs::remove_file(p).unwrap();
            sqlite_identity(p)
        })
        .unwrap();
        assert!(sqlite_identity(&path).unwrap_err().is_not_found());
        fs::write(&path, b"").unwrap();
        let denied = check_sidecar(&path, |p| {
            fs::remove_file(p).unwrap();
            Err(ProjectError::file_io(
                p,
                std::io::ErrorKind::PermissionDenied.into(),
            ))
        })
        .unwrap_err();
        assert_eq!(denied.code(), "PROJECT_IO_ERROR");
        assert!(!denied.is_not_found());
    }

    #[test]
    fn sqlite_transient_file_busy_must_resolve_or_still_fail() {
        let path = Path::new("corpus.sqlite-wal");
        let busy = || ProjectError::file_io(path, std::io::Error::from_raw_os_error(5));
        let mut count = 0;
        let resolved = retry_sidecar(|| {
            count += 1;
            if count == 1 { Err(busy()) } else { Ok(()) }
        });
        assert_eq!(resolved.is_ok(), cfg!(windows));
        assert_eq!(count, if cfg!(windows) { 2 } else { 1 });
        count = 0;
        let denied = retry_sidecar(|| {
            count += 1;
            Err(busy())
        })
        .unwrap_err();
        assert_eq!(denied.raw_os_error(), Some(5));
        assert_eq!(count, if cfg!(windows) { 5 } else { 1 });
        count = 0;
        let unsafe_path = retry_sidecar(|| {
            count += 1;
            Err(ProjectError::unsafe_path(path))
        })
        .unwrap_err();
        assert_eq!(count, 1);
        assert_eq!(unsafe_path.code(), "PROJECT_UNSAFE_PATH");
    }

    #[test]
    fn sqlite_rejects_unsafe_sidecars_even_after_disappearance() {
        let fixture = Fixture::new();
        let database = fixture.0.join("compile.sqlite");
        fs::write(&database, b"").unwrap();
        sqlite_sidecars(&database).unwrap();
        let directory = fixture.0.join("compile.sqlite-journal");
        fs::create_dir(&directory).unwrap();
        assert_eq!(
            sqlite_sidecars(&database).unwrap_err().code(),
            "PROJECT_UNSAFE_PATH"
        );
        fs::remove_dir(directory).unwrap();
        let path = fixture.0.join("compile.sqlite-wal");
        fs::write(&path, b"").unwrap();
        let swapped = check_sidecar(&path, |p| {
            fs::remove_file(p).unwrap();
            let missing = sqlite_identity(p);
            fs::hard_link(&database, p).unwrap();
            missing
        })
        .unwrap_err();
        assert_eq!(swapped.code(), "COMPILE_INTEGRITY");
        assert_eq!(
            sqlite_sidecars(&database).unwrap_err().code(),
            "COMPILE_INTEGRITY"
        );
        #[cfg(unix)]
        {
            fs::remove_file(&path).unwrap();
            std::os::unix::fs::symlink("missing", &path).unwrap();
            assert_eq!(
                sqlite_sidecars(&database).unwrap_err().code(),
                "PROJECT_UNSAFE_PATH"
            );
        }
    }

    #[test]
    fn completed_writer_transitions_to_the_same_strict_read_capability() {
        let fixture = Fixture::new();
        let writer = fixture.writer();
        let path = fixture.path();
        let reader = read_after_write(&path, writer).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"identical saved bytes\n");
        #[cfg(windows)]
        {
            assert_eq!(
                OpenOptions::new()
                    .write(true)
                    .open(&path)
                    .unwrap_err()
                    .raw_os_error(),
                Some(32)
            );
            assert_eq!(fs::remove_file(&path).unwrap_err().raw_os_error(), Some(32));
        }
        drop(reader);
        OpenOptions::new().write(true).open(path).unwrap();
    }

    #[test]
    fn identical_bytes_replaced_between_writer_close_and_reader_open_are_refused() {
        let fixture = Fixture::new();
        let writer = fixture.writer();
        let path = fixture.path();
        let replacement = fixture.0.join("replacement.md");
        fs::write(&replacement, b"identical saved bytes\n").unwrap();
        let error = read_after_write_inner(&path, writer, || {
            fs::rename(&path, fixture.0.join("original.md")).unwrap();
            fs::rename(&replacement, &path).unwrap();
        })
        .unwrap_err();
        assert_eq!(error.code(), "COMPILE_INTEGRITY");
        assert_eq!(fs::read(&path).unwrap(), b"identical saved bytes\n");
        assert_eq!(
            fs::read(fixture.0.join("original.md")).unwrap(),
            b"identical saved bytes\n"
        );
    }
}
