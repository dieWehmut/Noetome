//! 已批准普通文件的原地替换。
//!
//! 与 `write_replace` 不同，这里打开时不带 `create` 与 `truncate`：先在同一
//! 打开句柄上核对批准绑定的单链接文件身份、修改时间、长度与摘要，全部通过后
//! 才覆盖、截到新长度、同步并读回。任何核对失败都发生在第一次写入之前，人工
//! 编辑保持原样。只接管已存在的普通笔记或附件，新建与删除不归本函数。
//!
//! Windows 持有写句柄时只共享读取，Unix 仍允许外部写入。核对与写入落在同一打开句柄上，
//! 不对任意外部并发写者作原子保证。调用方仍需持有托管更新锁。

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::UNIX_EPOCH;

use crate::compile_identity::identity;
use crate::project::{self, ProjectError};
use crate::run_model::FileStamp;
use crate::text::sha256;
use crate::vault_model::APPROVAL_STALE;

fn stale(text: impl Into<String>) -> ProjectError {
    ProjectError::new(APPROVAL_STALE, 3, text)
}

fn stale_at(path: &Path, what: &str) -> ProjectError {
    stale(format!("{} {what}；保留现场并拒绝覆盖。", path.display()))
}

/// 用 `bytes` 原地替换已存在的 `path`，仅当现场仍逐项等于 `expected`。
pub(crate) fn replace_approved(
    path: &Path,
    bytes: &[u8],
    expected: &FileStamp,
) -> Result<(), ProjectError> {
    let io = |error: std::io::Error| ProjectError::io(path, error);
    if bytes.len() as u64 > super::MAX_BYTES {
        return Err(super::integrity(format!("{} 新内容超限", path.display())));
    }
    if !project::exists(path)? {
        return Err(stale(format!("{} 已不存在；批准已过期", path.display())));
    }
    project::check_components(path)?;
    project::checked_file(path)?;
    if identity(path)? != expected.identity {
        return Err(stale_at(path, "的文件身份与批准不一致"));
    }
    let initial = same_file::Handle::from_path(path).map_err(io)?;
    // 不预截断。Windows 在比对和写入期间禁止另开写入或删除句柄。
    let mut options = super::write_options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(1);
    }
    let mut file = options.open(path).map_err(io)?;
    let opened = same_file::Handle::from_file(file.try_clone().map_err(io)?).map_err(io)?;
    if initial != opened {
        return Err(stale_at(path, "在打开期间被替换"));
    }
    let before = file.metadata().map_err(io)?;
    if project::is_link(&before) || !before.is_file() {
        return Err(ProjectError::unsafe_path(path));
    }
    let modified = before.modified().map_err(io)?;
    let nanos = modified
        .duration_since(UNIX_EPOCH)
        .map_err(|_| stale_at(path, "的修改时间早于 epoch"))?
        .as_nanos();
    let modified_ok = expected.modified.parse::<u128>().ok() == Some(nanos);
    if before.len() != expected.byte_length || !modified_ok {
        return Err(stale_at(path, "的长度或修改时间与批准不一致"));
    }
    if before.len() > super::MAX_BYTES {
        return Err(super::integrity("超过托管单文件上限；保留现场并拒绝覆盖。"));
    }
    let mut current = Vec::with_capacity(before.len() as usize);
    let mut reader = (&mut file).take(super::MAX_BYTES + 1);
    reader.read_to_end(&mut current).map_err(io)?;
    if current.len() as u64 != before.len() || sha256(&current) != expected.sha256 {
        return Err(stale_at(path, "的内容摘要与批准不一致"));
    }
    let after = file.metadata().map_err(io)?;
    let current_handle = same_file::Handle::from_path(path).map_err(io)?;
    if after.len() != before.len()
        || after.modified().ok() != Some(modified)
        || current_handle != opened
        || identity(path)? != expected.identity
    {
        return Err(stale_at(path, "在核对期间发生变化"));
    }
    project::check_components(path)?;

    // 全部核对通过后才动盘；写入、截长与读回都在同一个打开句柄上完成。
    file.seek(SeekFrom::Start(0)).map_err(io)?;
    file.write_all(bytes).map_err(io)?;
    file.set_len(bytes.len() as u64).map_err(io)?;
    file.sync_all().map_err(io)?;
    file.seek(SeekFrom::Start(0)).map_err(io)?;
    let mut readback = Vec::with_capacity(bytes.len());
    let mut reader = (&mut file).take(bytes.len() as u64 + 1);
    reader.read_to_end(&mut readback).map_err(io)?;
    if readback != bytes {
        return Err(super::integrity(format!(
            "写入后读回不一致：{}；保留现场并拒绝继续。",
            path.display()
        )));
    }
    if same_file::Handle::from_path(path).map_err(io)? != opened {
        return Err(stale_at(path, "在写入期间被替换"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("approved-{}", uuid::Uuid::new_v4()));
            fs::create_dir(&root).unwrap();
            Self(root)
        }
        fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
            let path = self.0.join(name);
            fs::write(&path, bytes).unwrap();
            path
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn stamp(path: &Path) -> FileStamp {
        let bytes = fs::read(path).unwrap();
        FileStamp {
            identity: identity(path).unwrap(),
            sha256: sha256(&bytes),
            byte_length: bytes.len() as u64,
            modified: fs::metadata(path)
                .unwrap()
                .modified()
                .unwrap()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
                .to_string(),
        }
    }

    #[test]
    fn drifted_stamp_leaves_original_bytes_and_shorter_write_succeeds() {
        let temp = Temp::new();
        let path = temp.file("note.md", b"human edit that must survive\n");
        let mut wrong = stamp(&path);
        wrong.sha256 = "0".repeat(64);
        let error = replace_approved(&path, b"approved", &wrong).unwrap_err();
        assert_eq!(error.code(), APPROVAL_STALE);
        assert_eq!(fs::read(&path).unwrap(), b"human edit that must survive\n");

        let expected = stamp(&path);
        replace_approved(&path, b"new", &expected).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
        assert_eq!(identity(&path).unwrap(), expected.identity);
    }

    #[test]
    fn identical_bytes_from_another_file_are_refused() {
        let temp = Temp::new();
        let path = temp.file("note.md", b"same bytes\n");
        let other = temp.file("other.md", b"same bytes\n");
        let error = replace_approved(&path, b"new", &stamp(&other)).unwrap_err();
        assert_eq!(error.code(), APPROVAL_STALE);
        assert_eq!(fs::read(&path).unwrap(), b"same bytes\n");
    }
}
