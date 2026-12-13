use super::*;
use crate::project::is_link;
use std::io::{Read, Write};

pub(super) fn directory(path: &Path) -> Result<PathBuf> {
    let absolute = std::path::absolute(path)?;
    for part in absolute
        .ancestors()
        .filter(|part| !part.as_os_str().is_empty())
    {
        let meta = fs::symlink_metadata(part)?;
        check(meta.is_dir() && !is_link(&meta), "目录路径含链接或不是目录")?;
    }
    Ok(fs::canonicalize(path)?)
}

pub(super) fn regular(path: &Path) -> Result<u64> {
    let meta = fs::symlink_metadata(path)?;
    check(meta.is_file() && !is_link(&meta), "必须是无链接普通文件")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        check(meta.nlink() == 1, "不接受硬链接")?;
    }
    Ok(meta.len())
}

pub(super) fn read(path: &Path, limit: usize) -> Result<Vec<u8>> {
    let length = regular(path)?;
    check(length <= limit as u64, "文件过大")?;
    let mut data = Vec::new();
    fs::File::open(path)?
        .take(length + 1)
        .read_to_end(&mut data)?;
    check(data.len() as u64 == length, "文件在读取期间改变")?;
    Ok(data)
}

pub(super) fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = fs::File::create_new(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

pub(super) fn pinned(path: &Path, expected: &str) -> Result<()> {
    regular(path)?;
    let mut digest = Sha256::new();
    std::io::copy(&mut fs::File::open(path)?, &mut digest)?;
    check(
        format!("{:x}", digest.finalize()) == expected,
        "历史文件指纹不符",
    )
}

pub(super) fn immutable(path: &Path, expected: &str) -> Result<Connection> {
    pinned(path, expected)?;
    let mut uri = url::Url::from_file_path(path).map_err(|_| "SQLite 路径无效")?;
    uri.set_query(Some("mode=ro&immutable=1"));
    let db = Connection::open_with_flags(
        uri.as_str(),
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )?;
    db.execute_batch("PRAGMA query_only=ON; PRAGMA trusted_schema=OFF; PRAGMA temp_store=MEMORY;")?;
    Ok(db)
}

pub(super) fn absent(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(false),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(true),
        Err(error) => Err(error.into()),
    }
}

// Hold both directory identities across the build. Reopening the path alone
// cannot distinguish the original directory from a namesake replacement.
fn directory_handle(path: &Path) -> Result<same_file::Handle> {
    check(directory(path)? == path, "目录路径已改变")?;
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(
            (rustix::fs::OFlags::DIRECTORY | rustix::fs::OFlags::NOFOLLOW).bits() as i32,
        );
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // BACKUP_SEMANTICS | OPEN_REPARSE_POINT. Keep sharing deletes so
        // MoveFile can rename the directory while its handle is open.
        options.custom_flags(0x02000000 | 0x00200000);
    }
    let opened = options.open(path)?;
    let metadata = opened.metadata()?;
    check(
        metadata.is_dir() && !is_link(&metadata),
        "目录句柄必须指向普通目录",
    )?;
    Ok(same_file::Handle::from_file(opened)?)
}

pub(super) fn publish<T>(
    path: &Path,
    protected: &[PathBuf],
    build: impl FnOnce(&Path) -> Result<T>,
) -> Result<T> {
    let absolute = std::path::absolute(path)?;
    let parent = directory(absolute.parent().ok_or("缺少输出父目录")?)?;
    let parent_id = directory_handle(&parent)?;
    let target = parent.join(absolute.file_name().ok_or("缺少输出目录名")?);
    let check_markers = || -> Result<()> {
        for ancestor in parent.ancestors() {
            for name in [
                ".noetome-compile",
                ".noetome-corpus",
                ".obsidian",
                "draft.sqlite",
            ] {
                check(
                    absent(&ancestor.join(name))?,
                    "禁止在项目、工作目录或 Vault 内创建",
                )?;
            }
        }
        Ok(())
    };
    check(
        absent(&target)? && !protected.iter().any(|root| target.starts_with(root)),
        "目标已存在或位于受保护目录内",
    )?;
    check_markers()?;
    let stage = parent.join(format!(".draft-{}", uuid::Uuid::new_v4()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().mode(0o700).create(&stage)?;
    }
    #[cfg(not(unix))]
    fs::create_dir(&stage)?;
    let stage_id = directory_handle(&stage)?;
    let check_directories = || {
        check(
            directory_handle(&parent)? == parent_id && directory_handle(&stage)? == stage_id,
            "暂存或输出目录已改变",
        )
    };
    check_directories()?;
    let result = build(&stage).and_then(|value| {
        check(absent(&target)?, "目标已存在")?;
        check_markers()?;
        check_directories()?;
        #[cfg(unix)]
        rustix::fs::renameat_with(
            rustix::fs::CWD,
            &stage,
            rustix::fs::CWD,
            &target,
            rustix::fs::RenameFlags::NOREPLACE,
        )?;
        #[cfg(windows)]
        winsafe::MoveFile(
            stage.to_str().ok_or("暂存路径无效")?,
            target.to_str().ok_or("目标路径无效")?,
        )
        .map_err(|_| "发布失败")?;
        Ok(value)
    });
    // A failed build can leave partial files or user edits. Never recurse.
    if result.is_err() && check_directories().is_ok() {
        let _ = fs::remove_dir(&stage);
    }
    result
}
