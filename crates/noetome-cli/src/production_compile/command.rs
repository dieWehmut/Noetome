use super::*;
use std::{ffi::OsString, path::PathBuf};

pub const HELP: &str = "Noetome 真实来源持久编译\n\ncompile create <项目> <来源ID数组.json> <编译配置.json> [--scope <物理页范围.json>]\ncompile run <项目> <run-id>\ncompile list <项目>\ncompile status <项目> <run-id>\ncompile control <项目> <run-id> <pause|cancel|retry|retry:片段ID:请求ID>\ncompile query <项目> <run-id> <concepts|atoms|evidence|issues|dispositions|pages|units|failed_units> [offset] [limit] [search]\ncompile evidence <项目> <run-id> <evidence-id>\ncompile export <项目> <run-id> <不存在的新Vault>\ncompile export-reading <项目> <run-id> <不存在的新Vault> [--include-original]\ncompile study-input <项目> <run-id> <选页.json>\ncompile export-study <项目> <run-id> <离线计划.json> <计划SHA256> <不存在的新Vault>\ncompile verify-study <项目> <run-id> <离线计划.json> <计划SHA256> <样章Vault>\ncompile chapter-preview <项目> <run-id> <编排配置.json>\ncompile chapter-write <项目> <run-id> <编排配置.json> <输入摘要> <工作目录> <本次请求数>\ncompile export-chapter|verify-chapter <项目> <run-id> <编排配置.json> <输入摘要> <工作目录> <学习库> [--include-original]\ncompile chapter-entry <项目> <run-id> <编排配置.json> <输入摘要> <工作目录> <学习库> <新阅读入口.json> [--include-original]\ncompile budget <migrate|status> <原累计账本.json>\n\n省略--scope时选择全部物理页；范围文件schema_version=1，按source_id指定page_ranges的start_page/end_page（一基含端点）。范围创建后固定，生产整理按实际用量记账，服务端决定输出长度。已保存候选为未核验草稿。pages与units范围分页不接受正文搜索。恢复不重置累计预算，来源包和知识笔记分别导出。\n";

#[derive(Debug, Clone)]
pub enum Command {
    Help,
    Create(PathBuf, PathBuf, PathBuf, Option<PathBuf>),
    Run(PathBuf, String),
    List(PathBuf),
    Status(PathBuf, String),
    Control(PathBuf, String, String),
    Query(PathBuf, String, String, u64, u32, String),
    Evidence(PathBuf, String, String),
    Export(PathBuf, String, PathBuf),
    ExportReading(PathBuf, String, PathBuf),
    ExportWithOriginal(PathBuf, String, PathBuf),
    StudyInput(PathBuf, String, PathBuf),
    Study(PathBuf, String, PathBuf, String, PathBuf, bool),
    Chapter(PathBuf, String, PathBuf, export::study::chapter::Action),
    Budget(String, PathBuf),
}
pub fn parse(args: &[OsString]) -> Result<Command, &'static str> {
    let bad = crate::INVALID_ARGUMENT;
    if args.is_empty() || (args.len() == 1 && (args[0] == "--help" || args[0] == "-h")) {
        return Ok(Command::Help);
    }
    let verb = args[0].to_str().ok_or(bad)?;
    let rest = &args[1..];
    let text = |i: usize| -> Result<String, &'static str> {
        rest.get(i)
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .ok_or(bad)
    };
    let path = |i: usize| -> Result<PathBuf, &'static str> {
        rest.get(i)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .ok_or(bad)
    };
    match (verb, rest.len()) {
        ("create", 3) => Ok(Command::Create(path(0)?, path(1)?, path(2)?, None)),
        ("create", 5) if rest[3] == "--scope" => Ok(Command::Create(
            path(0)?,
            path(1)?,
            path(2)?,
            Some(path(4)?),
        )),
        ("run", 2) => Ok(Command::Run(path(0)?, text(1)?)),
        ("list", 1) => Ok(Command::List(path(0)?)),
        ("status", 2) => Ok(Command::Status(path(0)?, text(1)?)),
        ("control", 3) => Ok(Command::Control(path(0)?, text(1)?, text(2)?)),
        ("query", n) if (3..=6).contains(&n) => Ok(Command::Query(
            path(0)?,
            text(1)?,
            text(2)?,
            if n > 3 {
                text(3)?.parse().map_err(|_| bad)?
            } else {
                0
            },
            if n > 4 {
                text(4)?.parse().map_err(|_| bad)?
            } else {
                20
            },
            if n > 5 { text(5)? } else { String::new() },
        )),
        ("evidence", 3) => Ok(Command::Evidence(path(0)?, text(1)?, text(2)?)),
        ("export", 3) => Ok(Command::Export(path(0)?, text(1)?, path(2)?)),
        ("export-reading", 3) => Ok(Command::ExportReading(path(0)?, text(1)?, path(2)?)),
        ("export-reading", 4) if rest[3] == "--include-original" => {
            Ok(Command::ExportWithOriginal(path(0)?, text(1)?, path(2)?))
        }
        ("study-input", 3) => Ok(Command::StudyInput(path(0)?, text(1)?, path(2)?)),
        ("export-study" | "verify-study", 5) => Ok(Command::Study(
            path(0)?,
            text(1)?,
            path(2)?,
            text(3)?,
            path(4)?,
            verb == "verify-study",
        )),
        ("chapter-preview", 3) => Ok(Command::Chapter(
            path(0)?,
            text(1)?,
            path(2)?,
            export::study::chapter::Action::Preview,
        )),
        ("chapter-write" | "export-chapter" | "verify-chapter", 6) => {
            use export::study::chapter::Action;
            let action = if verb == "chapter-write" {
                Action::Write(text(3)?, path(4)?, text(5)?.parse().map_err(|_| bad)?)
            } else {
                Action::Publish(text(3)?, path(4)?, path(5)?, verb == "verify-chapter")
            };
            Ok(Command::Chapter(path(0)?, text(1)?, path(2)?, action))
        }
        ("export-chapter" | "verify-chapter", 7) if rest[6] == "--include-original" => {
            Ok(Command::Chapter(
                path(0)?,
                text(1)?,
                path(2)?,
                export::study::chapter::Action::WithOriginal(
                    text(3)?,
                    path(4)?,
                    path(5)?,
                    verb == "verify-chapter",
                ),
            ))
        }
        ("chapter-entry", n) if n == 7 || n == 8 && rest[7] == "--include-original" => {
            Ok(Command::Chapter(
                path(0)?,
                text(1)?,
                path(2)?,
                export::study::chapter::Action::Entry(
                    text(3)?,
                    path(4)?,
                    path(5)?,
                    path(6)?,
                    n == 8,
                ),
            ))
        }
        ("budget", 2) => Ok(Command::Budget(text(0)?, path(1)?)),
        _ => Err(bad),
    }
}
pub fn execute(command: Command) -> Result<String, ProjectError> {
    let value = match command {
        Command::Help => return Ok(HELP.into()),
        Command::Create(project, selection, config, scope) => {
            let sources: Vec<String> =
                serde_json::from_slice(&read_artifact(&selection, 65536)?)
                    .map_err(|_| error("COMPILE_SELECTION", "来源ID选择不是JSON数组。"))?;
            let config: CompileConfig = serde_json::from_slice(&read_artifact(&config, 65536)?)
                .map_err(|_| error("COMPILE_CONFIG", "编译配置不可读。"))?;
            let scope: Option<CompileScope> = scope
                .map(|path| {
                    serde_json::from_slice(&read_artifact(&path, 65536)?)
                        .map_err(|_| error("COMPILE_SCOPE", "物理页范围不是版本化范围JSON。"))
                })
                .transpose()?;
            serde_json::to_value(create_scoped(&project, &sources, config, scope)?)
        }
        Command::Run(project, id) => {
            let expected = std::env::var_os(PAUSE_REVISION_ENV)
                .map(|value| {
                    value
                        .to_str()
                        .and_then(|text| text.parse::<u32>().ok())
                        .ok_or_else(|| error("COMPILE_CONTROL", "启动时暂停版本无效。"))
                })
                .transpose()?;
            serde_json::to_value(run_at_pause_revision(
                &project,
                &id,
                Arc::new(AtomicBool::new(false)),
                expected,
            )?)
        }
        Command::List(project) => serde_json::to_value(list(&project)?),
        Command::Status(project, id) => serde_json::to_value(status(&project, &id)?),
        Command::Control(project, id, action) => {
            serde_json::to_value(control(&project, &id, &action)?)
        }
        Command::Query(project, id, kind, offset, limit, search) => {
            Ok(query(&project, &id, &kind, offset, limit, &search)?)
        }
        Command::Evidence(project, id, eid) => Ok(evidence(&project, &id, &eid)?),
        Command::Export(project, id, output) => Ok(export(&project, &id, &output)?),
        Command::ExportReading(project, id, output) => {
            Ok(super::export_reading(&project, &id, &output)?)
        }
        Command::ExportWithOriginal(project, id, output) => Ok(
            super::export_reading_with_original(&project, &id, &output, None)?,
        ),
        Command::StudyInput(project, id, scope) => Ok(export::study::input(&project, &id, &scope)?),
        Command::Study(project, id, plan, digest, output, verify) => Ok(export::study::execute(
            &project, &id, &plan, &digest, &output, verify,
        )?),
        Command::Chapter(project, id, profile, action) => Ok(export::study::chapter::execute(
            &project, &id, &profile, action,
        )?),
        Command::Budget(action, ledger) => {
            let mut authority = match action.as_str() {
                "migrate" => BudgetAuthority::migrate(&ledger)?,
                "status" => BudgetAuthority::open(&ledger)?,
                _ => return Err(error("COMPILE_BUDGET", "预算支持migrate或status。")),
            };
            serde_json::to_value(authority.status()?)
        }
    }
    .map_err(|_| error("COMPILE_ENCODING", "命令结果编码失败。"))?;
    serde_json::to_string_pretty(&value)
        .map(|s| format!("{s}\n"))
        .map_err(|_| error("COMPILE_ENCODING", "命令结果编码失败。"))
}
