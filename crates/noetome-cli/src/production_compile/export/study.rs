//! Versioned offline study sample. The trusted plan digest lives outside the Vault.
//! Rebuild from a single read transaction for both publication and verification.
use super::*;
pub(in crate::production_compile) mod chapter;
mod render;
mod source;

const BODY: &str = "主题笔记.md";
const GUIDE: &str = "章节导读.md";
const SOURCES: &str = "来源索引.md";
const PENDING: &str = "待核对.md";
const INDEX: &str = ".noetome-study.json";
type Files = BTreeMap<&'static str, Vec<u8>>;
type ResultOf<T> = Result<T, ProjectError>;

pub(in crate::production_compile) fn input(
    project: &Path,
    run: &str,
    path: &Path,
) -> ResultOf<Value> {
    let raw = read_artifact(path, 65536)?;
    let scope = serde_json::from_value(strict_json(&raw, "学习选页")?)
        .map_err(|_| integrity("请提供带版本的来源与物理页列表。"))?;
    source::load(project, run, &scope)
}

fn verify_files(root: &Path, files: &Files, original: Option<&SourceScope>) -> ResultOf<()> {
    let identity = directory_identity(root)?;
    for entry in fs::read_dir(root).map_err(|e| ProjectError::io(root, e))? {
        let entry = entry.map_err(|e| ProjectError::io(root, e))?;
        let name = entry.file_name();
        if name == ".obsidian" {
            directory_identity(&entry.path())?;
            continue;
        }
        if !name
            .to_str()
            .is_some_and(|s| files.contains_key(s) || (original.is_some() && s == BOOK_PDF))
        {
            return Err(integrity("样章目录包含计划外文件，不能确认发布内容。"));
        }
    }
    for (name, expected) in files {
        if read_artifact(&root.join(name), expected.len() as u64)? != *expected {
            return Err(integrity(format!(
                "学习文件 {name} 已改变，请重新核对段落和来源。"
            )));
        }
    }
    if let Some(src) = original {
        hold_reading_original(root, src.byte_length, &src.source_sha256)?;
    }
    verify_directory_identity_data(root, identity)
}

fn publish(
    project: &Path,
    run: &str,
    output: &Path,
    files: &Files,
    original: Option<&SourceScope>,
) -> ResultOf<()> {
    let dest = project::check_components(output)?;
    crate::extraction_preview::ensure_outside_vault(&dest)?;
    if path_exists(&dest)? || within(&dest, project)? {
        return Err(integrity("样章只能写到项目外不存在的新目录。"));
    }
    let parent = dest.parent().ok_or_else(|| integrity("缺少样章父目录。"))?;
    let parent_id = directory_identity(parent)?;
    let staging = parent.join(format!(".noetome-study-{}", uuid::Uuid::new_v4()));
    let builder = &mut fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder
        .create(&staging)
        .map_err(|e| ProjectError::io(&staging, e))?;
    let staged = directory_identity(&staging)?;
    let prepare = || -> ResultOf<()> {
        for (name, bytes) in files {
            verify_directory_identity_data(parent, parent_id)?;
            verify_directory_identity_data(&staging, staged)?;
            save_artifact(&staging.join(name), bytes)?;
        }
        if let Some(src) = original {
            verify_directory_identity_data(parent, parent_id)?;
            verify_directory_identity_data(&staging, staged)?;
            let pin = corpus::copy_original(
                project,
                &src.source_id,
                &staging.join(BOOK_PDF),
                &src.source_sha256,
            )?;
            if pin["byte_length"] != src.byte_length || pin["sha256"] != src.source_sha256 {
                return Err(integrity("随附原件与运行版本不符。"));
            }
        }
        verify_files(&staging, files, original)?;
        publish_checked(
            &staging,
            &dest,
            staged,
            parent_id,
            publish_directory_noreplace,
            |ms| std::thread::sleep(Duration::from_millis(ms)),
        )
    };
    prepare().map_err(|e| record_failed_staging(&staging, run, e, Some(staged)))?;
    verify_directory_identity_data(&dest, staged)?;
    verify_files(&dest, files, original)
}

pub(in crate::production_compile) fn execute(
    project: &Path,
    run: &str,
    path: &Path,
    digest: &str,
    output: &Path,
    verify: bool,
) -> ResultOf<Value> {
    let bytes = read_artifact(path, 1024 * 1024)?;
    if sha256(&bytes) != digest.to_ascii_lowercase() {
        return Err(integrity("离线计划与指定摘要不符。"));
    }
    let plan: render::Plan = serde_json::from_value(strict_json(&bytes, "学习计划")?)
        .map_err(|_| integrity("离线学习计划格式错误。"))?;
    let input = source::load(project, run, &plan.selection)?;
    let (files, mut report) = render::compile(&plan, &input, &sha256(&bytes))?;
    if verify {
        verify_files(&project::check_components(output)?, &files, None)?;
    } else {
        publish(project, run, output, &files, None)?;
    }
    report["operation"] = json!(if verify { "verified" } else { "exported" });
    Ok(report)
}
