//! The webview can only open this session's last successful reading export.
//! No command accepts a shell command, executable, URL, or arbitrary open path.
use super::*;
use noetome_cli::text::sha256;
use same_file::Handle;
use std::fs::File;

const CHANGED: &str = "导出目录或笔记已改变，请手动检查文件。";
const BUSY: &str = "正在处理上一次导出，请稍候。";
const ENTRY: &str = "学习笔记.md";
const CHAPTER_ENTRY: &str = "章节导读.md";

pub(super) struct Receipt {
    chapter: Option<String>,
    project: PathBuf,
    run_id: String,
    root: PathBuf,
    directory: Handle,
    original: Option<(u64, String)>,
    fingerprint: String,
}

fn inspect(
    root: &Path,
    held: &mut Vec<File>,
    chapter: bool,
    expected: Option<&Value>,
) -> Result<(Handle, String), String> {
    let directory = Handle::from_file(study_draft::guard(root, true, false)?).map_err(io_error)?;
    let mut digests = Vec::new();
    let members: &[(&str, u64)] = if chapter {
        &[
            (CHAPTER_ENTRY, 16),
            ("主题笔记.md", 16),
            ("来源索引.md", 16),
            ("待核对.md", 16),
            ("编排对账.md", 16),
            (".noetome-study.json", 64),
        ]
    } else {
        &[(ENTRY, 16), ("export-manifest.json", 64)]
    };
    for &(name, mb) in members {
        let data = study_draft::read_member(&root.join(name), mb * 1024 * 1024, held)
            .map_err(|_| CHANGED.to_owned())?;
        let hash = sha256(&data);
        if let Some(report) = expected {
            let pinned = if name == ".noetome-study.json" {
                &report["index_sha256"]
            } else {
                &report["files"][name]
            };
            if *pinned != hash {
                return Err(CHANGED.into());
            }
        }
        digests.push(hash);
    }
    Ok((
        directory,
        sha256(json!([root, digests]).to_string().as_bytes()),
    ))
}

impl Receipt {
    fn check(
        &self,
        project: &Path,
        run_id: &str,
        receipt: &str,
        held: &mut Vec<File>,
    ) -> Result<(), String> {
        if self.project != project || self.run_id != run_id || self.fingerprint != receipt {
            return Err("导出记录与当前任务不一致。".into());
        }
        let (directory, fingerprint) = inspect(&self.root, held, self.chapter.is_some(), None)?;
        if let Some((length, digest)) = &self.original {
            held.push(
                noetome_cli::production_compile::hold_reading_original(&self.root, *length, digest)
                    .map_err(|_| CHANGED.to_owned())?,
            );
        }
        if directory != self.directory || fingerprint != self.fingerprint {
            return Err(CHANGED.into());
        }
        Ok(())
    }
}

impl WorkbenchState {
    pub fn compile_read_export(
        &self,
        project: &Path,
        run_id: &str,
        revision: u64,
        parent: &str,
        name: &str,
        include_original: bool,
    ) -> Result<Value, String> {
        project_entry::validate_name(name)?;
        let parent = PathBuf::from(crate::external_path::normalize(parent)?);
        ensure_plain_ancestors(&parent)?;
        if !parent.is_absolute() || !parent.is_dir() {
            return Err("请选择已有的本地文件夹。".into());
        }
        let root = parent.join(name);
        let mut slot = self.inner.reading.try_lock().map_err(|_| BUSY.to_owned())?;
        let report = if include_original {
            noetome_cli::production_compile::export_reading_with_original(
                project,
                run_id,
                &root,
                Some(revision),
            )
        } else {
            noetome_cli::production_compile::export_reading_at(project, run_id, &root, revision)
        }
        .map_err(|error| error.to_string())?;
        if report["raw_pdf_included"] != include_original {
            return Err(CHANGED.into());
        }
        if report["run_id"] != run_id || report["summary"]["ir_revision"] != revision {
            return Err(CHANGED.into());
        }
        let (directory, fingerprint) =
            inspect(&root, &mut Vec::new(), false, None).map_err(|_| {
                format!(
                    "文件已生成，但无法再次确认目录。请手动检查 {}",
                    root.display()
                )
            })?;
        let original = if include_original {
            let source = &report["summary"]["sources"][0];
            Some((
                source["byte_length"].as_u64().ok_or(CHANGED)?,
                source["source_sha256"].as_str().ok_or(CHANGED)?.to_owned(),
            ))
        } else {
            None
        };
        let result = json!({"run_id":run_id, "revision":revision, "path":root, "receipt":fingerprint,"raw_pdf_included":include_original});
        *slot = Some(Receipt {
            chapter: None,
            project: project.to_owned(),
            run_id: run_id.to_owned(),
            root,
            directory,
            original,
            fingerprint,
        });
        Ok(result)
    }

    pub(super) fn publish_chapter(
        &self,
        reader: &noetome_cli::production_compile::ChapterReader,
        parent: &str,
        name: &str,
        include: bool,
    ) -> Result<Value, String> {
        project_entry::validate_name(name)?;
        let parent = PathBuf::from(crate::external_path::normalize(parent)?);
        ensure_plain_ancestors(&parent)?;
        let root = parent.join(name);
        let mut slot = self.inner.reading.try_lock().map_err(|_| BUSY.to_owned())?;
        let report = reader.export(&root, include).map_err(|e| e.to_string())?;
        let mut held = Vec::new();
        let (directory, fingerprint) = inspect(&root, &mut held, true, Some(&report))?;
        let original = if include {
            let src = &report["original"];
            let size = src["bytes"].as_u64().ok_or(CHANGED)?;
            let digest = src["sha256"].as_str().ok_or(CHANGED)?;
            held.push(
                noetome_cli::production_compile::hold_reading_original(&root, size, digest)
                    .map_err(|_| CHANGED.to_owned())?,
            );
            Some((size, digest.to_owned()))
        } else {
            None
        };
        let run = reader.run();
        let result = json!({"run_id":run.run_id,"revision":run.ir_revision,"path":root,"receipt":fingerprint,"raw_pdf_included":include,"pin":report["pin"],"files":report["files"]});
        *slot = Some(Receipt {
            chapter: Some(reader.token().to_owned()),
            project: reader.project().into(),
            run_id: run.run_id.clone(),
            root,
            directory,
            original,
            fingerprint,
        });
        Ok(result)
    }

    pub fn open_study_export(
        &self,
        project: &Path,
        run_id: &str,
        receipt: &str,
        action: &str,
    ) -> Result<(), String> {
        let slot = self.inner.reading.try_lock().map_err(|_| BUSY.to_owned())?;
        let saved = slot.as_ref().ok_or("当前窗口还没有成功导出的草稿。")?;
        let mut held = Vec::new();
        saved.check(project, run_id, receipt, &mut held)?;
        if let Some(token) = &saved.chapter {
            let current = self.inner.chapter.try_lock().map_err(|_| BUSY.to_owned())?;
            let reader = current
                .as_ref()
                .filter(|r| r.token() == token)
                .ok_or(CHANGED)?;
            reader.current().map_err(|_| CHANGED.to_owned())?;
        }
        let target = match action {
            "folder" => crate::external_path::argument(&saved.root)?,
            "choose" => OsString::from("obsidian://choose-vault"),
            "obsidian" => OsString::from(reading_uri::note_uri(&saved.root.join(
                if saved.chapter.is_some() {
                    CHAPTER_ENTRY
                } else {
                    ENTRY
                },
            ))?),
            _ => return Err("没有这个打开方式。".into()),
        };
        open_target(target)
    }
}

#[cfg(windows)]
fn open_target(target: OsString) -> Result<(), String> {
    // Pass the validated target as data. PowerShell never parses its contents.
    use std::os::windows::process::CommandExt;
    let mut command = std::process::Command::new(powershell()?);
    use_native_modules(&mut command);
    let status = command
        .args(["-NoProfile","-NonInteractive","-Command",
            "$ErrorActionPreference='Stop'; $p=New-Object System.Diagnostics.ProcessStartInfo; $p.UseShellExecute=$true; $p.FileName=$env:NOETOME_READING_TARGET; [void][System.Diagnostics.Process]::Start($p)"])
        .env("NOETOME_READING_TARGET",target)
        .creation_flags(0x08000000)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .status().map_err(io_error)?;
    if status.success() {
        Ok(())
    } else {
        Err("无法打开。请确认已安装 Obsidian，或复制目录手动打开。".into())
    }
}

#[cfg(not(windows))]
fn open_target(_: OsString) -> Result<(), String> {
    Err("请复制目录后在本地打开。".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opening_requires_the_matching_receipt_and_current_files() {
        let root = std::env::temp_dir().join(format!(
            "noetome-receipt-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        for name in [ENTRY, "export-manifest.json"] {
            fs::write(root.join(name), "v1").unwrap();
        }
        let (directory, fingerprint) = inspect(&root, &mut Vec::new(), false, None).unwrap();
        let saved = Receipt {
            chapter: None,
            project: root.clone(),
            run_id: "saved".into(),
            root: root.clone(),
            original: None,
            directory,
            fingerprint,
        };
        let check = |p: &Path, id: &str, key: &str| saved.check(p, id, key, &mut Vec::new());
        assert!(check(&root, "saved", &saved.fingerprint).is_ok());
        assert!(check(&root, "saved", "bad").is_err());
        assert!(check(&root, "other", &saved.fingerprint).is_err());
        assert!(check(&root.join("other"), "saved", &saved.fingerprint).is_err());
        for name in [ENTRY, "export-manifest.json"] {
            fs::write(root.join(name), "v2").unwrap();
            assert!(check(&root, "saved", &saved.fingerprint).is_err());
            fs::write(root.join(name), "v1").unwrap();
        }
        drop(saved);
        for name in [ENTRY, "export-manifest.json"] {
            fs::remove_file(root.join(name)).unwrap();
        }
        fs::remove_dir(root).unwrap();
    }
}
