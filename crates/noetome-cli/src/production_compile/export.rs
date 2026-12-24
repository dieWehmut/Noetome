use super::*;
mod by_concept;
mod overview;
mod reading_layout;
pub(super) mod study;
use reading_layout::ReadingLayout;

const LEGACY_OVERVIEW: &str = "# 学习笔记\n\n以下笔记来自所选资料的已保存知识候选，仍待核验。未识别页、失败片段和未结清请求保留在处理范围报告中。\n\n";
const LEGACY_STYLE: &str = "detailed_supported_candidates";
const READING_STYLE_V1: &str = "reading_candidates_v1";
const READING_STYLE: &str = "reading_candidates_v2";
const BOOK_STYLE: &str = "reading_with_original_v1";
const BOOK_PDF: &str = "课件原文.pdf";

#[derive(Clone, Copy, PartialEq, Eq)]
enum ExportMode {
    Standard,
    Reading,
    WithOriginal,
}

/// Partial and multi-document selections never confer permission to publish a
/// whole source. Validate the signed page ranges independently of UI counters.
fn full_original(summary: &RunSummary) -> Result<&SourceScope, ProjectError> {
    let denied = || {
        error(
            "COMPILE_EXPORT_SCOPE",
            "仅完整选取一份 PDF 时可附带原课件。",
        )
    };
    let [source] = summary.sources.as_slice() else {
        return Err(denied());
    };
    source.validate_ranges()?;
    let count = u64::from(source.physical_pages);
    if count == 0
        || source.selected_pages() != count
        || summary.physical_pages != count
        || summary.selected_pages != count
        || summary.out_of_scope_pages != 0
        || source.byte_length == 0
        || !is_sha256(&source.source_sha256)
    {
        return Err(denied());
    }
    Ok(source)
}
#[cfg(test)]
mod t02_tests;
use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::{self, Write as _},
    fs::File,
    io::{ErrorKind, Seek, SeekFrom},
    path::Component,
};

fn literal(text: &str) -> String {
    let mut result = String::new();
    for c in text.chars() {
        if "\\`*_{}[]<>!#".contains(c) {
            result.push('\\');
        }
        result.push(c);
    }
    result
}
// Preserve visible source text without activating comments, entities, math,
// tables or Markdown blocks. Legacy exports retain their original encoder.
fn precise_literal(text: &str) -> String {
    let mut result = String::new();
    let mut characters = text.chars().peekable();
    let mut line_start = true;
    let mut ordered_prefix = false;
    while let Some(c) = characters.next() {
        if c == '\r' && characters.peek() == Some(&'\n') {
            continue;
        }
        if matches!(c, '\r' | '\n') {
            result.push_str("  \n");
            line_start = true;
            ordered_prefix = false;
            continue;
        }
        if line_start && matches!(c, ' ' | '\t') {
            // An entity at the physical line start prevents an indented block.
            result.push_str(if c == ' ' { "&#32;" } else { "&#9;" });
            line_start = false;
            ordered_prefix = false;
            continue;
        }
        let block_marker = line_start && matches!(c, '-' | '+' | '=');
        let ordered_marker = ordered_prefix
            && c == '.'
            && characters
                .peek()
                .is_none_or(|next| next.is_ascii_whitespace());
        if "\\`*_{}[]<>!#$%&|~()".contains(c) || block_marker || ordered_marker {
            result.push('\\');
        }
        result.push(c);
        ordered_prefix = c.is_ascii_digit() && (line_start || ordered_prefix);
        line_start = false;
    }
    result
}
fn write_precise_details(
    file: &mut File,
    path: &Path,
    snapshot: &store::ReadSnapshot<'_>,
    run_id: &str,
    atom: &Value,
) -> Result<(), ProjectError> {
    let measurement = &atom["measurement"];
    if !measurement.is_null() {
        let unit = measurement["unit"].as_str().unwrap_or("");
        let description = match measurement["value_status"].as_str() {
            Some("known") => format!(
                "数值：{} {}。",
                precise_literal(
                    measurement["value"]
                        .as_str()
                        .ok_or_else(|| error("COMPILE_EXPORT", "已知数值缺少值。"))?
                ),
                precise_literal(unit)
            ),
            Some("unknown") => format!(
                "数值：未知；单位：{}。",
                if unit.is_empty() {
                    "未知".to_string()
                } else {
                    precise_literal(unit)
                }
            ),
            Some("not_applicable") => "数值：不适用。".to_string(),
            _ => return Err(error("COMPILE_EXPORT", "数值状态不可读。")),
        };
        writeln!(file, "{description}\n").map_err(|e| ProjectError::io(path, e))?;
        let conditions = measurement["conditions"]
            .as_array()
            .ok_or_else(|| error("COMPILE_EXPORT", "测量条件不可读。"))?;
        if !conditions.is_empty() {
            let conditions = conditions
                .iter()
                .map(|value| {
                    value
                        .as_str()
                        .map(precise_literal)
                        .ok_or_else(|| error("COMPILE_EXPORT", "测量条件不是文本。"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            writeln!(file, "测量条件：{}。\n", conditions.join("；"))
                .map_err(|e| ProjectError::io(path, e))?;
        }
    }
    for link in atom["evidence_links"]
        .as_array()
        .ok_or_else(|| error("COMPILE_EXPORT", "原子证据关系不可读。"))?
    {
        let id = link["evidence_id"]
            .as_str()
            .ok_or_else(|| error("COMPILE_EXPORT", "证据身份缺失。"))?;
        let evidence = snapshot.evidence(run_id, id)?;
        let relation = match link["relation"].as_str() {
            Some("supports") => "来源支持",
            Some("qualifies") => "限定依据",
            Some("refutes") => "反证依据，尚待核对",
            _ => return Err(error("COMPILE_EXPORT", "证据关系不受支持。")),
        };
        let number = evidence["page_number"]
            .as_u64()
            .ok_or_else(|| error("COMPILE_EXPORT", "证据物理页缺失。"))?;
        let quote = evidence["quote"]
            .as_str()
            .ok_or_else(|| error("COMPILE_EXPORT", "证据引文缺失。"))?;
        writeln!(
            file,
            "{relation}（物理页 {number}）：{}\n",
            precise_literal(quote)
        )
        .map_err(|e| ProjectError::io(path, e))?;
    }
    Ok(())
}
fn is_partial_rejection(issue: &Value) -> bool {
    issue["code"] == model::PARTIAL_REJECTION
        && issue["scope"]
            .as_str()
            .is_some_and(|scope| scope.starts_with("request:"))
}

fn partial_rejections_match(row: &Value, expected: &[Value]) -> bool {
    match row.get("partial_rejections") {
        Some(Value::Array(actual)) => actual == expected,
        None => expected.is_empty(),
        _ => false,
    }
}

fn partial_rejection_line(issue: &Value) -> Result<String, ProjectError> {
    let detail = &issue["detail"];
    Ok(format!(
        "- {}（请求 {}）：{}",
        precise_literal(model::PARTIAL_REJECTION),
        precise_literal(field_nonempty_str(detail, "request_id")?),
        precise_literal(field_nonempty_str(detail, "message")?)
    ))
}

fn write_visible_issues(
    file: &mut File,
    path: &Path,
    snapshot: &store::ReadSnapshot<'_>,
    project: &Path,
    run_id: &str,
) -> Result<Vec<Value>, ProjectError> {
    let mut locations = Vec::new();
    writeln!(file, "\n## 尚未解决的页与原图定位\n\n以下位置只固定原件与区域，不代表图、表或公式已经解释。坐标使用保存页的 PDF 显示坐标；原件保留在项目中。\n")
        .map_err(|e| ProjectError::io(path, e))?;
    let mut offset = 0;
    loop {
        let pages = snapshot.query(run_id, "pages", offset, 50, "")?;
        let pages = pages["items"]
            .as_array()
            .ok_or_else(|| error("COMPILE_EXPORT", "处理页分页不可读。"))?;
        if pages.is_empty() {
            break;
        }
        for page in pages {
            if page["in_scope"] != true {
                continue;
            }
            let number = page["page_number"]
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(|| error("COMPILE_EXPORT", "处理物理页不可读。"))?;
            let source = page["source_id"]
                .as_str()
                .ok_or_else(|| error("COMPILE_EXPORT", "处理来源不可读。"))?;
            let Some(pin) = page["page_sha256"].as_str() else {
                writeln!(
                    file,
                    "- 物理页 {number}（来源 {}）：尚未准备，原图区域未判断。",
                    precise_literal(source)
                )
                .map_err(|e| ProjectError::io(path, e))?;
                continue;
            };
            let retained = corpus::page_revision(project, source, number, pin)?;
            let issues = retained["issues"]
                .as_array()
                .ok_or_else(|| error("COMPILE_EXPORT", "原页问题清单不可读。"))?;
            let failed = page["units_failed"].as_u64().unwrap_or(0);
            let pending = page["units_total"]
                .as_u64()
                .unwrap_or(0)
                .saturating_sub(page["units_confirmed"].as_u64().unwrap_or(0))
                .saturating_sub(failed);
            let unresolved_status = matches!(
                page["status"].as_str(),
                Some("needs_review" | "needs_ocr" | "failed")
            );
            let compile_issues = page["compile_issues"]
                .as_array()
                .map_or(&[][..], Vec::as_slice);
            let partial = page["partial_rejections"]
                .as_array()
                .map_or(&[][..], Vec::as_slice);
            if !needs_location(
                unresolved_status,
                failed,
                pending,
                issues,
                compile_issues,
                partial,
            ) {
                continue;
            }
            writeln!(file, "\n### 物理页 {number}\n\n来源：{}；原件 SHA-256：{}；页 SHA-256：{}；页状态：{}。失败片段 {failed} 个，尚待处理 {pending} 个。\n", precise_literal(source), page["source_sha256"].as_str().unwrap_or("未知"), pin, precise_literal(page["status"].as_str().unwrap_or("未知"))).map_err(|e| ProjectError::io(path, e))?;
            let geometry = json!({"width_pt":retained["width_pt"],"height_pt":retained["height_pt"],"rotation":retained["rotation"],"geometry":retained["geometry"]});
            writeln!(
                file,
                "原页尺寸与坐标系：{}。坐标直接沿用保存页，不再次旋转。\n",
                precise_literal(&geometry.to_string())
            )
            .map_err(|e| ProjectError::io(path, e))?;
            if unresolved_status && issues.is_empty() {
                writeln!(
                    file,
                    "原页状态仍待核对，未提供逐项问题代码；下列位置仅保留原页与可用候选区域。\n"
                )
                .map_err(|e| ProjectError::io(path, e))?;
            }
            for issue in issues {
                writeln!(
                    file,
                    "- {}：{}",
                    precise_literal(issue["code"].as_str().unwrap_or("SOURCE_REVIEW")),
                    precise_literal(issue["message"].as_str().unwrap_or("原页保留待核对问题。"))
                )
                .map_err(|e| ProjectError::io(path, e))?;
            }
            for issue in compile_issues {
                let cut = issue["cut_byte"]
                    .as_u64()
                    .ok_or_else(|| error("COMPILE_EXPORT", "片段边界缺少字节切点。"))?;
                writeln!(
                    file,
                    "- 编译切分 {}（UTF-8 字节切点 {cut}）：{}",
                    precise_literal(
                        issue["code"]
                            .as_str()
                            .unwrap_or(model::FRAGMENT_BOUNDARY_CODE)
                    ),
                    precise_literal(
                        issue["message"]
                            .as_str()
                            .unwrap_or("需结合相邻原文核对边界。")
                    ),
                )
                .map_err(|e| ProjectError::io(path, e))?;
            }
            for issue in partial {
                writeln!(file, "{}", partial_rejection_line(issue)?)
                    .map_err(|err| ProjectError::io(path, err))?;
            }
            let retained_regions = visible_page_regions(&retained, pin)?;
            writeln!(
                file,
                "以下为同页保留的候选图、表或公式区域；页级问题尚未逐项对应到区域。\n"
            )
            .map_err(|e| ProjectError::io(path, e))?;
            let region_count = retained_regions.len();
            for region in &retained_regions {
                let region_id = region["region_id"]
                    .as_str()
                    .ok_or_else(|| error("COMPILE_EXPORT", "原页区域标识不可读。"))?;
                writeln!(
                    file,
                    "- 原图区域 {}（{}；区域标识 {}）：{}；坐标范围：{}；资产描述：{}",
                    region["ordinal"],
                    precise_literal(region["kind"].as_str().unwrap_or("未知")),
                    precise_literal(region_id),
                    precise_literal(&region["bbox"].to_string()),
                    precise_literal(region["bbox_scope"].as_str().unwrap_or("原区域")),
                    precise_literal(&region["assets"].to_string())
                )
                .map_err(|e| ProjectError::io(path, e))?;
            }
            if region_count == 0 {
                writeln!(file, "该问题目前只固定到整页，较小的图或公式区域尚未知。\n")
                    .map_err(|e| ProjectError::io(path, e))?;
            }
            let mut location = json!({
                "schema_version":1,"run_id":run_id,"source_id":source,
                "source_sha256":page["source_sha256"],"page_number":number,
                "page_sha256":pin,"status":page["status"],
                "units_failed":failed,"units_pending":pending,"geometry":geometry,
                "source_issues":issues,"regions":retained_regions,
                "localization":if region_count == 0 { "page_only" } else { "page_with_candidate_regions" },
                "issue_region_mapping":"unresolved","note_path":"处理范围.md"
            });
            if !compile_issues.is_empty() {
                location["compile_issues"] = json!(compile_issues);
            }
            if !partial.is_empty() {
                location["partial_rejections"] = json!(partial);
            }
            locations.push(location);
        }
        offset += pages.len() as u64;
    }
    writeln!(file, "\n## 其他待核对事项\n").map_err(|e| ProjectError::io(path, e))?;
    let mut offset = 0;
    loop {
        let result = snapshot.query(run_id, "issues", offset, 50, "")?;
        let items = result["items"]
            .as_array()
            .ok_or_else(|| error("COMPILE_EXPORT", "待核对事项不可读。"))?;
        if items.is_empty() {
            break;
        }
        for issue in items {
            if issue["scope"]
                .as_str()
                .is_some_and(|scope| scope.starts_with("page:"))
            {
                continue;
            }
            writeln!(
                file,
                "- {}（{}）：{}",
                precise_literal(issue["code"].as_str().unwrap_or("SOURCE_REVIEW")),
                precise_literal(issue["scope"].as_str().unwrap_or("未知范围")),
                precise_literal(&issue["detail"].to_string())
            )
            .map_err(|e| ProjectError::io(path, e))?;
        }
        offset += items.len() as u64;
    }
    Ok(locations)
}
fn new_file(path: &Path) -> Result<File, ProjectError> {
    store::guarded(path, true, false)
}
fn relative_path(path: &Path, root: &Path) -> Result<String, ProjectError> {
    let relative = path
        .strip_prefix(root)
        .map_err(|_| integrity("导出路径不在输出目录内。"))?;
    let mut parts = Vec::new();
    for component in relative.components() {
        match component {
            Component::Normal(name) => {
                let name = name
                    .to_str()
                    .ok_or_else(|| integrity("导出路径包含非UTF-8文件名。"))?;
                if name.is_empty() || name.contains('\\') {
                    return Err(integrity(format!("导出路径文件名无效：{name}。")));
                }
                parts.push(name);
            }
            _ => return Err(integrity("导出路径不是规范相对路径。")),
        }
    }
    if parts.is_empty() {
        return Err(integrity("导出路径为空。"));
    }
    Ok(parts.join("/"))
}

fn path_exists(path: &Path) -> Result<bool, ProjectError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error_value) if error_value.kind() == ErrorKind::NotFound => Ok(false),
        Err(error_value) => Err(ProjectError::io(path, error_value)),
    }
}

fn remove_if_exists(path: &Path) -> Result<(), ProjectError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error_value) if error_value.kind() == ErrorKind::NotFound => Ok(()),
        Err(error_value) => Err(ProjectError::io(path, error_value)),
    }
}

// The Windows file system may briefly keep a new note open. Only a
// failed, no-replace MoveFile carries a retryable OS code. A retry never
// recreates the draft, repeats an API call, or touches the budget.
pub(super) fn publish_checked(
    from: &Path,
    to: &Path,
    staged: DirectoryIdentity,
    parent_id: DirectoryIdentity,
    mut move_once: impl FnMut(&Path, &Path) -> Result<(), ProjectError>,
    mut wait: impl FnMut(u64),
) -> Result<(), ProjectError> {
    let parent = to
        .parent()
        .ok_or_else(|| error("COMPILE_EXPORT_PATH", "无效的输出父目录。"))?;
    if from.parent() != Some(parent) {
        return Err(integrity("暂存目录与目标目录必须位于同一父目录。"));
    }
    let mut delays = [5, 10, 25, 50, 100, 200].into_iter();
    loop {
        // Recheck the original identities, not a new baseline taken after
        // the wait. The caller also verifies the published tree before
        // removing the incomplete marker.
        crate::extraction_preview::ensure_outside_vault(to)?;
        verify_directory_identity_data(parent, parent_id)?;
        verify_directory_identity_data(from, staged)?;
        match move_once(from, to) {
            Err(busy) if matches!(busy.raw_os_error(), Some(32 | 33)) => {
                let Some(delay) = delays.next() else {
                    return Err(busy);
                };
                wait(delay);
            }
            result => return result,
        }
    }
}

// 目录发布必须绝不覆盖任何已存在目标：先创建成功的暂存目录拥有发布权。
pub(super) fn publish_directory_noreplace(from: &Path, to: &Path) -> Result<(), ProjectError> {
    // 路径级检查与 rename 之间仍有极短 TOCTOU 窗口；调用方还会在 rename
    // 前后用目录身份复核，任何已知的符号链接源都必须在这里直接拒绝。
    let source = fs::symlink_metadata(from).map_err(|failure| ProjectError::io(from, failure))?;
    if project::is_link(&source) || !source.is_dir() {
        return Err(integrity("目录发布源不是真实目录。"));
    }
    match fs::symlink_metadata(to) {
        Ok(_) => {
            return Err(error(
                "COMPILE_EXPORT_PATH",
                "目录发布目标已存在，拒绝覆盖。",
            ));
        }
        Err(failure) if failure.kind() == ErrorKind::NotFound => {}
        Err(failure) => return Err(ProjectError::io(to, failure)),
    }
    #[cfg(windows)]
    {
        let from_text = from
            .to_str()
            .ok_or_else(|| error("COMPILE_EXPORT_PATH", "暂存目录路径无法转换为 Unicode。"))?;
        let to_text = to
            .to_str()
            .ok_or_else(|| error("COMPILE_EXPORT_PATH", "导出目录路径无法转换为 Unicode。"))?;
        return winsafe::MoveFile(from_text, to_text).map_err(|failure| {
            ProjectError::file_io(
                to,
                std::io::Error::from_raw_os_error(u32::from(failure) as i32),
            )
        });
    }
    #[cfg(unix)]
    {
        return rustix::fs::renameat_with(
            rustix::fs::CWD,
            from,
            rustix::fs::CWD,
            to,
            rustix::fs::RenameFlags::NOREPLACE,
        )
        .map_err(|failure| ProjectError::io(to, std::io::Error::other(failure.to_string())));
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = (from, to);
        Err(error(
            "COMPILE_EXPORT_PATH",
            "当前平台不支持无覆盖目录发布。",
        ))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DirectoryIdentity {
    #[cfg(unix)]
    device: u64,
    #[cfg(unix)]
    inode: u64,
    #[cfg(windows)]
    volume: u64,
    #[cfg(windows)]
    index: u64,
}

pub(super) fn directory_identity(path: &Path) -> Result<DirectoryIdentity, ProjectError> {
    let metadata = fs::symlink_metadata(path).map_err(|failure| ProjectError::io(path, failure))?;
    if project::is_link(&metadata) || !metadata.is_dir() {
        return Err(integrity(format!("目录不是真实目录：{}。", path.display())));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        return Ok(DirectoryIdentity {
            device: metadata.dev(),
            inode: metadata.ino(),
        });
    }
    #[cfg(windows)]
    {
        let handle = same_file::Handle::from_path(path)
            .map_err(|failure| ProjectError::io(path, failure))?;
        let information = winapi_util::file::information(handle.as_file())
            .map_err(|failure| ProjectError::io(path, failure))?;
        return Ok(DirectoryIdentity {
            volume: information.volume_serial_number(),
            index: information.file_index(),
        });
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = path;
        Err(error("COMPILE_EXPORT_PATH", "当前平台不支持目录身份校验。"))
    }
}

pub(super) fn verify_directory_identity_data(
    path: &Path,
    expected: DirectoryIdentity,
) -> Result<(), ProjectError> {
    let actual = directory_identity(path)?;
    if actual != expected {
        return Err(integrity(format!(
            "目录在发布过程中被替换：{}。",
            path.display()
        )));
    }
    Ok(())
}

fn verify_directory_identity(
    path: &Path,
    expected: &same_file::Handle,
) -> Result<(), ProjectError> {
    let actual = same_file::Handle::from_path(path)
        .map_err(|error_value| ProjectError::io(path, error_value))?;
    if &actual != expected {
        return Err(integrity(format!(
            "导出目录在创建过程中被替换：{}。",
            path.display()
        )));
    }
    Ok(())
}

fn directory_handle(path: &Path, directory: File) -> Result<same_file::Handle, ProjectError> {
    same_file::Handle::from_file(directory)
        .map_err(|error_value| ProjectError::io(path, error_value))
}

fn combined_export_failure(failure: ProjectError, cleanup: ProjectError) -> ProjectError {
    error(
        "COMPILE_EXPORT_CLEANUP",
        format!(
            "导出失败（{}：{failure}）；失败收尾也失败（{cleanup}）。",
            failure.code()
        ),
    )
}

const INCOMPLETE_MARKER: &str = "compile-export.incomplete.json";
const COMPLETE_MANIFEST: &str = "export-manifest.json";
const PUBLISHING_MARKER: &str = "compile-export.publishing.json";
const MAX_CONTROL_BYTES: u64 = 64 * 1024 * 1024;
const MAX_NOTE_BYTES: u64 = 16 * 1024 * 1024;

fn read_bounded(path: &Path, limit: u64, label: &str) -> Result<Vec<u8>, ProjectError> {
    project::check_components(path)?;
    let metadata =
        fs::symlink_metadata(path).map_err(|error_value| ProjectError::io(path, error_value))?;
    if project::is_link(&metadata) || !metadata.is_file() {
        return Err(integrity(format!("{label}不是普通文件。")));
    }
    if metadata.len() > limit {
        return Err(integrity(format!("{label}超过允许的大小上限。")));
    }
    let bytes = fs::read(path).map_err(|error_value| ProjectError::io(path, error_value))?;
    if bytes.len() as u64 > limit {
        return Err(integrity(format!("{label}读回超过允许的大小上限。")));
    }
    Ok(bytes)
}

fn read_text_bounded(path: &Path, limit: u64, label: &str) -> Result<String, ProjectError> {
    let bytes = read_bounded(path, limit, label)?;
    String::from_utf8(bytes).map_err(|_| integrity(format!("{label}不是UTF-8文本。")))
}

pub(super) fn record_failed_staging(
    staging: &Path,
    run_id: &str,
    failure: ProjectError,
    identity: Option<DirectoryIdentity>,
) -> ProjectError {
    let Some(expected) = identity else {
        return error(
            "COMPILE_EXPORT_PATH",
            format!(
                "导出失败（{}：{failure}）；暂存目录身份未经验证，拒绝写入失败标记，保留在 {}。",
                failure.code(),
                staging.display()
            ),
        );
    };
    if let Err(identity_failure) = verify_directory_identity_data(staging, expected) {
        // 身份不一致的目录已经不属于本次导出。绝不能把失败标记
        // 写进一个可能被外部替换的目录。
        return error(
            "COMPILE_EXPORT_PATH",
            format!(
                "导出失败（{}：{failure}）；暂存目录身份校验失败（{identity_failure}），未写入失败标记并保留在 {}。",
                failure.code(),
                staging.display()
            ),
        );
    }
    let cleanup = record_export_failure(staging, run_id, &failure).err();
    let base = match cleanup {
        Some(cleanup) => combined_export_failure(failure, cleanup),
        None => failure,
    };
    error(
        base.code(),
        format!("{base}（失败导出保留在 {}）", staging.display()),
    )
}

fn record_failed_destination(
    destination: &Path,
    run_id: &str,
    failure: ProjectError,
) -> ProjectError {
    let cleanup = record_export_failure(destination, run_id, &failure).err();
    let base = match cleanup {
        Some(cleanup) => combined_export_failure(failure, cleanup),
        None => failure,
    };
    error(
        base.code(),
        format!("{base}（失败导出保留在 {}）", destination.display()),
    )
}

struct NoDuplicateKeys;

impl<'de> Deserialize<'de> for NoDuplicateKeys {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(NoDuplicateKeysVisitor)
    }
}

struct NoDuplicateKeysVisitor;

impl<'de> Visitor<'de> for NoDuplicateKeysVisitor {
    type Value = NoDuplicateKeys;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("由唯一对象键构成的JSON值")
    }

    fn visit_bool<E>(self, _value: bool) -> Result<Self::Value, E> {
        Ok(NoDuplicateKeys)
    }
    fn visit_i64<E>(self, _value: i64) -> Result<Self::Value, E> {
        Ok(NoDuplicateKeys)
    }
    fn visit_u64<E>(self, _value: u64) -> Result<Self::Value, E> {
        Ok(NoDuplicateKeys)
    }
    fn visit_f64<E>(self, _value: f64) -> Result<Self::Value, E> {
        Ok(NoDuplicateKeys)
    }
    fn visit_str<E>(self, _value: &str) -> Result<Self::Value, E> {
        Ok(NoDuplicateKeys)
    }
    fn visit_string<E>(self, _value: String) -> Result<Self::Value, E> {
        Ok(NoDuplicateKeys)
    }
    fn visit_bytes<E>(self, _value: &[u8]) -> Result<Self::Value, E> {
        Ok(NoDuplicateKeys)
    }
    fn visit_unit<E>(self) -> Result<Self::Value, E> {
        Ok(NoDuplicateKeys)
    }
    fn visit_none<E>(self) -> Result<Self::Value, E> {
        Ok(NoDuplicateKeys)
    }
    fn visit_some<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        Deserialize::deserialize(deserializer)
    }
    fn visit_seq<A>(self, mut sequence: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        while sequence.next_element::<NoDuplicateKeys>()?.is_some() {}
        Ok(NoDuplicateKeys)
    }
    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut keys = BTreeSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !keys.insert(key) {
                return Err(de::Error::custom("JSON对象存在重复键"));
            }
            map.next_value::<NoDuplicateKeys>()?;
        }
        Ok(NoDuplicateKeys)
    }
}

fn strict_json(bytes: &[u8], label: &str) -> Result<Value, ProjectError> {
    serde_json::from_slice::<NoDuplicateKeys>(bytes)
        .map_err(|_| integrity(format!("{label}不是有效JSON或包含重复键。")))?;
    serde_json::from_slice(bytes).map_err(|_| integrity(format!("{label}不是有效JSON。")))
}
fn line(file: &mut File, value: &Value) -> Result<(), ProjectError> {
    serde_json::to_writer(&mut *file, value)
        .map_err(|_| error("COMPILE_EXPORT", "索引写入失败。"))?;
    file.write_all(b"\n")
        .map_err(|_| error("COMPILE_EXPORT", "索引写入失败。"))
}
fn within(candidate: &Path, parent: &Path) -> Result<bool, ProjectError> {
    let parent = project::check_components(parent)?;
    for ancestor in candidate.ancestors() {
        if ancestor.exists()
            && same_file::is_same_file(ancestor, &parent)
                .map_err(|e| ProjectError::io(ancestor, e))?
        {
            return Ok(true);
        }
    }
    Ok(false)
}
fn finish_file(path: &Path, file: File) -> Result<Value, ProjectError> {
    file.sync_all().map_err(|e| ProjectError::io(path, e))?;
    fingerprint_guard(path, crate::compile_identity::read_after_write(path, file)?)
}
fn fingerprint(path: &Path) -> Result<Value, ProjectError> {
    fingerprint_guard(path, project::read_guard(path)?)
}
fn fingerprint_guard(path: &Path, mut input: File) -> Result<Value, ProjectError> {
    let before = crate::compile_identity::identity(path)?;
    crate::sidecar_workspace::check_links(&input, "COMPILE_INTEGRITY").map_err(|_| {
        error(
            "COMPILE_INTEGRITY",
            "导出文件拥有多个硬链接或不能核对链接数。",
        )
    })?;
    let metadata = input.metadata().map_err(|e| ProjectError::io(path, e))?;
    let opened =
        same_file::Handle::from_file(input.try_clone().map_err(|e| ProjectError::io(path, e))?)
            .map_err(|e| ProjectError::io(path, e))?;
    let mut hash = sha2::Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut bytes = 0u64;
    use sha2::Digest;
    let mut bounded = (&mut input).take(metadata.len().saturating_add(1));
    loop {
        let n = bounded
            .read(&mut buffer)
            .map_err(|e| ProjectError::io(path, e))?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
        bytes += n as u64;
    }
    let after = input.metadata().map_err(|e| ProjectError::io(path, e))?;
    if bytes != metadata.len()
        || metadata.len() != after.len()
        || metadata.modified().ok() != after.modified().ok()
        || before != crate::compile_identity::identity(path)?
        || opened != same_file::Handle::from_path(path).map_err(|e| ProjectError::io(path, e))?
    {
        return Err(error("COMPILE_EXPORT_CHANGED", "导出文件在读回期间变化。"));
    }
    Ok(json!({"bytes":bytes,"sha256":format!("{:x}",hash.finalize())}))
}

pub fn export(project: &Path, run_id: &str, output: &Path) -> Result<Value, ProjectError> {
    export_inner(project, run_id, output, ExportMode::Standard, None)
}

/// Publish a reading copy, retaining the exact same page and evidence indexes.
pub fn export_reading(project: &Path, run_id: &str, output: &Path) -> Result<Value, ProjectError> {
    export_inner(project, run_id, output, ExportMode::Reading, None)
}

pub fn export_reading_at(
    project: &Path,
    run_id: &str,
    output: &Path,
    revision: u64,
) -> Result<Value, ProjectError> {
    export_inner(project, run_id, output, ExportMode::Reading, Some(revision))
}

/// The desktop keeps the checked ordinary file open until dispatching the
/// reading action. No source path is accepted from a launch request.
pub fn hold_reading_original(
    root: &Path,
    expected_bytes: u64,
    expected_sha: &str,
) -> Result<File, ProjectError> {
    let path = project::check_components(&root.join(BOOK_PDF))?;
    let file = project::read_guard(&path)?;
    let stamp = fingerprint_guard(
        &path,
        file.try_clone()
            .map_err(|err| ProjectError::io(&path, err))?,
    )?;
    if stamp["bytes"] != expected_bytes || stamp["sha256"] != expected_sha {
        return Err(integrity("课件原件与导出时的指纹不一致。"));
    }
    Ok(file)
}

pub fn export_reading_with_original(
    project: &Path,
    run_id: &str,
    output: &Path,
    revision: Option<u64>,
) -> Result<Value, ProjectError> {
    export_inner(project, run_id, output, ExportMode::WithOriginal, revision)
}

fn export_inner(
    project: &Path,
    run_id: &str,
    output: &Path,
    mode: ExportMode,
    expected_revision: Option<u64>,
) -> Result<Value, ProjectError> {
    let reading = mode != ExportMode::Standard;
    let include_original = mode == ExportMode::WithOriginal;
    let store = required(project)?;
    let _lease = store.lease(run_id)?;
    let config = store.config(run_id)?;
    if !config.usage_ledger.is_absolute() {
        return Err(error(
            "COMPILE_EXPORT_PATH",
            "usage_ledger 必须是绝对路径；导出拒绝依赖当前工作目录。",
        ));
    }
    let destination = project::check_components(output)?;
    crate::extraction_preview::ensure_outside_vault(&destination)?;
    if destination.exists() || within(&destination, project)? {
        return Err(error(
            "COMPILE_EXPORT_PATH",
            "知识Vault必须是项目外尚不存在的新目录。",
        ));
    }
    let parent = destination
        .parent()
        .ok_or_else(|| error("COMPILE_EXPORT_PATH", "输出父目录无效。"))?
        .to_path_buf();
    let parent_meta = fs::symlink_metadata(&parent).map_err(|e| ProjectError::io(&parent, e))?;
    if !parent_meta.is_dir() || project::is_link(&parent_meta) {
        return Err(error(
            "COMPILE_EXPORT_PATH",
            "输出父目录必须是已有真实目录。",
        ));
    }
    let parent_identity = directory_identity(&parent)?;
    let parent_guard = store::guarded(&parent, false, true)?;
    let parent_handle = directory_handle(&parent, parent_guard)?;
    store.pin_export_budget(run_id, &mut BudgetAuthority::open(&config.usage_ledger)?)?;
    let snapshot = store.read_snapshot()?;
    let mut summary = snapshot.summary_with_lease(run_id)?;
    if include_original {
        full_original(&summary)?;
    }
    if expected_revision.is_some_and(|revision| revision != summary.ir_revision) {
        return Err(error(
            "COMPILE_READING_CHANGED",
            "整理内容已经更新，请核对当前草稿后重新导出。",
        ));
    }
    if snapshot.config(run_id)?.usage_ledger != config.usage_ledger {
        return Err(integrity("固定导出预算后运行版本或账本改变。"));
    }
    let truth = load_export_truth(&snapshot, run_id)?;
    summary.budget_version = Some(truth.budget.version.clone());
    summary.budget = Some(truth.budget.saved.clone());
    summary.has_recoverable_attempt = truth.budget.recoverable;
    let precise = precise_request(&summary);
    if reading && (!precise || truth.atoms.is_empty() || truth.evidence_by_id.is_empty()) {
        return Err(error(
            "COMPILE_READING_EMPTY",
            "没有可定位的精确草稿。请先检查任务结果或使用原始导出。",
        ));
    }
    let text_literal = if precise { precise_literal } else { literal };
    for source in &summary.sources {
        corpus::verify_source(project, &source.source_id)?;
    }
    let staging = parent.join(format!(".noetome-export-staging-{}", uuid::Uuid::new_v4()));
    if path_exists(&staging)? {
        return Err(error("COMPILE_EXPORT_PATH", "私有导出暂存目录已存在。"));
    }
    fs::create_dir(&staging).map_err(|e| ProjectError::io(&staging, e))?;
    let staging_identity = match directory_identity(&staging) {
        Ok(identity) => identity,
        Err(failure) => {
            return Err(error(
                "COMPILE_EXPORT_PATH",
                format!(
                    "暂存目录身份读取失败（{failure}）；未写入失败标记并保留在 {}。",
                    staging.display()
                ),
            ));
        }
    };
    if verify_directory_identity(&parent, &parent_handle).is_err() {
        return Err(record_failed_staging(
            &staging,
            run_id,
            error(
                "COMPILE_EXPORT_PATH",
                format!(
                    "输出父目录身份在暂存创建后发生变化，已停止导出；暂存保留在 {}。",
                    staging.display()
                ),
            ),
            Some(staging_identity),
        ));
    }
    let output = staging;
    let incomplete = output.join(INCOMPLETE_MARKER);
    if let Err(failure) = save_artifact(
        &incomplete,
        &serde_json::to_vec(&json!({"schema_version":1,"run_id":run_id,"status":"incomplete"}))
            .unwrap(),
    ) {
        return Err(record_failed_staging(
            &output,
            run_id,
            failure,
            Some(staging_identity),
        ));
    }
    let output_guard = match store::guarded(&output, false, true) {
        Ok(guard) => guard,
        Err(failure) => {
            return Err(record_failed_staging(
                &output,
                run_id,
                failure,
                Some(staging_identity),
            ));
        }
    };
    let output_handle = match directory_handle(&output, output_guard) {
        Ok(handle) => handle,
        Err(failure) => {
            return Err(record_failed_staging(
                &output,
                run_id,
                failure,
                Some(staging_identity),
            ));
        }
    };
    let result = (|| -> Result<(Value, Vec<Value>), ProjectError> {
        let notes = output.join("知识");
        let index = output.join(".noetome-index");
        fs::create_dir(&notes).map_err(|e| ProjectError::io(&notes, e))?;
        fs::create_dir(&index).map_err(|e| ProjectError::io(&index, e))?;
        verify_directory_identity(&output, &output_handle)?;
        let notes_guard = store::guarded(&notes, false, true)?;
        let notes_handle = directory_handle(&notes, notes_guard)?;
        let index_guard = store::guarded(&index, false, true)?;
        let index_handle = directory_handle(&index, index_guard)?;
        let mut manifest = Vec::<Value>::new();
        if include_original {
            let source = full_original(&summary)?;
            let pin = corpus::copy_original(
                project,
                &source.source_id,
                &output.join(BOOK_PDF),
                &source.source_sha256,
            )?;
            if pin["byte_length"] != source.byte_length || pin["sha256"] != source.source_sha256 {
                return Err(integrity("附带课件与选中资料版本不一致。"));
            }
            manifest.push(json!({"path":BOOK_PDF,"fingerprint":{"bytes":source.byte_length,"sha256":source.source_sha256}}));
        }
        let mut blocks = new_file(&index.join("note-blocks.ndjson"))?;
        let mut notes_index = new_file(&index.join("notes.ndjson"))?;
        let mut overview = new_file(&output.join("学习笔记.md"))?;
        let layout = reading
            .then(|| ReadingLayout::new(&truth.concepts, &truth.atoms, &summary.sources))
            .transpose()?;
        if reading {
            let body = overview::render(
                &summary,
                &truth.concepts,
                &truth.atoms,
                &truth.evidence_by_id,
                layout.as_ref(),
                include_original,
            )?;
            overview.write_all(body.as_bytes())
        } else {
            overview.write_all(LEGACY_OVERVIEW.as_bytes())
        }
        .map_err(|e| ProjectError::io(&output, e))?;
        let mut total_block_bytes = 0u64;
        let mut total_blocks = 0usize;
        render_notes(
            &truth.concepts,
            &truth.atoms,
            &truth.evidence_by_id,
            precise,
            layout.as_ref(),
            |note| {
                // A shared claim can contribute to many notes. Bound the actual
                // expanded block index before publishing each additional note.
                for block in &note.blocks {
                    let raw =
                        serde_json::to_string(block).map_err(|_| integrity("笔记块无法编码。"))?;
                    total_blocks += 1;
                    total_block_bytes += raw.len() as u64 + 1;
                    if raw.len() > MAX_INDEX_LINE_BYTES
                        || total_block_bytes > MAX_INDEX_BYTES
                        || total_blocks > MAX_INDEX_ROWS
                    {
                        return Err(integrity("笔记块索引超过允许的大小或行数上限。"));
                    }
                    writeln!(blocks, "{raw}").map_err(|e| ProjectError::io(&index, e))?;
                }
                let path = output.join(&note.path);
                save_artifact(&path, note.body.as_bytes())?;
                manifest.push(json!({"path":note.path,"fingerprint":fingerprint(&path)?}));
                line(&mut notes_index, &note.index_entry())?;
                if !reading {
                    writeln!(overview, "- [{}]({})", text_literal(&note.title), note.path)
                        .map_err(|e| ProjectError::io(&output, e))?;
                }
                Ok(())
            },
        )?;
        for (path, file) in [
            (index.join("note-blocks.ndjson"), blocks),
            (index.join("notes.ndjson"), notes_index),
            (output.join("学习笔记.md"), overview),
        ] {
            manifest.push(
                json!({"path":relative_path(&path,&output)?,"fingerprint":finish_file(&path,file)?}),
            );
        }
        for kind in ["concepts", "atoms", "evidence", "issues", "pages", "units"]
            .into_iter()
            .chain((summary.dispositions > 0).then_some("dispositions"))
        {
            let path = index.join(format!("{kind}.ndjson"));
            let mut file = new_file(&path)?;
            let mut offset = 0;
            loop {
                let page = snapshot.query(run_id, kind, offset, 50, "")?;
                let items = page["items"]
                    .as_array()
                    .ok_or_else(|| error("COMPILE_EXPORT", "索引分页不可读。"))?;
                if items.is_empty() {
                    break;
                }
                for item in items {
                    if kind == "evidence" {
                        snapshot.evidence(
                            run_id,
                            item["evidence_id"]
                                .as_str()
                                .ok_or_else(|| error("COMPILE_EXPORT", "证据ID缺失。"))?,
                        )?;
                    }
                    line(&mut file, item)?;
                }
                offset += items.len() as u64;
            }
            manifest.push(
                json!({"path":relative_path(&path,&output)?,"fingerprint":finish_file(&path,file)?}),
            );
        }
        let source_index = output.join("source-index.json");
        let mut index_record = json!({"schema_version":1,"run_id":run_id,"sources":summary.sources,
            "mapping_directory":".noetome-index","originals_included":include_original});
        if include_original {
            index_record["original_path"] = json!(BOOK_PDF);
        }
        save_artifact(
            &source_index,
            &serde_json::to_vec_pretty(&index_record).unwrap(),
        )?;
        manifest
            .push(json!({"path":"source-index.json","fingerprint":fingerprint(&source_index)?}));
        let scope_note = output.join("处理范围.md");
        let scope_text = scope_note_header(&summary);
        let mut scope_file = new_file(&scope_note)?;
        scope_file
            .write_all(scope_text.as_bytes())
            .map_err(|e| ProjectError::io(&scope_note, e))?;
        if precise {
            let locations =
                write_visible_issues(&mut scope_file, &scope_note, &snapshot, project, run_id)?;
            let path = index.join("source-locations.ndjson");
            let mut file = new_file(&path)?;
            for location in locations {
                line(&mut file, &location)?;
            }
            manifest.push(
                json!({"path":relative_path(&path,&output)?,"fingerprint":finish_file(&path,file)?}),
            );
        }
        manifest.push(
            json!({"path":"处理范围.md","fingerprint":finish_file(&scope_note, scope_file)?}),
        );
        let scope_kind = if summary.out_of_scope_pages == 0 {
            "all_physical_pages"
        } else {
            "selected_physical_page_ranges"
        };
        let report = json!({"schema_version":1,"run_id":run_id,"scope":scope_kind,"scope_schema_version":1,"summary":&summary,
        "knowledge_status":&summary.knowledge_status,"scientific_quality":&summary.scientific_quality,"raw_pdf_included":include_original,
        "notes_style":if include_original {BOOK_STYLE} else if reading {READING_STYLE} else {LEGACY_STYLE},"manifest":"export-manifest.json","files":&manifest});
        let scope_json = output.join("处理范围.json");
        save_artifact(&scope_json, &serde_json::to_vec_pretty(&report).unwrap())?;
        manifest.push(json!({"path":"处理范围.json","fingerprint":fingerprint(&scope_json)?}));
        verify_directory_identity(&output, &output_handle)?;
        verify_directory_identity(&notes, &notes_handle)?;
        verify_directory_identity(&index, &index_handle)?;
        Ok((report, manifest))
    })();
    let (report, manifest) = match result {
        Ok(result) => result,
        Err(failure) => {
            return Err(record_failed_staging(
                &output,
                run_id,
                failure,
                Some(staging_identity),
            ));
        }
    };
    if let Err(failure) =
        finalize_export_with_truth(project, &output, run_id, &summary, &manifest, &truth)
    {
        return Err(record_failed_staging(
            &output,
            run_id,
            failure,
            Some(staging_identity),
        ));
    }
    if let Err(failure) = verify_directory_identity(&output, &output_handle) {
        return Err(record_failed_staging(
            &output,
            run_id,
            error(
                "COMPILE_EXPORT_PATH",
                format!(
                    "暂存目录身份在发布前发生变化，已停止发布（{failure}）；暂存保留在 {}。",
                    output.display()
                ),
            ),
            Some(staging_identity),
        ));
    }
    if let Err(failure) = verify_directory_identity(&parent, &parent_handle) {
        return Err(record_failed_staging(
            &output,
            run_id,
            error(
                "COMPILE_EXPORT_PATH",
                format!(
                    "输出父目录身份在发布前发生变化，已停止发布（{failure}）；暂存保留在 {}。",
                    output.display()
                ),
            ),
            Some(staging_identity),
        ));
    }
    // Windows refuses to rename a directory while this process still holds a
    // handle to it, so every directory handle must be released before the
    // final staging check and publish.
    drop(output_handle);
    drop(parent_handle);
    if let Err(failure) = publish_checked(
        &output,
        &destination,
        staging_identity,
        parent_identity,
        publish_directory_noreplace,
        |ms| std::thread::sleep(std::time::Duration::from_millis(ms)),
    ) {
        let message = if matches!(failure.raw_os_error(), Some(32 | 33)) {
            format!(
                "文件仍被占用，未能发布笔记。请稍后重新导出，无需再次请求模型。临时目录不能当作成品。原始错误为 {failure}"
            )
        } else {
            format!("目录级发布失败（{failure}）。")
        };
        return Err(record_failed_staging(
            &output,
            run_id,
            error("COMPILE_EXPORT_PATH", message),
            Some(staging_identity),
        ));
    }
    if let Err(failure) = verify_directory_identity_data(&destination, staging_identity) {
        // destination 已不是本次暂存目录（例如被替换为符号链接）时，
        // 绝不能再向其中写失败标记，否则可能写到无关目标。
        return Err(error(
            "COMPILE_EXPORT_PATH",
            format!(
                "发布后的目标目录身份与暂存目录不一致（{failure}）；为避免写入非本次导出的目录，未写入未完成标记，请人工检查 {}。",
                destination.display()
            ),
        ));
    }
    if let Err(failure) = verify_directory_identity_data(&parent, parent_identity) {
        return Err(record_failed_destination(&destination, run_id, failure));
    }
    // 目录发布后、删除 incomplete 前再次整树扫描。只有 destination 上
    // complete+incomplete 的发布态通过，才允许进入终态。
    if let Err(failure) = validate_publish_bundle_with_truth(
        Some(project),
        &destination,
        run_id,
        &summary,
        &manifest,
        Some(&truth),
    ) {
        return Err(record_failed_destination(&destination, run_id, failure));
    }
    // 删除 incomplete 是最后一个可能失败的步骤。此前的 Published 扫描已
    // 在 complete+incomplete 状态下校验完整树；删除成功后不再执行任何
    // 可失败校验，只做尽力而为的目录同步。因此目录要么是可诊断的
    // complete+incomplete 中间态，要么是已提交的完整导出，不会出现
    // “complete 清单已发布但内容未经校验”的失败态。
    if let Err(failure) = remove_file_exact(&destination.join(INCOMPLETE_MARKER)) {
        return Err(record_failed_destination(&destination, run_id, failure));
    }
    // Windows 目录同步为 no-op；Unix 上的同步失败也不撤销已提交的删除。
    let _ = sync_output_directory(&destination);
    let _ = sync_output_directory(&parent);
    Ok(report)
}

fn validate_incomplete_marker(path: &Path, run_id: &str) -> Result<(), ProjectError> {
    let raw = read_bounded(path, MAX_CONTROL_BYTES, "未完成标记")?;
    let value = strict_json(&raw, "未完成标记")?;
    if !value.is_object()
        || value.get("schema_version").and_then(Value::as_u64) != Some(1)
        || value.get("run_id").and_then(Value::as_str) != Some(run_id)
    {
        return Err(integrity("未完成标记控制字段无效。"));
    }
    if value.get("status").and_then(Value::as_str) != Some("incomplete") {
        return Err(integrity("未完成标记必须声明 incomplete 状态。"));
    }
    match value.get("error_code") {
        None => {}
        Some(Value::String(code)) if !code.is_empty() => {}
        Some(_) => return Err(integrity("未完成标记的错误代码必须是字符串。")),
    }
    Ok(())
}

fn scope_note_header(summary: &RunSummary) -> String {
    let pending = summary
        .units_total
        .saturating_sub(summary.units_confirmed)
        .saturating_sub(summary.units_failed);
    format!(
        "# 处理范围\n\n原书共 {} 个物理页；本次选择 {} 页，范围外 {} 页。范围内已尝试准备 {} 页，尚未准备 {} 页，失败 {} 页（失败页可同时计入已尝试准备）。确认 {} 个片段，失败 {} 个片段，尚待处理 {} 个片段，待OCR {} 页，空白 {} 页。\n\n已保存候选原子 {} 个，均未独立核验。证据定位不代表语义支持，语义未核验。逐条处置 {} 条，其中拒绝 {} 条；旧批次无处置记录时不推断零遗漏。预算为本任务此 IR 修订的固定累计快照，实时余额以权威账本为准。原始PDF未随笔记打包。\n",
        summary.physical_pages,
        summary.selected_pages,
        summary.out_of_scope_pages,
        summary.prepared_pages,
        summary.unprepared_pages,
        summary.failed_pages,
        summary.units_confirmed,
        summary.units_failed,
        pending,
        summary.pending_ocr_pages,
        summary.blank_pages,
        summary.atoms,
        summary.dispositions,
        summary.rejected_candidates
    )
}

fn canonical_scope_note(
    summary: &RunSummary,
    page_order: &[(String, u32)],
    pages: &BTreeMap<(String, u32), PageRow>,
    issues: &[Value],
    locations: &BTreeMap<(String, u32), Value>,
    precise: bool,
) -> Result<String, ProjectError> {
    let mut text = scope_note_header(summary);
    if !precise {
        return Ok(text);
    }
    writeln!(
        text,
        "\n## 尚未解决的页与原图定位\n\n以下位置只固定原件与区域，不代表图、表或公式已经解释。坐标使用保存页的 PDF 显示坐标；原件保留在项目中。\n"
    )
    .map_err(|_| error("COMPILE_ENCODING", "处理范围正文编码失败。"))?;
    for key in page_order {
        let page = pages
            .get(key)
            .ok_or_else(|| integrity("处理范围正文缺少页面索引。"))?;
        if !page.in_scope {
            continue;
        }
        let number = key.1;
        let source = key.0.as_str();
        let Some(pin) = page.page_sha256.as_deref() else {
            writeln!(
                text,
                "- 物理页 {number}（来源 {}）：尚未准备，原图区域未判断。",
                precise_literal(source)
            )
            .map_err(|_| error("COMPILE_ENCODING", "处理范围正文编码失败。"))?;
            continue;
        };
        let unresolved_status = matches!(
            page.status.as_str(),
            "needs_review" | "needs_ocr" | "failed"
        );
        let pending = page_pending_units(page);
        if !page_needs_location(page) {
            continue;
        }
        let location = locations
            .get(key)
            .ok_or_else(|| integrity("处理范围正文缺少来源定位记录。"))?;
        let geometry = location
            .get("geometry")
            .ok_or_else(|| integrity("处理范围正文缺少页面几何信息。"))?;
        writeln!(text, "\n### 物理页 {number}\n\n来源：{}；原件 SHA-256：{}；页 SHA-256：{}；页状态：{}。失败片段 {} 个，尚待处理 {pending} 个。\n", precise_literal(source), page.source_sha256, pin, precise_literal(&page.status), page.units_failed)
            .map_err(|_| error("COMPILE_ENCODING", "处理范围正文编码失败。"))?;
        writeln!(
            text,
            "原页尺寸与坐标系：{}。坐标直接沿用保存页，不再次旋转。\n",
            precise_literal(&geometry.to_string())
        )
        .map_err(|_| error("COMPILE_ENCODING", "处理范围正文编码失败。"))?;
        if unresolved_status && page.source_issues.is_empty() {
            writeln!(
                text,
                "原页状态仍待核对，未提供逐项问题代码；下列位置仅保留原页与可用候选区域。\n"
            )
            .map_err(|_| error("COMPILE_ENCODING", "处理范围正文编码失败。"))?;
        }
        for issue in &page.source_issues {
            writeln!(
                text,
                "- {}：{}",
                precise_literal(issue["code"].as_str().unwrap_or("SOURCE_REVIEW")),
                precise_literal(issue["message"].as_str().unwrap_or("原页保留待核对问题。"))
            )
            .map_err(|_| error("COMPILE_ENCODING", "处理范围正文编码失败。"))?;
        }
        for issue in &page.compile_issues {
            let cut = issue["cut_byte"]
                .as_u64()
                .ok_or_else(|| integrity("处理范围正文的片段边界缺少字节切点。"))?;
            writeln!(
                text,
                "- 编译切分 {}（UTF-8 字节切点 {cut}）：{}",
                precise_literal(
                    issue["code"]
                        .as_str()
                        .unwrap_or(model::FRAGMENT_BOUNDARY_CODE)
                ),
                precise_literal(
                    issue["message"]
                        .as_str()
                        .unwrap_or("需结合相邻原文核对边界。")
                )
            )
            .map_err(|_| error("COMPILE_ENCODING", "处理范围正文编码失败。"))?;
        }
        for issue in &page.partial_rejections {
            writeln!(text, "{}", partial_rejection_line(issue)?)
                .map_err(|_| error("COMPILE_ENCODING", "处理范围正文编码失败。"))?;
        }
        writeln!(
            text,
            "以下为同页保留的候选图、表或公式区域；页级问题尚未逐项对应到区域。\n"
        )
        .map_err(|_| error("COMPILE_ENCODING", "处理范围正文编码失败。"))?;
        let regions = location
            .get("regions")
            .and_then(Value::as_array)
            .ok_or_else(|| integrity("处理范围正文缺少候选区域清单。"))?;
        for region in regions {
            let region_id = region["region_id"]
                .as_str()
                .ok_or_else(|| integrity("处理范围正文缺少区域标识。"))?;
            writeln!(
                text,
                "- 原图区域 {}（{}；区域标识 {}）：{}；坐标范围：{}；资产描述：{}",
                region["ordinal"],
                precise_literal(region["kind"].as_str().unwrap_or("未知")),
                precise_literal(region_id),
                precise_literal(&region["bbox"].to_string()),
                precise_literal(region["bbox_scope"].as_str().unwrap_or("原区域")),
                precise_literal(&region["assets"].to_string())
            )
            .map_err(|_| error("COMPILE_ENCODING", "处理范围正文编码失败。"))?;
        }
        if regions.is_empty() {
            writeln!(text, "该问题目前只固定到整页，较小的图或公式区域尚未知。\n")
                .map_err(|_| error("COMPILE_ENCODING", "处理范围正文编码失败。"))?;
        }
    }
    writeln!(text, "\n## 其他待核对事项\n")
        .map_err(|_| error("COMPILE_ENCODING", "处理范围正文编码失败。"))?;
    for issue in issues {
        if issue["scope"]
            .as_str()
            .is_some_and(|scope| scope.starts_with("page:"))
        {
            continue;
        }
        writeln!(
            text,
            "- {}（{}）：{}",
            precise_literal(issue["code"].as_str().unwrap_or("SOURCE_REVIEW")),
            precise_literal(issue["scope"].as_str().unwrap_or("未知范围")),
            precise_literal(&issue["detail"].to_string())
        )
        .map_err(|_| error("COMPILE_ENCODING", "处理范围正文编码失败。"))?;
    }
    Ok(text)
}

fn canonical_expected_paths(
    note_paths: &BTreeMap<String, String>,
    precise: bool,
) -> BTreeSet<String> {
    let mut expected = BTreeSet::new();
    expected.insert("学习笔记.md".to_string());
    expected.insert(".noetome-index/notes.ndjson".to_string());
    expected.insert(".noetome-index/note-blocks.ndjson".to_string());
    expected.extend(note_paths.values().cloned());
    for kind in ["concepts", "atoms", "evidence", "issues", "pages", "units"] {
        expected.insert(format!(".noetome-index/{kind}.ndjson"));
    }
    expected.insert("source-index.json".to_string());
    expected.insert("处理范围.md".to_string());
    expected.insert("处理范围.json".to_string());
    if precise {
        expected.insert(".noetome-index/source-locations.ndjson".to_string());
    }
    expected
}

#[derive(Clone)]
struct PageRow {
    source_sha256: String,
    page_sha256: Option<String>,
    in_scope: bool,
    status: String,
    units_total: u64,
    units_confirmed: u64,
    units_failed: u64,
    compile_issues: Vec<Value>,
    source_issues: Vec<Value>,
    partial_rejections: Vec<Value>,
}

#[derive(Clone)]
struct UnitRow {
    source_id: String,
    source_sha256: String,
    page_number: u32,
    page_sha256: String,
    start_byte: u64,
    end_byte: u64,
}

fn page_pending_units(row: &PageRow) -> u64 {
    row.units_total
        .saturating_sub(row.units_confirmed)
        .saturating_sub(row.units_failed)
}

fn needs_location(
    unresolved_status: bool,
    failed: u64,
    pending: u64,
    source: &[Value],
    compile: &[Value],
    partial: &[Value],
) -> bool {
    unresolved_status
        || failed > 0
        || pending > 0
        || !source.is_empty()
        || !compile.is_empty()
        || !partial.is_empty()
}

fn page_needs_location(row: &PageRow) -> bool {
    row.in_scope
        && row.page_sha256.is_some()
        && needs_location(
            matches!(row.status.as_str(), "needs_review" | "needs_ocr" | "failed"),
            row.units_failed,
            page_pending_units(row),
            &row.source_issues,
            &row.compile_issues,
            &row.partial_rejections,
        )
}

fn visible_page_regions(page: &Value, pin: &str) -> Result<Vec<Value>, ProjectError> {
    let regions = page["regions"]
        .as_array()
        .ok_or_else(|| integrity("保存页区域清单不可读。"))?;
    let width = page["width_pt"]
        .as_f64()
        .filter(|value| value.is_finite() && *value > 0.0)
        .ok_or_else(|| integrity("保存页宽度无效。"))?;
    let height = page["height_pt"]
        .as_f64()
        .filter(|value| value.is_finite() && *value > 0.0)
        .ok_or_else(|| integrity("保存页高度无效。"))?;
    let mut retained_regions = Vec::new();
    for (position, region) in regions.iter().enumerate() {
        if !region.is_object() {
            return Err(integrity("保存页区域不是对象。"));
        }
        let ordinal = region["ordinal"]
            .as_u64()
            .ok_or_else(|| integrity("保存页区域缺少序号。"))?;
        if ordinal != position as u64 {
            return Err(integrity(format!(
                "保存页区域序号不连续：期望 {position}，实际 {ordinal}。"
            )));
        }
        if !matches!(
            region["kind"].as_str(),
            Some("image" | "vector" | "image_body" | "chart_body" | "table_body" | "equation")
        ) {
            continue;
        }
        let bbox = region["bbox"]
            .as_array()
            .filter(|bbox| bbox.len() == 4)
            .ok_or_else(|| integrity("保存页候选区域坐标无效。"))?;
        let mut coordinates = [0f64; 4];
        for (index, value) in bbox.iter().enumerate() {
            coordinates[index] = value
                .as_f64()
                .filter(|value| value.is_finite())
                .ok_or_else(|| integrity("保存页候选区域坐标无效。"))?;
        }
        let [x0, y0, x1, y1] = coordinates;
        let is_vector_line = region["kind"].as_str() == Some("vector");
        if x1 < x0 || y1 < y0 || (!is_vector_line && (x1 <= x0 || y1 <= y0)) {
            return Err(integrity("保存页候选区域面积必须为正。"));
        }
        if x0 < -1.0 || y0 < -1.0 || x1 > width + 1.0 || y1 > height + 1.0 {
            return Err(integrity("保存页候选区域坐标超出页面。"));
        }
        if let Some(assets) = region.get("assets") {
            let assets = assets
                .as_array()
                .ok_or_else(|| integrity("保存页候选区域资产不是数组。"))?;
            if assets.iter().any(|asset| {
                !asset.as_object().is_some_and(|value| !value.is_empty())
                    && !asset.as_str().is_some_and(|value| !value.is_empty())
            }) {
                return Err(integrity("保存页候选区域资产为空或格式无效。"));
            }
        }
        if let Some(scope) = region.get("bbox_scope") {
            if !matches!(scope.as_str(), Some("region" | "parent_block")) {
                return Err(integrity("保存页候选区域坐标范围枚举无效。"));
            }
        }
        let legacy_id = format!("{pin}:r{ordinal}");
        let region_id = region["region_id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .unwrap_or(&legacy_id);
        let mut retained = region.clone();
        retained["region_id"] = json!(region_id);
        retained_regions.push(retained);
    }
    Ok(retained_regions)
}

struct PageTruthCache<'a> {
    project: &'a Path,
    pages: BTreeMap<(String, u32, String), Value>,
}

impl<'a> PageTruthCache<'a> {
    fn new(project: &'a Path) -> Self {
        Self {
            project,
            pages: BTreeMap::new(),
        }
    }

    fn page(
        &mut self,
        source_id: &str,
        page_number: u32,
        page_sha256: &str,
    ) -> Result<&Value, ProjectError> {
        let key = (source_id.to_string(), page_number, page_sha256.to_string());
        if !self.pages.contains_key(&key) {
            let page = corpus::page_revision(self.project, source_id, page_number, page_sha256)
                .map_err(|failure| {
                    integrity(format!(
                        "无法读取保存页真值（{source_id} 第{page_number}页）：{failure}。"
                    ))
                })?;
            // corpus::page_revision -> checked_page 会先对保存页 bytes 做
            // SHA-256 校验，只有等于入参 page_sha256 才会返回 page。生产路径
            // 因此必然以数据库页摘要为准；page JSON 本身没有 page_sha256 列，
            // 下面的可选比较只是额外的防御性检查。
            if !page.is_object()
                || page["source_id"].as_str() != Some(source_id)
                || page["page_number"].as_u64() != Some(u64::from(page_number))
                || page["text"].as_str().is_none()
                || page
                    .get("page_sha256")
                    .is_some_and(|sha| sha.as_str() != Some(page_sha256))
            {
                return Err(integrity(format!(
                    "保存页真值身份不一致：{source_id} 第{page_number}页。"
                )));
            }
            self.pages.insert(key.clone(), page);
        }
        self.pages
            .get(&key)
            .ok_or_else(|| integrity("保存页真值缓存不可读。"))
    }
}

#[derive(Default)]
pub(super) struct ExportTruth {
    budget: store::ExportBudget,
    dispositions: Vec<Value>,
    concepts: Vec<Value>,
    atoms: Vec<Value>,
    atom_concepts: BTreeMap<String, BTreeSet<String>>,
    evidence_by_id: BTreeMap<String, Value>,
    unit_by_id: BTreeMap<String, Value>,
}

fn query_all(
    snapshot: &store::ReadSnapshot<'_>,
    run_id: &str,
    kind: &str,
) -> Result<Vec<Value>, ProjectError> {
    let mut items = Vec::new();
    let mut offset = 0u64;
    loop {
        let page = snapshot.query(run_id, kind, offset, 50, "")?;
        let batch = page["items"]
            .as_array()
            .ok_or_else(|| integrity(format!("{kind} 真值分页不可读。")))?;
        if batch.is_empty() {
            break;
        }
        for item in batch {
            if !item.is_object() {
                return Err(integrity(format!("{kind} 真值不是对象。")));
            }
            items.push(item.clone());
        }
        offset = offset
            .checked_add(batch.len() as u64)
            .ok_or_else(|| integrity(format!("{kind} 真值分页偏移溢出。")))?;
    }
    Ok(items)
}

fn load_export_truth(
    snapshot: &store::ReadSnapshot<'_>,
    run_id: &str,
) -> Result<ExportTruth, ProjectError> {
    snapshot.verify_dispositions(run_id)?;
    let concepts = query_all(snapshot, run_id, "concepts")?;
    let atoms = query_all(snapshot, run_id, "atoms")?;
    let evidence = query_all(snapshot, run_id, "evidence")?;
    let units = query_all(snapshot, run_id, "units")?;
    let mut evidence_by_id = BTreeMap::new();
    for item in &evidence {
        let id = item["evidence_id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .ok_or_else(|| integrity("证据真值缺少身份。"))?;
        if evidence_by_id
            .insert(id.to_string(), item.clone())
            .is_some()
        {
            return Err(integrity(format!("编译库包含重复证据：{id}。")));
        }
    }
    let mut unit_by_id = BTreeMap::new();
    for item in &units {
        let id = item["unit_id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .ok_or_else(|| integrity("单元真值缺少身份。"))?;
        if unit_by_id.insert(id.to_string(), item.clone()).is_some() {
            return Err(integrity(format!("编译库包含重复单元：{id}。")));
        }
    }
    Ok(ExportTruth {
        budget: snapshot.export_budget(run_id)?,
        dispositions: query_all(snapshot, run_id, "dispositions")?,
        concepts,
        atoms,
        atom_concepts: snapshot.atom_concept_links(run_id)?,
        evidence_by_id,
        unit_by_id,
    })
}

fn load_export_truth_from_store(project: &Path, run_id: &str) -> Result<ExportTruth, ProjectError> {
    let store = required(project)?;
    let snapshot = store.read_snapshot()?;
    load_export_truth(&snapshot, run_id)
}

type UnitTruth = ExportTruth;

fn check_note_size(body: &str) -> Result<(), ProjectError> {
    if body.len() as u64 > MAX_NOTE_BYTES {
        return Err(integrity("生成的笔记正文超过允许的大小上限。"));
    }
    Ok(())
}

fn append_precise_details(
    text: &mut String,
    atom: &Value,
    evidence_by_id: &BTreeMap<String, Value>,
    layout: Option<&ReadingLayout>,
) -> Result<(), ProjectError> {
    let measurement = &atom["measurement"];
    if !measurement.is_null() {
        let unit = measurement["unit"].as_str().unwrap_or("");
        let description = match measurement["value_status"].as_str() {
            Some("known") => format!(
                "数值：{} {}。",
                precise_literal(
                    measurement["value"]
                        .as_str()
                        .ok_or_else(|| error("COMPILE_EXPORT", "已知数值缺少值。"))?
                ),
                precise_literal(unit)
            ),
            Some("unknown") => format!(
                "数值：未知；单位：{}。",
                if unit.is_empty() {
                    "未知".to_string()
                } else {
                    precise_literal(unit)
                }
            ),
            Some("not_applicable") => "数值：不适用。".to_string(),
            _ => return Err(error("COMPILE_EXPORT", "数值状态不可读。")),
        };
        let _ = writeln!(text, "{description}\n");
        let conditions = measurement["conditions"]
            .as_array()
            .ok_or_else(|| error("COMPILE_EXPORT", "测量条件不可读。"))?;
        if !conditions.is_empty() {
            let conditions = conditions
                .iter()
                .map(|value| {
                    value
                        .as_str()
                        .map(precise_literal)
                        .ok_or_else(|| error("COMPILE_EXPORT", "测量条件不是文本。"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            let _ = writeln!(text, "测量条件：{}。\n", conditions.join("；"));
        }
    }
    check_note_size(text)?;
    for link in atom["evidence_links"]
        .as_array()
        .ok_or_else(|| error("COMPILE_EXPORT", "原子证据关系不可读。"))?
    {
        let id = link["evidence_id"]
            .as_str()
            .ok_or_else(|| error("COMPILE_EXPORT", "证据身份缺失。"))?;
        let evidence = evidence_by_id
            .get(id)
            .ok_or_else(|| integrity(format!("原子引用未知证据：{id}。")))?;
        let relation = match link["relation"].as_str() {
            Some("supports") => "来源支持",
            Some("qualifies") => "限定依据",
            Some("refutes") => "反证依据，尚待核对",
            _ => return Err(error("COMPILE_EXPORT", "证据关系不受支持。")),
        };
        let number = evidence["page_number"]
            .as_u64()
            .ok_or_else(|| error("COMPILE_EXPORT", "证据物理页缺失。"))?;
        let quote = evidence["quote"]
            .as_str()
            .ok_or_else(|| error("COMPILE_EXPORT", "证据引文缺失。"))?;
        if let Some(layout) = layout {
            let caption = if link["relation"] == "supports" {
                "原文"
            } else {
                relation
            };
            let source = layout.source_name(evidence)?;
            let _ = writeln!(
                text,
                "{caption}（{source} · 物理页 {number}）：{}\n",
                precise_literal(quote)
            );
        } else {
            let _ = writeln!(
                text,
                "{relation}（物理页 {number}）：{}\n",
                precise_literal(quote)
            );
        }
        check_note_size(text)?;
    }
    Ok(())
}

struct RenderedNote {
    note_id: String,
    revision: Value,
    title: String,
    path: String,
    body: String,
    blocks: Vec<Value>,
}

impl RenderedNote {
    fn index_entry(&self) -> Value {
        json!({"note_id":self.note_id,"revision":self.revision,"title":self.title,
               "path":self.path,"blocks":self.blocks.len() as u64})
    }
}

fn render_notes(
    concepts: &[Value],
    atoms: &[Value],
    evidence_by_id: &BTreeMap<String, Value>,
    precise: bool,
    layout: Option<&ReadingLayout>,
    mut visit: impl FnMut(RenderedNote) -> Result<(), ProjectError>,
) -> Result<(), ProjectError> {
    let mut by_concept = by_concept::group(concepts, atoms, precise)?;
    let mut legacy_emitted = BTreeSet::new();
    let text_literal = if precise { precise_literal } else { literal };
    for concept in concepts {
        let id = concept["concept_id"]
            .as_str()
            .ok_or_else(|| error("COMPILE_EXPORT", "概念身份缺失。"))?;
        if !canonical_uuid(id) {
            return Err(error("COMPILE_EXPORT", "概念身份不是规范持久UUID。"));
        }
        let title = concept["canonical_name"]
            .as_str()
            .ok_or_else(|| error("COMPILE_EXPORT", "概念名称缺失。"))?;
        let (path, mut body) = if let Some(layout) = layout {
            (
                layout.path(id)?.to_owned(),
                ReadingLayout::properties(title)?,
            )
        } else {
            (format!("知识/{id}.md"), String::new())
        };
        let _ = writeln!(body, "# {}\n", text_literal(title));
        let _ = writeln!(body, "候选草稿，语义未核验。证据位置不代表主张得到支持。\n");
        let aliases = concept["aliases"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(text_literal)
            .collect::<Vec<_>>();
        if !aliases.is_empty() {
            let _ = writeln!(body, "相关称谓：{}。\n", aliases.join("、"));
        }
        check_note_size(&body)?;
        let members = by_concept
            .remove(id)
            .ok_or_else(|| integrity("概念关联索引缺失。"))?;
        let mut ordinal = 0u64;
        let mut blocks = Vec::new();
        let sections: &[(&str, &str)] = if precise {
            &[("", "知识与过程")]
        } else {
            &[
                ("definition", "概念与定义"),
                ("statement", "机制与事实"),
                ("comparison_value", "条件与数值"),
            ]
        };
        for &(kind, heading) in sections {
            let mut heading_written = false;
            for &atom in &members {
                if !precise && atom["kind"] != kind {
                    continue;
                }
                let atom_id = atom["atom_id"]
                    .as_str()
                    .ok_or_else(|| error("COMPILE_EXPORT", "原子身份缺失。"))?;
                if !valid_marker_atom_id(atom_id) {
                    return Err(error("COMPILE_EXPORT", "原子身份不能写入笔记块标记。"));
                }
                if !precise && !legacy_emitted.insert(atom_id) {
                    continue;
                }
                if !heading_written {
                    let _ = writeln!(body, "## {heading}\n");
                    heading_written = true;
                }
                let _ = writeln!(
                    body,
                    "<!-- noetome-block ordinal={ordinal} atom_id={atom_id} -->"
                );
                let content = atom["content"]
                    .as_str()
                    .ok_or_else(|| error("COMPILE_EXPORT", "原子正文缺失。"))?;
                if layout.is_some() {
                    let _ = writeln!(
                        body,
                        "{} ^{}\n",
                        text_literal(content),
                        reading_layout::anchor(atom_id)
                    );
                } else {
                    let _ = writeln!(body, "{}\n", text_literal(content));
                }
                let qualifiers = atom["qualifiers"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(text_literal)
                    .collect::<Vec<_>>();
                if !qualifiers.is_empty() {
                    let _ = writeln!(body, "适用条件、单位与例外：{}。\n", qualifiers.join("；"));
                }
                check_note_size(&body)?;
                if precise {
                    append_precise_details(&mut body, atom, evidence_by_id, layout)?;
                }
                if layout.is_some() {
                    let _ = writeln!(
                        body,
                        "[返回学习笔记](../学习笔记.md#^{})\n",
                        reading_layout::anchor(atom_id)
                    );
                    check_note_size(&body)?;
                }
                blocks.push(json!({"note_id":id,"path":path,"section":heading,"block_ordinal":ordinal,
                    "atom_id":atom_id,"atom_revision":atom["revision"],"evidence_links":atom["evidence_links"]}));
                ordinal += 1;
            }
        }
        if layout.is_some() && blocks.is_empty() {
            body.push_str("[返回学习笔记](../学习笔记.md)\n");
            check_note_size(&body)?;
        }
        visit(RenderedNote {
            note_id: id.to_string(),
            revision: concept["revision"].clone(),
            title: title.to_string(),
            path,
            body,
            blocks,
        })?;
    }
    Ok(())
}

fn page_text_slice<'a>(
    text: &'a str,
    start: u64,
    end: u64,
    label: &str,
) -> Result<&'a str, ProjectError> {
    let start = usize::try_from(start).map_err(|_| integrity(format!("{label}起点超出范围。")))?;
    let end = usize::try_from(end).map_err(|_| integrity(format!("{label}终点超出范围。")))?;
    if start > end {
        return Err(integrity(format!("{label}字节范围无效。")));
    }
    text.get(start..end)
        .ok_or_else(|| integrity(format!("{label}不是保存页的UTF8切片。")))
}

fn page_geometry(page: &Value) -> Result<Value, ProjectError> {
    let width = page["width_pt"]
        .as_f64()
        .filter(|value| value.is_finite() && *value > 0.0)
        .ok_or_else(|| integrity("保存页宽度无效。"))?;
    let height = page["height_pt"]
        .as_f64()
        .filter(|value| value.is_finite() && *value > 0.0)
        .ok_or_else(|| integrity("保存页高度无效。"))?;
    if let Some(rotation) = page.get("rotation") {
        if !rotation.is_null() && !rotation.as_f64().is_some_and(|value| value.is_finite()) {
            return Err(integrity("保存页旋转字段无效。"));
        }
    }
    if !page["geometry"].is_object() {
        return Err(integrity("保存页坐标系无效。"));
    }
    let _ = (width, height);
    Ok(
        json!({"width_pt":page["width_pt"],"height_pt":page["height_pt"],"rotation":page["rotation"],"geometry":page["geometry"]}),
    )
}

fn validate_issue_reference(
    issue: &Value,
    issue_ids: &BTreeSet<String>,
) -> Result<(), ProjectError> {
    if !issue.is_object() {
        return Err(integrity("页面问题引用不是对象。"));
    }
    if let Some(id) = issue.get("issue_id") {
        let id = id
            .as_str()
            .filter(|id| !id.is_empty())
            .ok_or_else(|| integrity("页面问题引用身份无效。"))?;
        if !issue_ids.contains(id) {
            return Err(integrity(format!("页面问题引用未知事项：{id}。")));
        }
        return Ok(());
    }
    if !issue
        .get("code")
        .and_then(Value::as_str)
        .is_some_and(|code| !code.is_empty())
    {
        return Err(integrity("页级问题缺少非空代码。"));
    }
    if issue.get("scope").is_some() || issue.get("resolution").is_some() {
        return Err(integrity("页级问题包含事项表字段。"));
    }
    Ok(())
}

fn validate_compile_issue_reference(
    issue: &Value,
    source_id: &str,
    page_number: u32,
    page_sha256: Option<&str>,
) -> Result<(), ProjectError> {
    let object = issue
        .as_object()
        .ok_or_else(|| integrity("页面编译问题不是对象。"))?;
    if object.keys().any(|key| {
        !matches!(
            key.as_str(),
            "code" | "message" | "source_id" | "page_number" | "page_sha256" | "cut_byte"
        )
    }) {
        return Err(integrity("页面编译问题包含未知字段。"));
    }
    if issue.get("code").and_then(Value::as_str) != Some(model::FRAGMENT_BOUNDARY_CODE) {
        return Err(integrity("页面编译问题代码无效。"));
    }
    if issue.get("source_id").and_then(Value::as_str) != Some(source_id)
        || issue.get("page_number").and_then(Value::as_u64) != Some(page_number as u64)
        || issue.get("page_sha256").and_then(Value::as_str) != page_sha256
    {
        return Err(integrity("页面编译问题未绑定当前页面。"));
    }
    if !issue
        .get("cut_byte")
        .and_then(Value::as_u64)
        .is_some_and(|cut| cut > 0)
    {
        return Err(integrity("页面编译问题切分位置无效。"));
    }
    if let Some(message) = issue.get("message") {
        if !message.is_string() {
            return Err(integrity("页面编译问题说明不是字符串。"));
        }
    }
    Ok(())
}

fn validate_scope_note(
    output: &Path,
    summary: &RunSummary,
    declared: &BTreeMap<String, (u64, String)>,
    page_order: &[(String, u32)],
    pages: &BTreeMap<(String, u32), PageRow>,
    issues: &[Value],
    locations: &BTreeMap<(String, u32), Value>,
    precise: bool,
) -> Result<(), ProjectError> {
    if !declared.contains_key("处理范围.md") {
        return Err(integrity("导出清单缺少处理范围.md。"));
    }
    let path = output.join("处理范围.md");
    let text = read_text_bounded(&path, MAX_NOTE_BYTES, "处理范围.md")?;
    let expected = canonical_scope_note(summary, page_order, pages, issues, locations, precise)?;
    if text != expected {
        return Err(integrity("处理范围.md正文与运行摘要不一致。"));
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BundlePhase {
    PreManifest,
    Published,
    Final,
}

pub(super) fn validate_export_bundle(
    output: &Path,
    run_id: &str,
    summary: &RunSummary,
    manifest: &[Value],
) -> Result<(), ProjectError> {
    validate_export_bundle_with_project(None, output, run_id, summary, manifest)
}

pub(super) fn validate_export_bundle_with_project(
    project: Option<&Path>,
    output: &Path,
    run_id: &str,
    summary: &RunSummary,
    manifest: &[Value],
) -> Result<(), ProjectError> {
    let incomplete = path_exists(&output.join(INCOMPLETE_MARKER))?;
    let complete = path_exists(&output.join(COMPLETE_MANIFEST))?;
    let phase = match (incomplete, complete) {
        (true, true) => {
            return Err(integrity(
                "导出目录同时存在完整清单与未完成标记，导出束状态不可信。",
            ));
        }
        (true, false) => BundlePhase::PreManifest,
        (false, true) => BundlePhase::Final,
        (false, false) => BundlePhase::PreManifest,
    };
    validate_export_bundle_phase(project, output, run_id, summary, manifest, None, phase)
}

pub(super) fn validate_publish_bundle(
    project: Option<&Path>,
    output: &Path,
    run_id: &str,
    summary: &RunSummary,
    manifest: &[Value],
) -> Result<(), ProjectError> {
    validate_publish_bundle_with_truth(project, output, run_id, summary, manifest, None)
}

pub(super) fn validate_publish_bundle_with_truth(
    project: Option<&Path>,
    output: &Path,
    run_id: &str,
    summary: &RunSummary,
    manifest: &[Value],
    unit_truth: Option<&UnitTruth>,
) -> Result<(), ProjectError> {
    validate_export_bundle_phase(
        project,
        output,
        run_id,
        summary,
        manifest,
        unit_truth,
        BundlePhase::Published,
    )
}

fn validate_export_bundle_phase(
    project: Option<&Path>,
    output: &Path,
    run_id: &str,
    summary: &RunSummary,
    manifest: &[Value],
    unit_truth: Option<&UnitTruth>,
    phase: BundlePhase,
) -> Result<(), ProjectError> {
    if summary.run_id != run_id {
        return Err(integrity("导出摘要与运行身份不一致。"));
    }
    let stored = match project {
        Some(project) if unit_truth.is_none() => {
            Some(load_export_truth_from_store(project, run_id)?)
        }
        _ => None,
    };
    let unit_truth = unit_truth.or(stored.as_ref());
    if unit_truth.is_some_and(|saved| {
        summary.budget_version.as_ref() != Some(&saved.budget.version)
            || summary.budget.as_ref() != Some(&saved.budget.saved)
            || summary.has_recoverable_attempt != saved.budget.recoverable
    }) {
        return Err(integrity("导出摘要与同一进度的冻结预算不一致。"));
    }
    let declared = declared_files(manifest)?;
    validate_bundle_controls(output, run_id, phase)?;
    verify_declared_files(output, &declared)?;
    let (files, directories) = scan_export_tree(output)?;
    let mut allowed_files = declared.keys().cloned().collect::<BTreeSet<_>>();
    if path_exists(&output.join("compile-export.incomplete.json"))? {
        allowed_files.insert("compile-export.incomplete.json".into());
    }
    if path_exists(&output.join("export-manifest.json"))? {
        allowed_files.insert("export-manifest.json".into());
    }
    for file in &files {
        if !allowed_files.contains(file) {
            return Err(integrity(format!("导出目录存在未声明文件：{file}。")));
        }
    }
    for path in declared.keys() {
        if !files.contains(path.as_str()) {
            return Err(integrity(format!("导出清单声明的文件缺失：{path}。")));
        }
    }
    let mut expected_directories = BTreeSet::new();
    expected_directories.insert("知识".to_string());
    expected_directories.insert(".noetome-index".to_string());
    for path in declared.keys() {
        let parts = path.split('/').collect::<Vec<_>>();
        for depth in 1..parts.len() {
            expected_directories.insert(parts[..depth].join("/"));
        }
    }
    for directory in &directories {
        if !expected_directories.contains(directory) {
            return Err(integrity(format!(
                "导出目录存在未声明子目录：{directory}。"
            )));
        }
    }
    for directory in &expected_directories {
        if !directories.contains(directory) {
            return Err(integrity(format!("导出目录缺少子目录：{directory}。")));
        }
    }
    validate_complete_manifest(output, run_id, manifest, phase != BundlePhase::PreManifest)?;
    validate_export_indexes(project, output, run_id, summary, &declared, unit_truth)?;
    verify_declared_files(output, &declared)?;
    validate_bundle_controls(output, run_id, phase)?;
    Ok(())
}

fn declared_files(manifest: &[Value]) -> Result<BTreeMap<String, (u64, String)>, ProjectError> {
    let mut declared = BTreeMap::new();
    for entry in manifest {
        if !entry.is_object() {
            return Err(integrity("导出清单条目不是对象。"));
        }
        let path = entry
            .get("path")
            .and_then(Value::as_str)
            .ok_or_else(|| integrity("导出清单条目缺少路径。"))?;
        validate_bundle_path(path)?;
        if matches!(
            path,
            INCOMPLETE_MARKER | COMPLETE_MANIFEST | PUBLISHING_MARKER
        ) {
            return Err(integrity(format!("导出清单不能声明控制文件：{path}。")));
        }
        let fingerprint = entry
            .get("fingerprint")
            .ok_or_else(|| integrity(format!("导出清单条目缺少指纹：{path}。")))?;
        let (bytes, sha256) = manifest_fingerprint(fingerprint, path)?;
        if declared.insert(path.to_string(), (bytes, sha256)).is_some() {
            return Err(integrity(format!("导出清单重复声明文件：{path}。")));
        }
    }
    Ok(declared)
}

fn verify_declared_files(
    output: &Path,
    declared: &BTreeMap<String, (u64, String)>,
) -> Result<(), ProjectError> {
    for (path, (bytes, expected)) in declared {
        let absolute = output.join(path);
        let metadata = fs::symlink_metadata(&absolute)
            .map_err(|e| integrity(format!("导出清单声明的文件缺失或不可读：{path}（{e}）。")))?;
        if project::is_link(&metadata) || !metadata.is_file() {
            return Err(integrity(format!("导出文件不是普通文件：{path}。")));
        }
        let actual = fingerprint(&absolute)
            .map_err(|e| integrity(format!("导出文件读回校验失败：{path}（{e}）。")))?;
        if actual.get("bytes").and_then(Value::as_u64) != Some(*bytes)
            || actual.get("sha256").and_then(Value::as_str) != Some(expected.as_str())
        {
            return Err(integrity(format!("导出文件指纹与清单不一致：{path}。")));
        }
    }
    Ok(())
}

fn validate_bundle_controls(
    output: &Path,
    run_id: &str,
    phase: BundlePhase,
) -> Result<(), ProjectError> {
    let incomplete = output.join(INCOMPLETE_MARKER);
    let complete = output.join(COMPLETE_MANIFEST);
    let publishing = output.join(PUBLISHING_MARKER);
    let incomplete_exists = path_exists(&incomplete)?;
    let complete_exists = path_exists(&complete)?;
    let publishing_exists = path_exists(&publishing)?;
    for (path, exists) in [
        (incomplete.as_path(), incomplete_exists),
        (complete.as_path(), complete_exists),
        (publishing.as_path(), publishing_exists),
    ] {
        if !exists {
            continue;
        }
        let metadata = fs::symlink_metadata(path).map_err(|e| ProjectError::io(path, e))?;
        if project::is_link(&metadata) || !metadata.is_file() {
            return Err(integrity(format!(
                "导出控制文件不是普通文件：{}。",
                path.display()
            )));
        }
    }
    if publishing_exists {
        return Err(integrity("导出目录残留发布中控制文件。"));
    }
    if incomplete_exists {
        validate_incomplete_marker(&incomplete, run_id)?;
    }
    match phase {
        BundlePhase::PreManifest => {
            if !incomplete_exists {
                return Err(integrity("未完成导出缺少 incomplete 标记。"));
            }
            if complete_exists {
                return Err(integrity("导出清单已存在，不能按未完成导出校验。"));
            }
        }
        BundlePhase::Published => {
            if !complete_exists {
                return Err(integrity("导出清单缺失。"));
            }
            if !incomplete_exists {
                return Err(integrity("发布中的导出缺少未完成标记。"));
            }
        }
        BundlePhase::Final => {
            if !complete_exists {
                return Err(integrity("导出清单缺失。"));
            }
            if incomplete_exists {
                return Err(integrity("导出清单存在时不得保留未完成标记。"));
            }
        }
    }
    Ok(())
}

fn summary_source_map(
    summary: &RunSummary,
) -> Result<BTreeMap<String, &model::SourceScope>, ProjectError> {
    let mut sources = BTreeMap::new();
    for source in &summary.sources {
        if sources.insert(source.source_id.clone(), source).is_some() {
            return Err(integrity(format!(
                "运行摘要包含重复来源：{}。",
                source.source_id
            )));
        }
    }
    Ok(sources)
}

fn precise_request(summary: &RunSummary) -> bool {
    matches!(
        summary.request_strategy_version,
        model::PRECISE_REQUEST_STRATEGY
            | model::ANCHOR_REQUEST_STRATEGY
            | model::COMPACT_REQUEST_STRATEGY
            | model::SENTENCE_REQUEST_STRATEGY
            | model::INDEXED_REQUEST_STRATEGY
    )
}

fn canonical_uuid(value: &str) -> bool {
    uuid::Uuid::parse_str(value).is_ok_and(|parsed| parsed.to_string() == value)
}

fn valid_marker_atom_id(value: &str) -> bool {
    !value.is_empty()
        && !value
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>'))
}

fn rejected_issues(issues: &[Value]) -> Result<BTreeMap<&str, &Value>, ProjectError> {
    let mut rejected = BTreeMap::new();
    for issue in issues {
        if issue["code"] == model::PARTIAL_REJECTION {
            continue;
        }
        let Some(scope) = issue["scope"].as_str() else {
            continue;
        };
        if !scope.starts_with("unit:") && !scope.starts_with("request:") {
            continue;
        }
        let Some(request) = issue["detail"]["request_id"]
            .as_str()
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        if rejected.insert(request, issue).is_some() {
            return Err(integrity("多个失败事项引用同一请求。"));
        }
    }
    Ok(rejected)
}

fn validate_dispositions(
    run_id: &str,
    decisions: &[Value],
    units: &[Value],
    atoms: &[Value],
    evidence: &BTreeMap<&str, &Value>,
    issues: &[Value],
) -> Result<(), ProjectError> {
    let units: BTreeMap<_, _> = units
        .iter()
        .map(|unit| (unit["unit_id"].as_str(), unit))
        .collect();
    let mut atoms: BTreeMap<_, _> = atoms
        .iter()
        .enumerate()
        .map(|(position, atom)| (atom["atom_id"].as_str(), (position, atom)))
        .collect();
    let mut failures = rejected_issues(issues)?;
    let mut partial = BTreeMap::new();
    for rows in decisions.chunk_by(|left, right| left["request_id"] == right["request_id"]) {
        let first = &rows[0];
        let request = field_nonempty_str(first, "request_id")?;
        let unit_id = field_nonempty_str(first, "unit_id")?;
        let unit = units
            .get(&Some(unit_id))
            .ok_or_else(|| integrity("候选处置引用的单元不存在。"))?;
        let failure = if rows.iter().all(|row| row["disposition"] == "rejected") {
            let code = failures
                .remove(request)
                .and_then(|issue| model::rejected_issue_code(issue, request, unit_id))
                .filter(|code| rows.iter().any(|row| row["rejection"]["code"] == *code))
                .ok_or_else(|| integrity("全部拒绝的处置与本次请求的失败记录不一致。"))?;
            Some(code)
        } else {
            None
        };
        let mut accepted = 0;
        let mut previous_atom = None;
        let mut rejected = Vec::new();
        for (index, row) in rows.iter().enumerate() {
            if !canonical_uuid(request)
                || !model::disposition_evidence_matches(row, failure)
                || row["run_id"] != run_id
                || row["original_count"] != rows.len()
                || row["original_ordinal"] != index + 1
                || [
                    "unit_id",
                    "source_id",
                    "source_sha256",
                    "page_number",
                    "page_sha256",
                ]
                .iter()
                .any(|key| row[*key] != unit[*key])
                || ["request_sha256", "response_sha256"].iter().any(|key| {
                    row[*key] != first[*key] || !row[*key].as_str().is_some_and(is_sha256)
                })
            {
                return Err(integrity("候选处置的请求、来源、原始序号或分母不一致。"));
            }
            match row["disposition"].as_str() {
                Some("accepted") if row["local_id"] == format!("compact-atom-{}", accepted + 1) => {
                    let (position, atom) = atoms
                        .remove(&Some(field_nonempty_str(row, "atom_id")?))
                        .ok_or_else(|| integrity("接受处置未唯一绑定导出原子。"))?;
                    if unit["status"] != "confirmed"
                        || previous_atom.is_some_and(|previous| previous >= position)
                        || field_array(atom, "evidence_links")?.iter().any(|link| {
                            link["evidence_id"]
                                .as_str()
                                .and_then(|id| evidence.get(id))
                                .is_none_or(|saved| {
                                    saved["request_id"] != request
                                        || saved["unit_id"] != row["unit_id"]
                                })
                        })
                    {
                        return Err(integrity("接受处置与原子顺序、请求或单元不一致。"));
                    }
                    previous_atom = Some(position);
                    accepted += 1;
                }
                Some("rejected") if row["atom_id"].is_null() && row["local_id"].is_null() => {
                    rejected.push(field_u32(row, "original_ordinal")?);
                }
                _ => return Err(integrity("候选接受映射或拒绝原因无效。")),
            }
        }
        if accepted > 0
            && accepted < rows.len()
            && partial.insert(request, (first, rejected)).is_some()
        {
            return Err(integrity("部分拒绝重复引用同一请求。"));
        }
    }
    for issue in issues.iter().filter(|issue| is_partial_rejection(issue)) {
        let request = field_nonempty_str(&issue["detail"], "request_id")?;
        let (first, rejected) = partial
            .remove(request)
            .ok_or_else(|| integrity("部分拒绝缺少唯一请求。"))?;
        if !model::partial_rejection_matches(issue, first, &rejected) {
            return Err(integrity("部分拒绝的来源页或拒绝序号与处置不一致。"));
        }
    }
    if !partial.is_empty() {
        return Err(integrity("部分拒绝的候选与待核对事项不一致。"));
    }
    Ok(())
}

fn validate_export_indexes(
    project: Option<&Path>,
    output: &Path,
    run_id: &str,
    summary: &RunSummary,
    declared: &BTreeMap<String, (u64, String)>,
    unit_truth: Option<&UnitTruth>,
) -> Result<(), ProjectError> {
    let precise = precise_request(summary);
    let mut truth = project.map(PageTruthCache::new);
    let mut page_order = Vec::<(String, u32)>::new();
    let index = output.join(".noetome-index");
    let notes = index_rows(&index.join("notes.ndjson"))?;
    let note_blocks = index_rows(&index.join("note-blocks.ndjson"))?;
    let concepts = index_rows(&index.join("concepts.ndjson"))?;
    let atoms = index_rows(&index.join("atoms.ndjson"))?;
    let evidence = index_rows(&index.join("evidence.ndjson"))?;
    let issues = index_rows(&index.join("issues.ndjson"))?;
    let units = index_rows(&index.join("units.ndjson"))?;
    let pages = index_rows(&index.join("pages.ndjson"))?;
    if notes.len() as u64 != summary.concepts
        || concepts.len() as u64 != summary.concepts
        || atoms.len() as u64 != summary.atoms
        || evidence.len() as u64 != summary.evidence
        || units.len() as u64 != summary.units_total
        || pages.len() as u64 != summary.physical_pages
    {
        return Err(integrity("导出索引行数与运行摘要不一致。"));
    }
    let sources = summary_source_map(summary)?;
    let physical_pages = sources.values().try_fold(0u64, |total, source| {
        total
            .checked_add(u64::from(source.physical_pages))
            .ok_or_else(|| integrity("来源物理页计数溢出。"))
    })?;
    if physical_pages != summary.physical_pages {
        return Err(integrity("运行摘要的物理页总数与来源范围不一致。"));
    }
    let mut concept_ids = BTreeSet::new();
    for row in &concepts {
        let id = field_nonempty_str(row, "concept_id")?;
        if !canonical_uuid(id) {
            return Err(integrity(format!("概念身份不是规范UUID：{id}。")));
        }
        if !concept_ids.insert(id.to_string()) {
            return Err(integrity(format!("概念索引重复：{id}。")));
        }
    }
    let body = read_text_bounded(&output.join("学习笔记.md"), MAX_NOTE_BYTES, "学习笔记")?;
    let layout = (precise && body.starts_with(reading_layout::PREFIX))
        .then(|| ReadingLayout::new(&concepts, &atoms, &summary.sources))
        .transpose()?;
    let mut note_paths = BTreeMap::new();
    let mut declared_blocks = BTreeMap::new();
    let mut note_ids = BTreeSet::new();
    for row in &notes {
        let id = field_nonempty_str(row, "note_id")?;
        if !note_ids.insert(id.to_string()) {
            return Err(integrity(format!("笔记索引重复：{id}。")));
        }
        let path = field_nonempty_str(row, "path")?;
        let expected = match &layout {
            Some(projection) => projection.path(id)?.to_owned(),
            None => format!("知识/{id}.md"),
        };
        if path != expected {
            return Err(integrity(format!("笔记路径不符合约定：{id}。")));
        }
        if !declared.contains_key(path) {
            return Err(integrity(format!("笔记文件未在清单声明：{path}。")));
        }
        declared_blocks.insert(id.to_string(), field_u64(row, "blocks")?);
        note_paths.insert(id.to_string(), path.to_string());
    }
    if note_ids != concept_ids {
        return Err(integrity("笔记与概念集合不一致。"));
    }
    let mut atom_revisions = BTreeMap::new();
    let mut atom_concepts = BTreeMap::new();
    let mut atom_links = BTreeMap::<String, Vec<Value>>::new();
    for row in &atoms {
        let id = field_nonempty_str(row, "atom_id")?;
        if !valid_marker_atom_id(id) {
            return Err(integrity(format!("原子身份不能写入笔记块标记：{id}。")));
        }
        let revision = field_u64(row, "revision")?;
        let concepts = field_array(row, "concept_ids")?;
        if concepts.is_empty() {
            return Err(integrity(format!("原子没有概念关联：{id}。")));
        }
        let mut associated = BTreeSet::new();
        for concept in concepts {
            let concept = concept
                .as_str()
                .ok_or_else(|| integrity(format!("原子概念关联不是字符串：{id}。")))?;
            if !concept_ids.contains(concept) {
                return Err(integrity(format!("原子引用未知概念：{concept}。")));
            }
            if !associated.insert(concept.to_string()) && precise {
                return Err(integrity(format!("原子概念关联重复：{id}。")));
            }
        }
        let links = field_array(row, "evidence_links")?;
        let mut seen_links = BTreeSet::new();
        for link in links {
            if !link.is_object() {
                return Err(integrity(format!("原子证据链接不是对象：{id}。")));
            }
            let relation = link
                .get("relation")
                .and_then(Value::as_str)
                .filter(|relation| matches!(*relation, "supports" | "qualifies" | "refutes"))
                .ok_or_else(|| integrity(format!("原子证据关系无效：{id}。")))?;
            let evidence_id = link
                .get("evidence_id")
                .and_then(Value::as_str)
                .filter(|evidence_id| !evidence_id.is_empty())
                .ok_or_else(|| integrity(format!("原子证据链接缺少身份：{id}。")))?;
            if !seen_links.insert((evidence_id.to_string(), relation.to_string())) {
                return Err(integrity(format!("原子证据链接重复：{id}。")));
            }
        }
        if atom_revisions.insert(id.to_string(), revision).is_some() {
            return Err(integrity(format!("原子索引重复：{id}。")));
        }
        atom_concepts.insert(id.to_string(), associated);
        atom_links.insert(id.to_string(), links.clone());
    }
    if unit_truth.is_some_and(|saved| saved.atom_concepts != atom_concepts) {
        return Err(integrity("原子概念关联与编译库不一致。"));
    }
    let mut evidence_by_id = BTreeMap::new();
    for row in &evidence {
        let id = field_nonempty_str(row, "evidence_id")?;
        if evidence_by_id.insert(id, row).is_some() {
            return Err(integrity(format!("证据索引重复：{id}。")));
        }
    }
    let mut issue_ids = BTreeSet::new();
    let mut partial_pages = BTreeMap::<(String, u32), Vec<Value>>::new();
    for row in &issues {
        let id = field_nonempty_str(row, "issue_id")?;
        if !issue_ids.insert(id.to_string()) {
            return Err(integrity(format!("待核对事项索引重复：{id}。")));
        }
        field_nonempty_str(row, "scope")?;
        field_nonempty_str(row, "code")?;
        if is_partial_rejection(row) {
            let detail = &row["detail"];
            let key = (
                field_nonempty_str(detail, "source_id")?.to_owned(),
                field_u32(detail, "page_number")?,
            );
            partial_pages.entry(key).or_default().push(row.clone());
        }
        row.get("detail")
            .filter(|detail| detail.is_object())
            .ok_or_else(|| integrity(format!("待核对事项缺少对象详情：{id}。")))?;
        if row.get("resolution").and_then(Value::as_str).is_none() {
            return Err(integrity(format!("待核对事项缺少处理状态：{id}。")));
        }
    }
    let mut page_rows = BTreeMap::<(String, u32), PageRow>::new();
    let mut compile_cuts = BTreeMap::<(String, u32), BTreeSet<u64>>::new();
    for row in &pages {
        let source_id = field_nonempty_str(row, "source_id")?;
        let source = sources
            .get(source_id)
            .ok_or_else(|| integrity(format!("页面索引引用未知来源：{source_id}。")))?;
        let source_sha = field_str(row, "source_sha256")?;
        if source_sha != source.source_sha256 || !is_sha256(source_sha) {
            return Err(integrity(format!("页面来源摘要不一致：{source_id}。")));
        }
        let page_number = field_u32(row, "page_number")?;
        if page_number == 0 || page_number > source.physical_pages {
            return Err(integrity(format!("页面页码超出物理范围：{source_id}。")));
        }
        let page_sha = match row.get("page_sha256") {
            Some(Value::Null) | None => None,
            Some(Value::String(sha)) if is_sha256(sha) => Some(sha.clone()),
            Some(_) => return Err(integrity(format!("页面摘要格式无效：{source_id}。"))),
        };
        let status = field_nonempty_str(row, "status")?.to_string();
        if !matches!(status.as_str(), "out_of_scope" | "unprepared")
            && !corpus::valid_page_status(&status)
        {
            return Err(integrity(format!("页面状态无效：{source_id}。")));
        }
        let in_scope = row
            .get("in_scope")
            .and_then(Value::as_bool)
            .ok_or_else(|| integrity(format!("页面缺少范围标记：{source_id}。")))?;
        let total = field_u64(row, "units_total")?;
        let confirmed = field_u64(row, "units_confirmed")?;
        let failed = field_u64(row, "units_failed")?;
        if confirmed.checked_add(failed).is_none_or(|n| n > total)
            || (status == "blank" && total != 0)
        {
            return Err(integrity(format!("页面单元计数矛盾：{source_id}。")));
        }
        let compile_issues = match row.get("compile_issues") {
            Some(Value::Array(issues)) => {
                if issues.iter().any(|issue| !issue.is_object()) {
                    return Err(integrity(format!("页面编译问题格式无效：{source_id}。")));
                }
                issues.clone()
            }
            Some(Value::Null) | None => Vec::new(),
            Some(_) => return Err(integrity(format!("页面编译问题格式无效：{source_id}。"))),
        };
        let source_issues = match row.get("source_issues") {
            Some(Value::Array(issues)) => {
                if issues.iter().any(|issue| !issue.is_object()) {
                    return Err(integrity(format!("页面来源问题格式无效：{source_id}。")));
                }
                issues.clone()
            }
            Some(Value::Null) | None => Vec::new(),
            Some(_) => return Err(integrity(format!("页面来源问题格式无效：{source_id}。"))),
        };
        for issue in &source_issues {
            validate_issue_reference(issue, &issue_ids)?;
        }
        for issue in &compile_issues {
            validate_compile_issue_reference(issue, source_id, page_number, page_sha.as_deref())?;
            if !compile_cuts
                .entry((source_id.to_string(), page_number))
                .or_default()
                .insert(issue["cut_byte"].as_u64().unwrap_or(0))
            {
                return Err(integrity(format!(
                    "页面编译问题切分位置重复：{source_id}。"
                )));
            }
        }
        if let Some(truth) = truth.as_mut() {
            if let Some(sha) = page_sha.as_deref() {
                let saved = truth.page(source_id, page_number, sha)?;
                if saved["status"] != status {
                    return Err(integrity("页面状态与固定原页不符。"));
                }
                let expected = saved["issues"]
                    .as_array()
                    .ok_or_else(|| integrity("保存页问题清单不可读。"))?;
                if &source_issues != expected {
                    return Err(integrity(format!(
                        "页面来源问题与保存页不一致：{source_id}。"
                    )));
                }
                if !compile_issues.is_empty() {
                    let text = saved["text"]
                        .as_str()
                        .ok_or_else(|| integrity("保存页正文不可读。"))?;
                    for issue in &compile_issues {
                        let cut = usize::try_from(issue["cut_byte"].as_u64().unwrap_or(0))
                            .map_err(|_| integrity("页面编译问题切分位置无效。"))?;
                        if cut >= text.len() || !text.is_char_boundary(cut) {
                            return Err(integrity(format!(
                                "页面编译问题切分位置不是正文内边界：{source_id}。"
                            )));
                        }
                    }
                }
            } else if !source_issues.is_empty() {
                return Err(integrity(format!("页面问题缺少固定页版本：{source_id}。")));
            }
        }
        match (in_scope, page_sha.is_some()) {
            (false, true) => return Err(integrity(format!("范围外页面含摘要：{source_id}。"))),
            (false, false) if status != "out_of_scope" => {
                return Err(integrity(format!("范围外页面状态无效：{source_id}。")));
            }
            (true, false) if status != "unprepared" => {
                return Err(integrity(format!("未准备页面状态无效：{source_id}。")));
            }
            (true, true) if matches!(status.as_str(), "out_of_scope" | "unprepared") => {
                return Err(integrity(format!("已准备页面状态无效：{source_id}。")));
            }
            _ => {}
        }
        let page_key = (source_id.to_string(), page_number);
        let mut partial_rejections = partial_pages.remove(&page_key).unwrap_or_default();
        partial_rejections
            .sort_by(|left, right| left["scope"].as_str().cmp(&right["scope"].as_str()));
        if !partial_rejections.is_empty() && (!in_scope || page_sha.is_none())
            || !partial_rejections_match(row, &partial_rejections)
        {
            return Err(integrity("页面部分拒绝与问题索引不一致。"));
        }
        if page_rows
            .insert(
                page_key.clone(),
                PageRow {
                    source_sha256: source_sha.to_string(),
                    page_sha256: page_sha,
                    in_scope,
                    status,
                    units_total: total,
                    units_confirmed: confirmed,
                    units_failed: failed,
                    compile_issues,
                    source_issues,
                    partial_rejections,
                },
            )
            .is_some()
        {
            return Err(integrity("页面索引重复。"));
        }
        page_order.push(page_key);
    }
    let selected_pages = page_rows.values().filter(|row| row.in_scope).count() as u64;
    let out_of_scope_pages = page_rows.len() as u64 - selected_pages;
    let prepared_pages = page_rows
        .values()
        .filter(|row| row.in_scope && row.page_sha256.is_some())
        .count() as u64;
    let failed_pages = page_rows
        .values()
        .filter(|row| row.in_scope && (row.status == "failed" || row.units_failed > 0))
        .count() as u64;
    let pending_ocr_pages = page_rows
        .values()
        .filter(|row| row.in_scope && row.status == "needs_ocr")
        .count() as u64;
    if !partial_pages.is_empty() {
        return Err(integrity("部分拒绝缺少对应物理页。"));
    }
    let unresolved_prepared_pages = page_rows
        .values()
        .filter(|row| page_needs_location(row))
        .count() as u64;
    if selected_pages != summary.selected_pages
        || out_of_scope_pages != summary.out_of_scope_pages
        || prepared_pages != summary.prepared_pages
        || prepared_pages > selected_pages
        || selected_pages - prepared_pages != summary.unprepared_pages
        || failed_pages != summary.failed_pages
        || pending_ocr_pages != summary.pending_ocr_pages
        || page_rows
            .values()
            .filter(|row| row.status == "blank")
            .count() as u64
            != summary.blank_pages
        || selected_pages - prepared_pages + unresolved_prepared_pages != summary.unresolved_pages
    {
        return Err(integrity("页面状态汇总与运行摘要不一致。"));
    }
    let mut summed_units = 0u64;
    let mut summed_confirmed = 0u64;
    let mut summed_failed = 0u64;
    for row in page_rows.values() {
        summed_units = summed_units
            .checked_add(row.units_total)
            .ok_or_else(|| integrity("页面单元计数溢出。"))?;
        summed_confirmed = summed_confirmed
            .checked_add(row.units_confirmed)
            .ok_or_else(|| integrity("页面确认计数溢出。"))?;
        summed_failed = summed_failed
            .checked_add(row.units_failed)
            .ok_or_else(|| integrity("页面失败计数溢出。"))?;
    }
    if summed_units != summary.units_total
        || summed_confirmed != summary.units_confirmed
        || summed_failed != summary.units_failed
    {
        return Err(integrity("页面汇总计数与运行摘要不一致。"));
    }
    let mut unit_ids = BTreeSet::new();
    let mut unit_rows = BTreeMap::<String, UnitRow>::new();
    let mut unit_counts = BTreeMap::<(String, u32), (u64, u64, u64)>::new();
    let mut unit_end_bytes = BTreeMap::<(String, u32), BTreeSet<u64>>::new();
    for row in &units {
        let unit_id = field_nonempty_str(row, "unit_id")?;
        if !unit_ids.insert(unit_id.to_string()) {
            return Err(integrity(format!("单元索引重复：{unit_id}。")));
        }
        let source_id = field_nonempty_str(row, "source_id")?;
        let source = sources
            .get(source_id)
            .ok_or_else(|| integrity(format!("单元引用未知来源：{source_id}。")))?;
        let page_number = field_u32(row, "page_number")?;
        if page_number == 0 || page_number > source.physical_pages {
            return Err(integrity(format!("单元页码超出物理范围：{unit_id}。")));
        }
        let key = (source_id.to_string(), page_number);
        let saved_page = page_rows
            .get(&key)
            .ok_or_else(|| integrity(format!("单元引用了不存在的页面：{unit_id}。")))?;
        let source_sha = field_str(row, "source_sha256")?;
        if source_sha != source.source_sha256 || !is_sha256(source_sha) {
            return Err(integrity(format!("单元来源摘要不一致：{unit_id}。")));
        }
        let page_sha = field_str(row, "page_sha256")?;
        if !is_sha256(page_sha) || saved_page.page_sha256.as_deref() != Some(page_sha) {
            return Err(integrity(format!(
                "单元页面摘要与页面索引不一致：{unit_id}。"
            )));
        }
        let start = field_u64(row, "start_byte")?;
        let end = field_u64(row, "end_byte")?;
        if end < start {
            return Err(integrity(format!("单元字节范围无效：{unit_id}。")));
        }
        let excerpt = field_str(row, "excerpt_sha256")?;
        if !is_sha256(excerpt) {
            return Err(integrity(format!("单元摘录摘要无效：{unit_id}。")));
        }
        if let Some(truth) = truth.as_mut() {
            let saved = truth.page(source_id, page_number, page_sha)?;
            let text = saved["text"]
                .as_str()
                .ok_or_else(|| integrity("保存页正文不可读。"))?;
            let slice = page_text_slice(text, start, end, "单元摘录")?;
            if sha256(slice.as_bytes()) != excerpt {
                return Err(integrity(format!(
                    "单元摘录摘要与保存页原文不一致：{unit_id}。"
                )));
            }
        }
        for code in field_array(row, "issue_codes")? {
            if !code.is_string() {
                return Err(integrity(format!("单元问题代码不是字符串：{unit_id}。")));
            }
        }
        let status = field_nonempty_str(row, "status")?;
        if let Some(truth) = unit_truth {
            let saved = truth
                .unit_by_id
                .get(unit_id)
                .ok_or_else(|| integrity(format!("单元身份不在编译库中：{unit_id}。")))?;
            for field in [
                "unit_id",
                "source_id",
                "source_sha256",
                "page_number",
                "page_sha256",
                "start_byte",
                "end_byte",
                "excerpt_sha256",
                "status",
                "issue_codes",
            ] {
                if row.get(field) != saved.get(field) {
                    return Err(integrity(format!(
                        "单元索引字段与编译库不一致：{unit_id}（{field}）。"
                    )));
                }
            }
        }
        unit_rows.insert(
            unit_id.to_string(),
            UnitRow {
                source_id: source_id.to_string(),
                source_sha256: source_sha.to_string(),
                page_number,
                page_sha256: page_sha.to_string(),
                start_byte: start,
                end_byte: end,
            },
        );
        unit_end_bytes.entry(key.clone()).or_default().insert(end);
        let counts = unit_counts.entry(key).or_insert((0, 0, 0));
        counts.0 = counts
            .0
            .checked_add(1)
            .ok_or_else(|| integrity("单元计数溢出。"))?;
        match status {
            "confirmed" => {
                counts.1 = counts
                    .1
                    .checked_add(1)
                    .ok_or_else(|| integrity("单元确认计数溢出。"))?;
            }
            "failed" => {
                counts.2 = counts
                    .2
                    .checked_add(1)
                    .ok_or_else(|| integrity("单元失败计数溢出。"))?;
            }
            "pending" => {}
            _ => return Err(integrity(format!("单元状态无效：{unit_id}。"))),
        }
    }
    if let Some(truth) = unit_truth {
        if truth.unit_by_id.len() != unit_rows.len()
            || truth
                .unit_by_id
                .keys()
                .any(|unit_id| !unit_rows.contains_key(unit_id))
        {
            return Err(integrity("单元索引集合与编译库不一致。"));
        }
    }
    for (key, cuts) in &compile_cuts {
        let ends = unit_end_bytes
            .get(key)
            .ok_or_else(|| integrity("页面编译问题没有对应的拆分单元。"))?;
        for cut in cuts {
            if !ends.contains(cut) {
                return Err(integrity("页面编译问题切分位置不在单元边界。"));
            }
        }
    }
    for (key, page) in &page_rows {
        let actual = unit_counts.get(key).copied().unwrap_or((0, 0, 0));
        if actual != (page.units_total, page.units_confirmed, page.units_failed) {
            return Err(integrity(format!(
                "页面单元计数与单元索引不一致：{} 第{}页。",
                key.0, key.1
            )));
        }
    }
    let mut summed_unit_actual = 0u64;
    let mut summed_confirmed_actual = 0u64;
    let mut summed_failed_actual = 0u64;
    for (total, confirmed, failed) in unit_counts.values() {
        summed_unit_actual = summed_unit_actual
            .checked_add(*total)
            .ok_or_else(|| integrity("单元实际计数溢出。"))?;
        summed_confirmed_actual = summed_confirmed_actual
            .checked_add(*confirmed)
            .ok_or_else(|| integrity("单元实际确认计数溢出。"))?;
        summed_failed_actual = summed_failed_actual
            .checked_add(*failed)
            .ok_or_else(|| integrity("单元实际失败计数溢出。"))?;
    }
    if summed_unit_actual != summary.units_total
        || summed_confirmed_actual != summary.units_confirmed
        || summed_failed_actual != summary.units_failed
    {
        return Err(integrity("单元实际计数与运行摘要不一致。"));
    }
    for (atom_id, links) in &atom_links {
        let mut supports = 0u64;
        for link in links {
            let evidence_id = link
                .get("evidence_id")
                .and_then(Value::as_str)
                .ok_or_else(|| integrity(format!("原子证据链接缺少身份：{atom_id}。")))?;
            if !evidence_by_id.contains_key(evidence_id) {
                return Err(integrity(format!(
                    "原子引用未知证据：{atom_id} 引用 {evidence_id}。"
                )));
            }
            if link.get("relation").and_then(Value::as_str) == Some("supports") {
                supports = supports
                    .checked_add(1)
                    .ok_or_else(|| integrity("原子支持证据计数溢出。"))?;
            }
        }
        if supports == 0 {
            return Err(integrity(format!("原子缺少支持证据：{atom_id}。")));
        }
    }
    for row in &evidence {
        let id = field_nonempty_str(row, "evidence_id")?;
        if field_u64(row, "schema_version")? != 1 {
            return Err(integrity(format!("证据模式版本无效：{id}。")));
        }
        let source_id = field_nonempty_str(row, "source_id")?;
        let source = sources
            .get(source_id)
            .ok_or_else(|| integrity(format!("证据引用未知来源：{id}。")))?;
        let source_sha = field_str(row, "source_sha256")?;
        if source_sha != source.source_sha256 || !is_sha256(source_sha) {
            return Err(integrity(format!("证据来源摘要不一致：{id}。")));
        }
        let page_number = field_u32(row, "page_number")?;
        if page_number == 0 || page_number > source.physical_pages {
            return Err(integrity(format!("证据页码超出物理范围：{id}。")));
        }
        let page = page_rows
            .get(&(source_id.to_string(), page_number))
            .ok_or_else(|| integrity(format!("证据引用不存在的页面：{id}。")))?;
        let page_sha = field_str(row, "page_sha256")?;
        if !is_sha256(page_sha) || page.page_sha256.as_deref() != Some(page_sha) {
            return Err(integrity(format!("证据页面摘要与页面索引不一致：{id}。")));
        }
        let unit_id = field_nonempty_str(row, "unit_id")?;
        let unit = unit_rows
            .get(unit_id)
            .ok_or_else(|| integrity(format!("证据引用未知单元：{unit_id}。")))?;
        if unit.source_id != source_id
            || unit.source_sha256 != source_sha
            || unit.page_number != page_number
            || unit.page_sha256 != page_sha
        {
            return Err(integrity(format!("证据来源页与单元索引不一致：{id}。")));
        }
        let start = field_u64(row, "start_byte")?;
        let end = field_u64(row, "end_byte")?;
        if start >= end {
            return Err(integrity(format!("证据字节范围无效：{id}。")));
        }
        if start < unit.start_byte || end > unit.end_byte {
            return Err(integrity(format!("证据字节范围超出单元：{id}。")));
        }
        let quote = field_str(row, "quote")?;
        if quote.is_empty() {
            return Err(integrity(format!("证据引文为空：{id}。")));
        }
        let quote_bytes = quote.as_bytes();
        if quote_bytes.len() as u64 != end - start {
            return Err(integrity(format!(
                "证据引文字节长度与偏移不一致：{id}（策略版本 {}）。",
                summary.request_strategy_version
            )));
        }
        let excerpt = field_str(row, "excerpt_sha256")?;
        if !is_sha256(excerpt) || sha256(quote_bytes) != excerpt {
            return Err(integrity(format!("证据引文摘要不一致：{id}。")));
        }
        if let Some(truth) = truth.as_mut() {
            let saved = truth.page(source_id, page_number, page_sha)?;
            let text = saved["text"]
                .as_str()
                .ok_or_else(|| integrity("保存页正文不可读。"))?;
            let slice = page_text_slice(text, start, end, "证据引文")?;
            if slice.as_bytes() != quote_bytes {
                return Err(integrity(format!("证据引文与保存页原文不一致：{id}。")));
            }
        }
    }
    let mut blocks_by_note = BTreeMap::<String, Vec<(u64, String)>>::new();
    let mut atom_block_counts = BTreeMap::<String, u64>::new();
    for row in &note_blocks {
        let note_id = field_nonempty_str(row, "note_id")?;
        let note_path = note_paths
            .get(note_id)
            .ok_or_else(|| integrity(format!("笔记块引用未知笔记：{note_id}。")))?;
        if field_str(row, "path")? != note_path {
            return Err(integrity(format!("笔记块路径不一致：{note_id}。")));
        }
        let atom_id = field_nonempty_str(row, "atom_id")?;
        if !valid_marker_atom_id(atom_id) {
            return Err(integrity(format!("笔记块原子身份无效：{atom_id}。")));
        }
        let revision = atom_revisions
            .get(atom_id)
            .ok_or_else(|| integrity(format!("笔记块引用未知原子：{atom_id}。")))?;
        if field_u64(row, "atom_revision")? != *revision {
            return Err(integrity(format!("笔记块原子修订号不一致：{atom_id}。")));
        }
        if !atom_concepts
            .get(atom_id)
            .is_some_and(|concepts| concepts.contains(note_id))
        {
            return Err(integrity(format!(
                "笔记块所属笔记不在原子的概念关联中：{atom_id}。"
            )));
        }
        let links = field_array(row, "evidence_links")?;
        if !atom_links
            .get(atom_id)
            .is_some_and(|atom_links| atom_links == links)
        {
            return Err(integrity(format!(
                "笔记块证据链接与原子证据链接不一致：{atom_id}。"
            )));
        }
        let ordinal = field_u64(row, "block_ordinal")?;
        blocks_by_note
            .entry(note_id.to_string())
            .or_default()
            .push((ordinal, atom_id.to_string()));
        *atom_block_counts.entry(atom_id.to_string()).or_insert(0) += 1;
    }
    for (note_id, expected_blocks) in &declared_blocks {
        if blocks_by_note
            .get(note_id)
            .map_or(0, |blocks| blocks.len() as u64)
            != *expected_blocks
        {
            return Err(integrity(format!("笔记块数与笔记索引不一致：{note_id}。")));
        }
        if blocks_by_note.get(note_id).is_some_and(|blocks| {
            blocks
                .iter()
                .enumerate()
                .any(|(index, (ordinal, _))| *ordinal != index as u64)
        }) {
            return Err(integrity(format!("笔记块序号不连续：{note_id}。")));
        }
    }
    // Reconstruct from the checked indexes rather than trusting the manifest's
    // style flag. A re-sealed, edited reading copy cannot pass as an old index.
    let mut overview_style = LEGACY_STYLE;
    if precise {
        // A bundle without a project can still be checked for internal
        // consistency. Publication always binds the indexes to the snapshot.
        let standalone;
        let evidence = if let Some(saved) = unit_truth {
            if saved.concepts != concepts
                || saved.atoms != atoms
                || saved.evidence_by_id.len() != evidence_by_id.len()
                || evidence_by_id
                    .iter()
                    .any(|(id, row)| saved.evidence_by_id.get(*id) != Some(*row))
            {
                return Err(integrity("概念、原子或证据索引与编译快照不一致。"));
            }
            &saved.evidence_by_id
        } else {
            standalone = evidence_by_id
                .iter()
                .map(|(key, row)| (key.to_string(), (*row).clone()))
                .collect();
            &standalone
        };
        validate_precise_notes(
            output,
            &concepts,
            &atoms,
            evidence,
            &notes,
            &note_blocks,
            layout.as_ref(),
        )?;
        if body.starts_with(LEGACY_OVERVIEW) {
            let mut legacy = LEGACY_OVERVIEW.to_owned();
            for concept in &concepts {
                let id = field_nonempty_str(concept, "concept_id")?;
                let title = precise_literal(field_nonempty_str(concept, "canonical_name")?);
                let _ = writeln!(legacy, "- [{title}](知识/{id}.md)");
                check_note_size(&legacy)?;
            }
            if legacy != body {
                return Err(integrity("学习笔记目录与概念索引不一致。"));
            }
        } else {
            let original = declared.get(BOOK_PDF);
            if let Some((len, digest)) = original {
                let src = full_original(summary)?;
                if layout.is_none() || src.byte_length != *len || src.source_sha256 != *digest {
                    return Err(integrity("原课件清单与整份资料的指纹不符。"));
                }
            }
            if overview::render(
                summary,
                &concepts,
                &atoms,
                evidence,
                layout.as_ref(),
                original.is_some(),
            )? != body
            {
                return Err(integrity("学习草稿与已保存的主张、条件或来源不一致。"));
            }
            overview_style = if original.is_some() {
                BOOK_STYLE
            } else if layout.is_some() {
                READING_STYLE
            } else {
                READING_STYLE_V1
            };
        }
    } else {
        if atom_block_counts.len() != atom_revisions.len()
            || atom_block_counts.values().any(|count| *count != 1)
        {
            return Err(integrity("原子与笔记块不是一一对应。"));
        }
        validate_note_body_markers(output, &note_paths, &blocks_by_note)?;
    }
    validate_source_index(output, run_id, summary, overview_style == BOOK_STYLE)?;
    validate_overview_links(
        &body,
        declared,
        &note_paths,
        layout.as_ref().map(|_| &blocks_by_note),
    )?;
    let mut expected_paths = canonical_expected_paths(&note_paths, precise_request(summary));
    if overview_style == BOOK_STYLE {
        expected_paths.insert(BOOK_PDF.to_owned());
    }
    if summary.dispositions > 0
        || page_rows
            .values()
            .any(|page| !page.partial_rejections.is_empty())
        || unit_truth.is_some_and(|saved| !saved.dispositions.is_empty())
    {
        expected_paths.insert(".noetome-index/dispositions.ndjson".into());
        let decisions = index_rows(&index.join("dispositions.ndjson"))?;
        if decisions.len() as u64 != summary.dispositions
            || decisions
                .iter()
                .filter(|item| item["disposition"] == "rejected")
                .count() as u64
                != summary.rejected_candidates
            || unit_truth
                .is_some_and(|saved| saved.dispositions != decisions || saved.atoms != atoms)
        {
            return Err(integrity("候选处置清单或原子与运行快照不一致。"));
        }
        validate_dispositions(run_id, &decisions, &units, &atoms, &evidence_by_id, &issues)?;
    }
    let actual_paths = declared.keys().cloned().collect::<BTreeSet<_>>();
    if actual_paths != expected_paths {
        let missing = expected_paths
            .difference(&actual_paths)
            .cloned()
            .collect::<Vec<_>>();
        let extra = actual_paths
            .difference(&expected_paths)
            .cloned()
            .collect::<Vec<_>>();
        return Err(integrity(format!(
            "导出清单文件集合不是完整束：缺少 [{}]；多出 [{}]。",
            missing.join("、"),
            extra.join("、")
        )));
    }
    let locations = validate_source_locations(
        truth.as_mut(),
        output,
        &index,
        declared,
        &page_rows,
        summary,
        precise,
        &issue_ids,
    )?;
    validate_scope_note(
        output,
        summary,
        declared,
        &page_order,
        &page_rows,
        &issues,
        &locations,
        precise,
    )?;
    validate_scope_report(
        output,
        run_id,
        summary,
        declared,
        &expected_paths,
        overview_style,
    )?;
    Ok(())
}

/// Reproduce one note at a time. Neither a marker nor a matching file
/// fingerprint is sufficient to establish the content of a claim.
fn validate_precise_notes(
    output: &Path,
    concepts: &[Value],
    atoms: &[Value],
    evidence: &BTreeMap<String, Value>,
    notes: &[Value],
    blocks: &[Value],
    layout: Option<&ReadingLayout>,
) -> Result<(), ProjectError> {
    let mut rows = notes.iter();
    let mut block_rows = blocks.iter();
    render_notes(concepts, atoms, evidence, true, layout, |note| {
        if rows.next() != Some(&note.index_entry())
            || note
                .blocks
                .iter()
                .any(|block| block_rows.next() != Some(block))
        {
            return Err(integrity(format!(
                "笔记或块与原子关联、顺序或内容不一致：{}。",
                note.path
            )));
        }
        let actual = read_bounded(&output.join(&note.path), MAX_NOTE_BYTES, "笔记正文")?;
        if actual != note.body.as_bytes() {
            return Err(integrity(format!(
                "笔记正文与精确主张不一致：{}。",
                note.path
            )));
        }
        Ok(())
    })?;
    if rows.next().is_some() || block_rows.next().is_some() {
        return Err(integrity("索引包含额外的笔记或块。"));
    }
    Ok(())
}

fn validate_note_body_markers(
    output: &Path,
    note_paths: &BTreeMap<String, String>,
    blocks_by_note: &BTreeMap<String, Vec<(u64, String)>>,
) -> Result<(), ProjectError> {
    for (note_id, path) in note_paths {
        let absolute = output.join(path);
        let text = read_text_bounded(&absolute, MAX_NOTE_BYTES, "笔记正文")?;
        let mut markers = Vec::new();
        for raw in text.lines() {
            let line = raw.strip_suffix('\r').unwrap_or(raw);
            if !line.starts_with("<!-- noetome-block") {
                continue;
            }
            let rest = line
                .strip_prefix("<!-- noetome-block ")
                .and_then(|rest| rest.strip_suffix(" -->"))
                .ok_or_else(|| integrity(format!("笔记块标记格式无效：{note_id}。")))?;
            let mut parts = rest.split(' ');
            let ordinal = parts
                .next()
                .and_then(|part| part.strip_prefix("ordinal="))
                .and_then(|value| value.parse::<u64>().ok())
                .ok_or_else(|| integrity(format!("笔记块标记缺少序号：{note_id}。")))?;
            let atom_id = parts
                .next()
                .and_then(|part| part.strip_prefix("atom_id="))
                .filter(|value| valid_marker_atom_id(value))
                .ok_or_else(|| integrity(format!("笔记块标记缺少原子身份：{note_id}。")))?;
            if parts.next().is_some() {
                return Err(integrity(format!("笔记块标记包含多余字段：{note_id}。")));
            }
            markers.push((ordinal, atom_id.to_string()));
        }
        if markers != blocks_by_note.get(note_id).cloned().unwrap_or_default() {
            return Err(integrity(format!(
                "笔记正文块标记与索引不一致：{note_id}。"
            )));
        }
    }
    Ok(())
}

fn integrity(message: impl Into<String>) -> ProjectError {
    error("COMPILE_EXPORT_INTEGRITY", message)
}

fn validate_bundle_path(path: &str) -> Result<(), ProjectError> {
    if path.is_empty()
        || path.contains('\\')
        || path.contains('\0')
        || Path::new(path).is_absolute()
        || path.split('/').any(str::is_empty)
    {
        return Err(integrity(format!("导出清单路径无效：{path}。")));
    }
    let mut components = 0usize;
    for component in Path::new(path).components() {
        match component {
            Component::Normal(name) if !name.is_empty() => components += 1,
            _ => return Err(integrity(format!("导出清单路径无效：{path}。"))),
        }
    }
    if components == 0 || path.split('/').count() != components {
        return Err(integrity(format!("导出清单路径无效：{path}。")));
    }
    Ok(())
}

fn manifest_fingerprint(value: &Value, path: &str) -> Result<(u64, String), ProjectError> {
    let bytes = value
        .get("bytes")
        .and_then(Value::as_u64)
        .ok_or_else(|| integrity(format!("导出指纹缺少字节数：{path}。")))?;
    let sha256 = value
        .get("sha256")
        .and_then(Value::as_str)
        .ok_or_else(|| integrity(format!("导出指纹缺少SHA-256：{path}。")))?;
    if sha256.len() != 64 || !sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(integrity(format!("导出指纹格式无效：{path}。")));
    }
    Ok((bytes, sha256.to_ascii_lowercase()))
}

fn scan_export_tree(root: &Path) -> Result<(BTreeSet<String>, BTreeSet<String>), ProjectError> {
    let root_meta = fs::symlink_metadata(root).map_err(|e| ProjectError::io(root, e))?;
    if project::is_link(&root_meta) || !root_meta.is_dir() {
        return Err(integrity("导出根不是普通目录。"));
    }
    let mut files = BTreeSet::new();
    let mut directories = BTreeSet::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let entries = fs::read_dir(&directory).map_err(|e| ProjectError::io(&directory, e))?;
        for entry in entries {
            let entry = entry.map_err(|e| ProjectError::io(&directory, e))?;
            let path = entry.path();
            let metadata = fs::symlink_metadata(&path).map_err(|e| ProjectError::io(&path, e))?;
            let relative = relative_path(&path, root)?;
            if project::is_link(&metadata) {
                return Err(integrity(format!("导出目录含符号链接：{relative}。")));
            }
            if metadata.is_dir() {
                directories.insert(relative);
                pending.push(path);
            } else if metadata.is_file() {
                files.insert(relative);
            } else {
                return Err(integrity(format!("导出目录含非普通文件：{relative}。")));
            }
        }
    }
    Ok((files, directories))
}

const MAX_INDEX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_INDEX_LINE_BYTES: usize = 8 * 1024 * 1024;
const MAX_INDEX_ROWS: usize = 1_000_000;

fn index_rows(path: &Path) -> Result<Vec<Value>, ProjectError> {
    let metadata = fs::symlink_metadata(path).map_err(|e| ProjectError::io(path, e))?;
    if project::is_link(&metadata) || !metadata.is_file() || metadata.len() > MAX_INDEX_BYTES {
        return Err(integrity(format!(
            "导出索引缺失或超过大小上限：{}。",
            path.display()
        )));
    }
    let bytes = fs::read(path).map_err(|e| ProjectError::io(path, e))?;
    if bytes.len() as u64 > MAX_INDEX_BYTES {
        return Err(integrity(format!(
            "导出索引在读取时超过大小上限：{}。",
            path.display()
        )));
    }
    let text = String::from_utf8(bytes)
        .map_err(|_| integrity(format!("导出索引不是UTF-8：{}。", path.display())))?;
    let mut rows = Vec::new();
    for (number, raw) in text.lines().enumerate() {
        if raw.is_empty() {
            return Err(integrity(format!(
                "导出索引存在空行：{} 第{}行。",
                path.display(),
                number + 1
            )));
        }
        if raw.len() > MAX_INDEX_LINE_BYTES {
            return Err(integrity(format!(
                "导出索引行超过大小上限：{} 第{}行。",
                path.display(),
                number + 1
            )));
        }
        if rows.len() >= MAX_INDEX_ROWS {
            return Err(integrity(format!(
                "导出索引行数超过上限：{}。",
                path.display()
            )));
        }
        let label = format!("导出索引 {} 第{}行", path.display(), number + 1);
        let value = strict_json(raw.as_bytes(), &label)?;
        if !value.is_object() {
            return Err(integrity(format!(
                "导出索引行不是对象：{} 第{}行。",
                path.display(),
                number + 1
            )));
        }
        rows.push(value);
    }
    Ok(rows)
}

fn field_str<'a>(row: &'a Value, key: &str) -> Result<&'a str, ProjectError> {
    row.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| integrity(format!("导出索引缺少字段：{key}。")))
}

fn field_nonempty_str<'a>(row: &'a Value, key: &str) -> Result<&'a str, ProjectError> {
    let value = field_str(row, key)?;
    if value.is_empty() {
        return Err(integrity(format!("导出索引字段为空：{key}。")));
    }
    Ok(value)
}

fn field_array<'a>(row: &'a Value, key: &str) -> Result<&'a Vec<Value>, ProjectError> {
    row.get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| integrity(format!("导出索引字段不是数组：{key}。")))
}

fn field_u32(row: &Value, key: &str) -> Result<u32, ProjectError> {
    u32::try_from(field_u64(row, key)?)
        .map_err(|_| integrity(format!("导出索引字段超出32位范围：{key}。")))
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn field_u64(row: &Value, key: &str) -> Result<u64, ProjectError> {
    row.get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| integrity(format!("导出索引字段不是非负整数：{key}。")))
}

fn validate_complete_manifest(
    output: &Path,
    run_id: &str,
    manifest: &[Value],
    required: bool,
) -> Result<(), ProjectError> {
    let path = output.join("export-manifest.json");
    if !path_exists(&path)? {
        if required {
            return Err(integrity("导出清单缺失。"));
        }
        return Ok(());
    }
    let raw = read_bounded(&path, MAX_CONTROL_BYTES, "导出清单")?;
    let value = strict_json(&raw, "导出清单")?;
    if !value.is_object()
        || value.get("schema_version").and_then(Value::as_u64) != Some(1)
        || value.get("run_id").and_then(Value::as_str) != Some(run_id)
        || value.get("status").and_then(Value::as_str) != Some("complete")
        || value.get("self_included").and_then(Value::as_bool) != Some(false)
    {
        return Err(integrity("导出清单控制字段无效。"));
    }
    let files = value
        .get("files")
        .and_then(Value::as_array)
        .ok_or_else(|| integrity("导出清单缺少文件列表。"))?;
    if files.as_slice() != manifest {
        return Err(integrity("导出清单文件列表与传递的声明不一致。"));
    }
    Ok(())
}

fn validate_source_index(
    output: &Path,
    run_id: &str,
    summary: &RunSummary,
    include_original: bool,
) -> Result<(), ProjectError> {
    let path = output.join("source-index.json");
    let raw = read_bounded(&path, MAX_CONTROL_BYTES, "来源索引")?;
    let value = strict_json(&raw, "来源索引")?;
    if value.get("schema_version").and_then(Value::as_u64) != Some(1)
        || value.get("run_id").and_then(Value::as_str) != Some(run_id)
        || value.get("mapping_directory").and_then(Value::as_str) != Some(".noetome-index")
        || value.get("originals_included").and_then(Value::as_bool) != Some(include_original)
        || value.get("original_path") != include_original.then(|| json!(BOOK_PDF)).as_ref()
    {
        return Err(integrity("来源索引控制字段无效。"));
    }
    let sources = serde_json::to_value(&summary.sources)
        .map_err(|_| error("COMPILE_ENCODING", "来源范围编码失败。"))?;
    if value.get("sources") != Some(&sources) {
        return Err(integrity("来源索引与运行摘要不一致。"));
    }
    Ok(())
}

fn validate_overview_links(
    overview: &str,
    declared: &BTreeMap<String, (u64, String)>,
    note_paths: &BTreeMap<String, String>,
    anchored_blocks: Option<&BTreeMap<String, Vec<(u64, String)>>>,
) -> Result<(), ProjectError> {
    let mut links = BTreeSet::new();
    let mut rest = overview;
    while let Some(start) = rest.find("](知识/") {
        let after = &rest[start + 2..];
        let end = after
            .find(')')
            .ok_or_else(|| integrity("学习笔记链接缺少右括号。"))?;
        let target = &after[..end];
        let path = target.split_once("#^").map_or(target, |(p, _)| p);
        if !declared.contains_key(path) {
            return Err(integrity(format!("学习笔记链接指向未声明文件：{target}。")));
        }
        if !links.insert(target) {
            return Err(integrity(format!("学习笔记链接缺失或重复：{target}。")));
        }
        rest = &after[end + 1..];
    }
    // Older layouts require one link per file. The reading layout requires
    // one per (concept, claim), with a bare file link only for an empty note.
    for (id, path) in note_paths {
        if let Some(blocks) = anchored_blocks
            .and_then(|map| map.get(id))
            .filter(|b| !b.is_empty())
        {
            for (_, atom) in blocks {
                let expected = format!("{path}#^{}", reading_layout::anchor(atom));
                if !links.remove(expected.as_str()) {
                    return Err(integrity(format!("学习笔记缺少原文定位：{expected}。")));
                }
            }
        } else if !links.remove(path.as_str()) {
            return Err(integrity(format!("学习笔记链接缺失或重复：{path}。")));
        }
    }
    if let Some(target) = links.first() {
        return Err(integrity(format!(
            "学习笔记链接没有对应的概念或原文定位：{target}。"
        )));
    }
    Ok(())
}

fn validate_scope_report(
    output: &Path,
    run_id: &str,
    summary: &RunSummary,
    declared: &BTreeMap<String, (u64, String)>,
    expected_paths: &BTreeSet<String>,
    overview_style: &str,
) -> Result<(), ProjectError> {
    let path = output.join("处理范围.json");
    let raw = read_bounded(&path, MAX_CONTROL_BYTES, "处理范围报告")?;
    let value = strict_json(&raw, "处理范围报告")?;
    let expected_scope = if summary.out_of_scope_pages == 0 {
        "all_physical_pages"
    } else {
        "selected_physical_page_ranges"
    };
    if !value.is_object()
        || value.get("schema_version").and_then(Value::as_u64) != Some(1)
        || value.get("run_id").and_then(Value::as_str) != Some(run_id)
        || value.get("scope").and_then(Value::as_str) != Some(expected_scope)
        || value.get("scope_schema_version").and_then(Value::as_u64) != Some(1)
        || value.get("raw_pdf_included").and_then(Value::as_bool)
            != Some(overview_style == BOOK_STYLE)
        || value.get("notes_style").and_then(Value::as_str) != Some(overview_style)
        || value.get("manifest").and_then(Value::as_str) != Some("export-manifest.json")
    {
        return Err(integrity("处理范围报告控制字段无效。"));
    }
    let expected_summary = serde_json::to_value(summary)
        .map_err(|_| error("COMPILE_ENCODING", "运行摘要编码失败。"))?;
    if value.get("summary") != Some(&expected_summary)
        || value.get("knowledge_status") != expected_summary.get("knowledge_status")
        || value.get("scientific_quality") != expected_summary.get("scientific_quality")
    {
        return Err(integrity("处理范围报告的摘要与当前运行不一致。"));
    }
    let files = value
        .get("files")
        .and_then(Value::as_array)
        .ok_or_else(|| integrity("处理范围报告缺少文件列表。"))?;
    let mut report_paths = BTreeSet::new();
    for entry in files {
        if !entry.is_object() {
            return Err(integrity("处理范围报告文件条目不是对象。"));
        }
        let file_path = field_nonempty_str(entry, "path")?;
        if file_path == "处理范围.json" || file_path == "export-manifest.json" {
            return Err(integrity("处理范围报告不能声明自身或导出清单。"));
        }
        validate_bundle_path(file_path)?;
        if !report_paths.insert(file_path.to_string()) {
            return Err(integrity(format!(
                "处理范围报告重复声明文件：{file_path}。"
            )));
        }
        let fingerprint = entry
            .get("fingerprint")
            .ok_or_else(|| integrity("处理范围报告条目缺少指纹。"))?;
        let (bytes, sha256) = manifest_fingerprint(fingerprint, file_path)?;
        match declared.get(file_path) {
            Some((declared_bytes, declared_sha256))
                if *declared_bytes == bytes && declared_sha256 == &sha256 => {}
            _ => {
                return Err(integrity(format!(
                    "处理范围报告引用了未声明或不一致的文件：{file_path}。"
                )));
            }
        }
    }
    let expected_report_paths = expected_paths
        .iter()
        .filter(|path| path.as_str() != "处理范围.json")
        .cloned()
        .collect::<BTreeSet<_>>();
    if report_paths != expected_report_paths {
        return Err(integrity("处理范围报告的文件集合与完整束不一致。"));
    }
    Ok(())
}

fn validate_source_locations(
    mut truth: Option<&mut PageTruthCache>,
    output: &Path,
    index: &Path,
    declared: &BTreeMap<String, (u64, String)>,
    pages: &BTreeMap<(String, u32), PageRow>,
    summary: &RunSummary,
    precise: bool,
    issue_ids: &BTreeSet<String>,
) -> Result<BTreeMap<(String, u32), Value>, ProjectError> {
    let path = index.join("source-locations.ndjson");
    let expected = pages
        .iter()
        .filter(|(_, page)| page_needs_location(page))
        .map(|(key, _)| key.clone())
        .collect::<BTreeSet<_>>();
    if !path_exists(&path)? {
        if precise {
            return Err(integrity("精确导出缺少来源定位索引。"));
        }
        return Ok(BTreeMap::new());
    }
    if !precise {
        return Err(integrity("非精确导出不应包含来源定位索引。"));
    }
    let relative = relative_path(&path, output)?;
    if !declared.contains_key(relative.as_str()) {
        return Err(integrity("来源定位索引未在清单声明。"));
    }
    let sources = summary_source_map(summary)?;
    let mut seen = BTreeSet::<(String, u32)>::new();
    let mut locations = BTreeMap::<(String, u32), Value>::new();
    let mut all_region_ids = BTreeSet::<String>::new();
    for row in index_rows(&path)? {
        if field_u64(&row, "schema_version")? != 1 {
            return Err(integrity("来源定位索引版本无效。"));
        }
        if field_str(&row, "run_id")? != summary.run_id {
            return Err(integrity("来源定位索引运行身份不一致。"));
        }
        let note_path = field_nonempty_str(&row, "note_path")?;
        if note_path != "处理范围.md" || !declared.contains_key(note_path) {
            return Err(integrity(format!(
                "来源定位索引引用未声明或错误的笔记：{note_path}。"
            )));
        }
        let source_id = field_nonempty_str(&row, "source_id")?;
        let source = sources
            .get(source_id)
            .ok_or_else(|| integrity(format!("来源定位索引引用未知来源：{source_id}。")))?;
        let page_number = u32::try_from(field_u64(&row, "page_number")?)
            .map_err(|_| integrity("来源定位页码超出范围。"))?;
        if page_number == 0 || page_number > source.physical_pages {
            return Err(integrity("来源定位页码超出物理范围。"));
        }
        let key = (source_id.to_string(), page_number);
        let page = pages
            .get(&key)
            .ok_or_else(|| integrity("来源定位索引引用不存在的页面。"))?;
        if !seen.insert(key.clone()) {
            return Err(integrity("来源定位索引页面重复。"));
        }
        if !page_needs_location(page) {
            return Err(integrity("来源定位索引包含无需定位的页面。"));
        }
        let source_sha = field_str(&row, "source_sha256")?;
        if source_sha != source.source_sha256
            || source_sha != page.source_sha256
            || !is_sha256(source_sha)
        {
            return Err(integrity("来源定位索引来源摘要不一致。"));
        }
        let page_sha = field_str(&row, "page_sha256")?;
        if !is_sha256(page_sha) || page.page_sha256.as_deref() != Some(page_sha) {
            return Err(integrity("来源定位索引页面摘要与页面索引不一致。"));
        }
        let status = field_nonempty_str(&row, "status")?;
        if status != page.status {
            return Err(integrity("来源定位索引页面状态与页面索引不一致。"));
        }
        let units_failed = field_u64(&row, "units_failed")?;
        let units_pending = field_u64(&row, "units_pending")?;
        if units_failed != page.units_failed || units_pending != page_pending_units(page) {
            return Err(integrity("来源定位索引页面计数与页面索引不一致。"));
        }
        let location_compile = match row.get("compile_issues") {
            Some(Value::Array(issues)) => issues.clone(),
            Some(Value::Null) | None => Vec::new(),
            Some(_) => return Err(integrity("来源定位索引编译问题不是数组。")),
        };
        if location_compile != page.compile_issues {
            return Err(integrity("来源定位索引编译问题与页面索引不一致。"));
        }
        if !partial_rejections_match(&row, &page.partial_rejections) {
            return Err(integrity("来源定位索引部分拒绝与页面索引不一致。"));
        }
        let location_source_issues = field_array(&row, "source_issues")?;
        if location_source_issues != &page.source_issues {
            return Err(integrity("来源定位索引来源问题与页面索引不一致。"));
        }
        for issue in location_source_issues {
            if !issue.is_object() {
                return Err(integrity("来源定位索引来源问题不是对象。"));
            }
            validate_issue_reference(issue, issue_ids)?;
        }
        for issue in &location_compile {
            issue
                .get("cut_byte")
                .ok_or_else(|| integrity("来源定位索引编译问题缺少切分位置。"))?;
            validate_issue_reference(issue, issue_ids)?;
        }
        let geometry = row
            .get("geometry")
            .and_then(Value::as_object)
            .ok_or_else(|| integrity("来源定位索引缺少几何信息。"))?;
        let page_width = geometry
            .get("width_pt")
            .and_then(Value::as_f64)
            .filter(|value| value.is_finite() && *value > 0.0)
            .ok_or_else(|| integrity("来源定位几何字段无效：width_pt。"))?;
        let page_height = geometry
            .get("height_pt")
            .and_then(Value::as_f64)
            .filter(|value| value.is_finite() && *value > 0.0)
            .ok_or_else(|| integrity("来源定位几何字段无效：height_pt。"))?;
        if let Some(rotation) = geometry.get("rotation") {
            if !rotation.is_null() && !rotation.as_f64().is_some_and(|value| value.is_finite()) {
                return Err(integrity("来源定位几何字段无效：rotation。"));
            }
        }
        let nested_geometry = geometry
            .get("geometry")
            .and_then(Value::as_object)
            .ok_or_else(|| integrity("来源定位坐标系无效。"))?;
        for key in ["width_pt", "height_pt"] {
            if let Some(value) = nested_geometry.get(key) {
                if !value
                    .as_f64()
                    .is_some_and(|value| value.is_finite() && value > 0.0)
                {
                    return Err(integrity(format!("来源定位坐标系字段无效：{key}。")));
                }
            }
        }
        let localization = row
            .get("localization")
            .and_then(Value::as_str)
            .ok_or_else(|| integrity("来源定位精度标记无效。"))?;
        if !matches!(localization, "page_only" | "page_with_candidate_regions") {
            return Err(integrity("来源定位精度标记无效。"));
        }
        if row.get("issue_region_mapping").and_then(Value::as_str) != Some("unresolved") {
            return Err(integrity("来源定位问题区域映射状态无效。"));
        }
        for issue in field_array(&row, "source_issues")? {
            if !issue.is_object() {
                return Err(integrity("来源定位索引来源问题不是对象。"));
            }
        }
        if let Some(issues) = row.get("compile_issues") {
            let issues = issues
                .as_array()
                .ok_or_else(|| integrity("来源定位索引编译问题不是数组。"))?;
            for issue in issues {
                if !issue.is_object() {
                    return Err(integrity("来源定位索引编译问题不是对象。"));
                }
            }
        }
        if let Some(truth) = truth.as_deref_mut() {
            let saved = truth.page(source_id, page_number, page_sha)?;
            let expected_geometry = page_geometry(saved)?;
            if row.get("geometry") != Some(&expected_geometry) {
                return Err(integrity("来源定位几何信息与保存页不一致。"));
            }
            let expected_regions = visible_page_regions(saved, page_sha)?;
            if field_array(&row, "regions")? != &expected_regions {
                return Err(integrity("来源定位区域与保存页候选区域不一致。"));
            }
            let expected_issues = saved["issues"]
                .as_array()
                .ok_or_else(|| integrity("保存页问题清单不可读。"))?;
            if field_array(&row, "source_issues")? != expected_issues {
                return Err(integrity("来源定位来源问题与保存页不一致。"));
            }
        }
        let regions = field_array(&row, "regions")?;
        if regions.is_empty() != (localization == "page_only") {
            return Err(integrity("来源定位精度标记与区域数量不一致。"));
        }
        let mut region_ordinals = BTreeSet::new();
        let mut region_ids = BTreeSet::new();
        for region in regions {
            if !region.is_object() {
                return Err(integrity("来源定位索引区域不是对象。"));
            }
            if !matches!(
                region.get("kind").and_then(Value::as_str),
                Some("image" | "vector" | "image_body" | "chart_body" | "table_body" | "equation")
            ) {
                return Err(integrity("来源定位索引区域类型无效。"));
            }
            let bbox = region
                .get("bbox")
                .and_then(Value::as_array)
                .filter(|bbox| bbox.len() == 4)
                .ok_or_else(|| integrity("来源定位索引区域坐标无效。"))?;
            let mut coordinates = [0f64; 4];
            for (index, value) in bbox.iter().enumerate() {
                coordinates[index] = value
                    .as_f64()
                    .filter(|value| value.is_finite())
                    .ok_or_else(|| integrity("来源定位索引区域坐标无效。"))?;
            }
            let [x0, y0, x1, y1] = coordinates;
            let is_vector_line = region.get("kind").and_then(Value::as_str) == Some("vector");
            if x1 < x0 || y1 < y0 || (!is_vector_line && (x1 <= x0 || y1 <= y0)) {
                return Err(integrity("来源定位索引区域面积必须为正。"));
            }
            if x0 < -1.0 || y0 < -1.0 || x1 > page_width + 1.0 || y1 > page_height + 1.0 {
                return Err(integrity("来源定位索引区域坐标超出页面。"));
            }
            let ordinal = field_u64(region, "ordinal")?;
            if !region_ordinals.insert(ordinal) {
                return Err(integrity(format!("来源定位索引区域序号重复：{ordinal}。")));
            }
            let region_id = field_nonempty_str(region, "region_id")?;
            if !region_ids.insert(region_id.to_string())
                || !all_region_ids.insert(region_id.to_string())
            {
                return Err(integrity(format!(
                    "来源定位索引区域标识重复：{region_id}。"
                )));
            }
            if let Some(assets) = region.get("assets") {
                let assets = assets
                    .as_array()
                    .ok_or_else(|| integrity("来源定位索引区域资产不是数组。"))?;
                if assets.iter().any(|asset| {
                    !asset.as_object().is_some_and(|value| !value.is_empty())
                        && !asset.as_str().is_some_and(|value| !value.is_empty())
                }) {
                    return Err(integrity("来源定位索引区域资产为空或格式无效。"));
                }
            }
            if let Some(scope) = region.get("bbox_scope") {
                if !matches!(scope.as_str(), Some("region" | "parent_block")) {
                    return Err(integrity("来源定位索引区域坐标范围无效。"));
                }
            }
        }
        locations.insert(key, row);
    }
    if seen != expected {
        let missing = expected.difference(&seen).cloned().collect::<Vec<_>>();
        let extra = seen.difference(&expected).cloned().collect::<Vec<_>>();
        return Err(integrity(format!(
            "来源定位索引覆盖不完整：缺少 [{}]；多出 [{}]。",
            missing
                .iter()
                .map(|(source, page)| format!("{source} 第{page}页"))
                .collect::<Vec<_>>()
                .join("、"),
            extra
                .iter()
                .map(|(source, page)| format!("{source} 第{page}页"))
                .collect::<Vec<_>>()
                .join("、")
        )));
    }
    Ok(locations)
}

pub(super) fn finalize_export(
    project: &Path,
    output: &Path,
    run_id: &str,
    summary: &RunSummary,
    manifest: &[Value],
) -> Result<(), ProjectError> {
    finalize_export_with_operations(project, output, run_id, summary, manifest, |path, bytes| {
        publish_complete_manifest(output, path, bytes)
    })
}

pub(super) fn finalize_export_with_truth(
    project: &Path,
    output: &Path,
    run_id: &str,
    summary: &RunSummary,
    manifest: &[Value],
    unit_truth: &UnitTruth,
) -> Result<(), ProjectError> {
    finalize_export_operations(
        project,
        output,
        run_id,
        summary,
        manifest,
        Some(unit_truth),
        |path, bytes| publish_complete_manifest(output, path, bytes),
    )
}

pub(super) fn finalize_export_with_operations<Publish>(
    project: &Path,
    output: &Path,
    run_id: &str,
    summary: &RunSummary,
    manifest: &[Value],
    publish: Publish,
) -> Result<(), ProjectError>
where
    Publish: FnOnce(&Path, &[u8]) -> Result<(), ProjectError>,
{
    finalize_export_operations(project, output, run_id, summary, manifest, None, publish)
}

fn finalize_export_operations<Publish>(
    project: &Path,
    output: &Path,
    run_id: &str,
    summary: &RunSummary,
    manifest: &[Value],
    unit_truth: Option<&UnitTruth>,
    publish: Publish,
) -> Result<(), ProjectError>
where
    Publish: FnOnce(&Path, &[u8]) -> Result<(), ProjectError>,
{
    match finalize_export_inner(
        project, output, run_id, summary, manifest, unit_truth, publish,
    ) {
        Ok(()) => Ok(()),
        Err(failure) => match record_export_failure(output, run_id, &failure) {
            Ok(()) => Err(failure),
            Err(cleanup) => Err(combined_export_failure(failure, cleanup)),
        },
    }
}

fn finalize_export_inner<Publish>(
    project: &Path,
    output: &Path,
    run_id: &str,
    summary: &RunSummary,
    manifest: &[Value],
    unit_truth: Option<&UnitTruth>,
    publish: Publish,
) -> Result<(), ProjectError>
where
    Publish: FnOnce(&Path, &[u8]) -> Result<(), ProjectError>,
{
    let incomplete = output.join(INCOMPLETE_MARKER);
    let metadata = fs::symlink_metadata(&incomplete)
        .map_err(|e| integrity(format!("未完成导出缺少 incomplete 标记（{e}）。")))?;
    if project::is_link(&metadata) || !metadata.is_file() {
        return Err(integrity("未完成标记不是普通文件。"));
    }
    validate_export_bundle_phase(
        Some(project),
        output,
        run_id,
        summary,
        manifest,
        unit_truth,
        BundlePhase::PreManifest,
    )?;
    let path = output.join(COMPLETE_MANIFEST);
    let bytes = serde_json::to_vec_pretty(&json!({
        "schema_version":1,
        "run_id":run_id,
        "files":manifest,
        "self_included":false,
        "status":"complete"
    }))
    .map_err(|e| error("COMPILE_ENCODING", format!("导出清单编码失败：{e}。")))?;
    let expected = sha256(&bytes);
    let temporary = output.join(format!(".export-manifest.{}.tmp", uuid::Uuid::new_v4()));
    if path_exists(&temporary)? {
        return Err(integrity("导出清单临时路径已存在。"));
    }
    let mut file = new_file(&temporary)?;
    file.write_all(&bytes)
        .and_then(|_| file.sync_all())
        .map_err(|e| ProjectError::io(&temporary, e))?;
    let read_back = fingerprint_guard(
        &temporary,
        crate::compile_identity::read_after_write(&temporary, file)?,
    )?;
    if read_back.get("sha256").and_then(Value::as_str) != Some(expected.as_str())
        || read_back.get("bytes").and_then(Value::as_u64) != Some(bytes.len() as u64)
    {
        let _ = remove_if_exists(&temporary);
        return Err(integrity("导出清单临时文件读回校验失败。"));
    }
    remove_file_exact(&temporary)?;
    if path_exists(&path)? {
        let _ = remove_if_exists(&temporary);
        return Err(integrity("导出清单已存在。"));
    }
    publish(&path, &bytes)?;
    sync_output_directory(output)?;
    // 发布清单后必须重扫整个暂存束。manifest 自身的写入、目录级并发
    // 修改或注入的测试 hook 都只能在这里被抓到；此时 incomplete 仍然
    // 存在，任何失败都会留下 complete+incomplete 而不是 complete-only。
    validate_publish_bundle_with_truth(
        Some(project),
        output,
        run_id,
        summary,
        manifest,
        unit_truth,
    )?;
    Ok(())
}

fn remove_file_exact(path: &Path) -> Result<(), ProjectError> {
    fs::remove_file(path).map_err(|e| ProjectError::io(path, e))
}

fn sync_output_directory(output: &Path) -> Result<(), ProjectError> {
    #[cfg(unix)]
    {
        File::open(output)
            .and_then(|directory| directory.sync_all())
            .map_err(|e| ProjectError::io(output, e))?;
    }
    #[cfg(not(unix))]
    {
        let _ = output;
    }
    Ok(())
}

fn publish_complete_manifest(output: &Path, path: &Path, bytes: &[u8]) -> Result<(), ProjectError> {
    let expected = json!({"bytes": bytes.len() as u64, "sha256": sha256(bytes)});
    let temporary = output.join(format!(".export-manifest.{}.tmp", uuid::Uuid::new_v4()));
    if path_exists(&temporary)? {
        return Err(integrity("导出清单临时文件已存在。"));
    }
    let publish = (|| -> Result<(), ProjectError> {
        let mut file = new_file(&temporary)?;
        file.write_all(bytes)
            .map_err(|e| ProjectError::io(&temporary, e))?;
        file.sync_all()
            .map_err(|e| ProjectError::io(&temporary, e))?;
        if fingerprint_guard(
            &temporary,
            crate::compile_identity::read_after_write(&temporary, file)?,
        )? != expected
        {
            return Err(integrity("导出清单临时文件读回校验失败。"));
        }
        if path_exists(path)? {
            return Err(integrity("导出清单目标已存在。"));
        }
        fs::rename(&temporary, path).map_err(|e| ProjectError::io(path, e))?;
        sync_output_directory(output)?;
        Ok(())
    })();
    if let Err(failure) = publish {
        return match remove_if_exists(&temporary) {
            Ok(()) => Err(failure),
            Err(cleanup) => Err(combined_export_failure(failure, cleanup)),
        };
    }
    Ok(())
}

pub(super) fn record_export_failure(
    output: &Path,
    run_id: &str,
    failure: &ProjectError,
) -> Result<(), ProjectError> {
    let incomplete = output.join(INCOMPLETE_MARKER);
    let display = failure.to_string();
    let prefix = format!("{}：", failure.code());
    let message = display
        .strip_prefix(&prefix)
        .unwrap_or(&display)
        .to_string();
    let marker = json!({
        "schema_version": 1,
        "run_id": run_id,
        "status": "incomplete",
        "error_code": failure.code(),
        "error_message": message,
    });
    let mut cleanup_errors = Vec::new();
    let mut marker_written = false;
    match serde_json::to_vec_pretty(&marker) {
        Ok(bytes) => match replace_incomplete_marker(&incomplete, &bytes) {
            Ok(()) => marker_written = true,
            Err(cleanup) => cleanup_errors.push(format!("未完成标记写入失败：{cleanup}")),
        },
        Err(_) => cleanup_errors.push("未完成标记编码失败。".to_string()),
    }
    let manifest = output.join(COMPLETE_MANIFEST);
    let manifest_exists = match path_exists(&manifest) {
        Ok(exists) => exists,
        Err(cleanup) => {
            cleanup_errors.push(format!("导出清单状态读取失败：{cleanup}"));
            true
        }
    };
    if manifest_exists {
        match read_bounded(&manifest, MAX_CONTROL_BYTES, "导出清单") {
            Ok(raw) => match strict_json(&raw, "导出清单") {
                Ok(value) if value.get("status").and_then(Value::as_str) == Some("complete") => {
                    // 发布阶段的 complete+incomplete 是合法中间态：目录尚未
                    // 发布为成功导出，调用方会保留该状态并返回原始错误。
                    // 这里不把保留完整清单本身当作收尾失败。
                    if !marker_written {
                        // A complete manifest without its incomplete marker is the
                        // one state a failure must never leave behind. If the
                        // marker cannot be written, remove the complete manifest
                        // so the failed export cannot be mistaken for success.
                        match fs::remove_file(&manifest) {
                            Ok(()) => cleanup_errors.push(
                                "未完成标记无法写入，已移除完整清单，导出未成功。".to_string(),
                            ),
                            Err(cleanup) => cleanup_errors.push(format!(
                                "未完成标记无法写入且完整清单无法移除：{cleanup}；目录可能同时缺少未完成标记并保留完整清单，状态矛盾"
                            )),
                        }
                    }
                }
                Ok(_) => {}
                Err(cleanup) => {
                    cleanup_errors.push(format!("导出清单不可校验：{cleanup}"));
                    if !marker_written {
                        match fs::remove_file(&manifest) {
                            Ok(()) => cleanup_errors.push(
                                "未完成标记无法写入且清单不可校验，已移除不可信完整清单。".to_string(),
                            ),
                            Err(remove) => cleanup_errors.push(format!(
                                "未完成标记无法写入、清单不可校验且无法移除：{remove}；目录可能同时缺少未完成标记并保留不可信清单，状态矛盾"
                            )),
                        }
                    }
                }
            },
            Err(cleanup) => {
                cleanup_errors.push(format!("导出清单不可读：{cleanup}"));
                if !marker_written {
                    match fs::remove_file(&manifest) {
                        Ok(()) => cleanup_errors.push(
                            "未完成标记无法写入且清单不可读，已移除不可信完整清单。".to_string(),
                        ),
                        Err(remove) => cleanup_errors.push(format!(
                            "未完成标记无法写入、清单不可读且无法移除：{remove}；目录可能同时缺少未完成标记并保留不可信清单，状态矛盾"
                        )),
                    }
                }
            }
        }
    }
    if let Err(cleanup) = sync_output_directory(output) {
        cleanup_errors.push(format!("失败收尾后导出目录同步失败：{cleanup}"));
    }
    if cleanup_errors.is_empty() {
        Ok(())
    } else {
        Err(error("COMPILE_EXPORT_CLEANUP", cleanup_errors.join("；")))
    }
}

fn replace_incomplete_marker(path: &Path, bytes: &[u8]) -> Result<(), ProjectError> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_dir() => {
            fs::remove_dir(path).map_err(|e| ProjectError::io(path, e))?;
        }
        Ok(meta) if project::is_link(&meta) => {
            return Err(integrity("未完成标记路径是符号链接。"));
        }
        Ok(_) => {}
        Err(failure) if failure.kind() == std::io::ErrorKind::NotFound => {}
        Err(failure) => return Err(ProjectError::io(path, failure)),
    }
    replace_artifact(path, bytes)
}

fn replace_artifact(path: &Path, bytes: &[u8]) -> Result<(), ProjectError> {
    let mut file = if path.exists() {
        let file = store::guarded(path, false, false)?;
        crate::sidecar_workspace::check_links(&file, "COMPILE_INTEGRITY").map_err(|_| {
            error(
                "COMPILE_INTEGRITY",
                "导出诊断文件拥有多个硬链接或不能核对链接数。",
            )
        })?;
        file
    } else {
        new_file(path)?
    };
    file.set_len(0).map_err(|e| ProjectError::io(path, e))?;
    file.seek(SeekFrom::Start(0))
        .map_err(|e| ProjectError::io(path, e))?;
    file.write_all(bytes)
        .map_err(|e| ProjectError::io(path, e))?;
    file.sync_all().map_err(|e| ProjectError::io(path, e))?;
    let expected = json!({"bytes": bytes.len() as u64, "sha256": sha256(bytes)});
    let actual = fingerprint_guard(path, crate::compile_identity::read_after_write(path, file)?)?;
    if actual != expected {
        return Err(integrity("导出诊断文件读回校验失败。"));
    }
    Ok(())
}
