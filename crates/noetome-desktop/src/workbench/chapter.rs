//! One opaque token addresses a verified chapter in this process.
//! No IPC action can invoke a writer, provide an endpoint, or pass executable text.
use super::*;
use noetome_cli::production_compile::ChapterReader;

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Launch,
    Pick,
    Offline {
        project: String,
        run_id: String,
        revision: u64,
    },
    Check {
        token: String,
    },
    Sources {
        token: String,
        paragraph: usize,
        issue: Option<bool>,
    },
    Passage {
        token: String,
        paragraph: usize,
        issue: Option<bool>,
        ordinal: usize,
    },
    Export {
        token: String,
        parent: String,
        name: String,
        include_original: bool,
    },
    Close {
        token: String,
    },
}

#[cfg(windows)]
fn pick() -> Result<Option<PathBuf>, String> {
    Ok(rfd::FileDialog::new()
        .set_title("选择本机可信的章节阅读入口")
        .add_filter("阅读入口", &["json"])
        .pick_file())
}
#[cfg(not(windows))]
fn pick() -> Result<Option<PathBuf>, String> {
    Err("请选择 Windows 桌面版打开本地入口。".into())
}

impl WorkbenchState {
    pub fn chapter_action(&self, request: Request) -> Result<Value, String> {
        let path = match &request {
            Request::Launch => {
                let args = std::env::args_os().skip(1).collect::<Vec<_>>();
                if args.len() != 2 || args[0] != "--chapter" {
                    return Ok(Value::Null);
                }
                Some(PathBuf::from(&args[1]))
            }
            Request::Pick => match pick()? {
                Some(path) => Some(path),
                None => return Ok(Value::Null),
            },
            _ => None,
        };
        let mut slot = self
            .inner
            .chapter
            .try_lock()
            .map_err(|_| "本章正在核对，请稍候。".to_string())?;
        let show = |book: ChapterReader| -> Result<(ChapterReader, Value), String> {
            let record = book.view().map_err(|e| e.to_string())?;
            Ok((book, record))
        };
        if let Some(path) = path {
            let (book, record) = show(ChapterReader::open(&path).map_err(|e| e.to_string())?)?;
            *slot = Some(book);
            return Ok(record);
        }
        let token = match &request {
            Request::Offline {
                project,
                run_id,
                revision,
            } => {
                let path = crate::external_path::normalize(project)?;
                let (book, record) = show(
                    ChapterReader::offline(Path::new(&path), run_id, *revision)
                        .map_err(|e| e.to_string())?,
                )?;
                *slot = Some(book);
                return Ok(record);
            }
            Request::Check { token }
            | Request::Sources { token, .. }
            | Request::Passage { token, .. }
            | Request::Export { token, .. }
            | Request::Close { token } => token,
            _ => return Err("未知阅读动作。".into()),
        };
        let reader = slot
            .as_ref()
            .filter(|r| r.token() == token)
            .ok_or("本次阅读已失效，请重新打开。")?;
        match request {
            Request::Close { .. } => {
                *slot = None;
                Ok(Value::Null)
            }
            Request::Check { .. } => {
                reader.recheck().map_err(|e| e.to_string())?;
                Ok(json!({"token":reader.token(),"verified":true}))
            }
            Request::Sources {
                paragraph,
                issue: Some(true),
                ..
            } => reader.issue_sources(paragraph).map_err(|e| e.to_string()),
            Request::Passage {
                paragraph,
                ordinal,
                issue: Some(true),
                ..
            } => reader
                .issue_passage(paragraph, ordinal)
                .map_err(|e| e.to_string()),
            Request::Sources { paragraph, .. } => {
                reader.sources(paragraph).map_err(|e| e.to_string())
            }
            Request::Passage {
                paragraph, ordinal, ..
            } => reader
                .passage(paragraph, ordinal)
                .map_err(|e| e.to_string()),
            Request::Export {
                parent,
                name,
                include_original,
                ..
            } => self.publish_chapter(reader, &parent, &name, include_original),
            _ => Err("未知阅读动作。".into()),
        }
    }
}
