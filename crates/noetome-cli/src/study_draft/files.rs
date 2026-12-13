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

pub(super) fn publish<T>(
    path: &Path,
    protected: &[PathBuf],
    build: impl FnOnce(&Path) -> Result<T>,
) -> Result<T> {
    let absolute = std::path::absolute(path)?;
    let parent = directory(absolute.parent().ok_or("缺少输出父目录")?)?;
    let target = parent.join(absolute.file_name().ok_or("缺少输出目录名")?);
    check(
        !target.try_exists()? && !protected.iter().any(|root| target.starts_with(root)),
        "目标已存在或位于受保护目录内",
    )?;
    for ancestor in parent.ancestors() {
        for name in [
            ".noetome-compile",
            ".noetome-corpus",
            ".obsidian",
            "draft.sqlite",
        ] {
            check(
                !ancestor.join(name).try_exists()?,
                "禁止在项目、工作目录或 Vault 内创建",
            )?;
        }
    }
    let stage = parent.join(format!(".draft-{}", uuid::Uuid::new_v4()));
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(&stage)?;
    let result = build(&stage).and_then(|value| {
        check(
            directory(&stage)? == stage && !target.try_exists()?,
            "暂存或输出目录已改变",
        )?;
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
    if result.is_err() && directory(&stage).is_ok_and(|actual| actual == stage) {
        let _ = fs::remove_dir_all(stage);
    }
    result
}
