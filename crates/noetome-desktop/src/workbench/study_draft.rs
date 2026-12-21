use super::*;
use crate::external_path::{argument, normalize};
use noetome_cli::{study_draft as draft, text::sha256};
use std::fs::File;

mod reader;

const MAIN: &str = "210dde0b-2f51-4012-8ed5-d2ed64325b9b";
const OVERLAP: &str = "aeedb009-610b-41fc-b73c-7fbf6e133965";
const CHANGED: &str = "草稿作业、来源路径或检查点已变化，请重新查看状态后确认。";
const PACKAGE: &str = "安装载荷校验失败，请检查本版本相邻的 CLI、受控脚本和安装清单。";
const BUSY: &str = "工作目录正在使用，不能同时导出或复验。";

#[derive(Deserialize)]
#[serde(tag = "study_draft", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Init {
        work: String,
        overlap: String,
    },
    Open {
        work: String,
        overlap: String,
    },
    Status {},
    Progress {},
    Pause {},
    Recheck {},
    Run {
        limit: u32,
    },
    Resume {
        limit: u32,
        pause_revision: String,
    },
    Export {
        output: String,
        #[serde(default)]
        parallel: Vec<usize>,
    },
    Verify {
        output: String,
        #[serde(default)]
        parallel: Vec<usize>,
    },
    LocalPairs {},
    Read {
        output: String,
        #[serde(default)]
        parallel: Vec<usize>,
    },
    ReadCheck {
        manifest: String,
    },
}

#[derive(Clone)]
struct Paths {
    main: PathBuf,
    overlap: PathBuf,
    work: PathBuf,
}

#[derive(Clone)]
pub(super) struct Session {
    paths: Paths,
    job: String,
    id: String,
    snapshot: String,
    spent: bool,
    reader: Option<reader::Binding>,
}

fn local(text: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(normalize(text)?);
    if !path.is_absolute()
        || !matches!(path.components().next(), Some(std::path::Component::Prefix(prefix))
            if matches!(prefix.kind(), std::path::Prefix::Disk(_)))
        || path.file_name().is_none()
    {
        return Err("请输入本机盘符开头的完整目录路径，不能使用共享目录或磁盘根目录。".into());
    }
    ensure_plain_ancestors(&path)?;
    Ok(path)
}

fn production_root() -> Result<PathBuf, String> {
    if !cfg!(windows) || std::env::var_os(crate::desktop_data::ENVIRONMENT).is_some() {
        return Err("正式草稿需要 Windows 安装版及默认本机配置，隔离配置不访问生产服务。".into());
    }
    let root = profile_root()?;
    ensure_plain_ancestors(&root)?;
    if !root.is_dir() {
        return Err("未找到默认 Noetome 生产配置，请检查当前 Windows 用户。".into());
    }
    Ok(root)
}

fn outside(path: &Path, work: bool) -> Result<(), String> {
    noetome_cli::extraction_preview::ensure_outside_vault(path).map_err(|err| err.to_string())?;
    let profile = production_root()?;
    let exe = std::env::current_exe().map_err(io_error)?;
    let install = exe.parent().ok_or(PACKAGE)?;
    for ancestor in path.ancestors() {
        if !ancestor.try_exists().map_err(io_error)? {
            continue;
        }
        if same_file::is_same_file(ancestor, install).map_err(io_error)?
            || same_file::is_same_file(ancestor, &profile).map_err(io_error)?
        {
            return Err("请在安装目录与产品配置目录之外选择私有目录。".into());
        }
        for marker in [
            ".git",
            "project.json",
            ".noetome-compile",
            ".noetome-corpus",
            "draft.sqlite",
        ] {
            if marker == "draft.sqlite" && work && ancestor == path {
                continue;
            }
            match ancestor.join(marker).symlink_metadata() {
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => (),
                _ => return Err("请选择仓库、项目、Vault 和其他草稿之外的私有目录。".into()),
            }
        }
    }
    Ok(())
}

fn core_error(error: Box<dyn std::error::Error + Send + Sync>) -> String {
    format!(
        "草稿检查未通过。{}",
        error.to_string().chars().take(240).collect::<String>()
    )
}

fn identify(report: &Value, job: &str) -> Result<(), String> {
    if report["job"] != job || job.is_empty() {
        return Err(CHANGED.into());
    }
    Ok(())
}

fn fingerprint(report: &Value) -> String {
    sha256(report.to_string().as_bytes())
}

pub(super) fn guard(path: &Path, directory: bool, writable: bool) -> Result<File, String> {
    ensure_plain_ancestors(path)?;
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        if directory {
            options.access_mode(0x80);
        }
        options
            .share_mode(if directory || writable { 3 } else { 1 })
            .custom_flags(0x02200000);
    }
    #[cfg(not(windows))]
    let _ = writable;
    let file = options.open(path).map_err(io_error)?;
    let meta = file.metadata().map_err(io_error)?;
    if is_link(&meta)
        || !(if directory {
            meta.is_dir()
        } else {
            meta.is_file()
        })
    {
        return Err("目录或文件类型不安全。".into());
    }
    #[cfg(windows)]
    if !directory
        && winapi_util::file::information(&file)
            .map_err(io_error)?
            .number_of_links()
            != 1
    {
        return Err("不允许多硬链接文件。".into());
    }
    #[cfg(unix)]
    if !directory {
        use std::os::unix::fs::MetadataExt;
        if meta.nlink() != 1 {
            return Err("不允许多硬链接文件。".into());
        }
    }
    Ok(file)
}

pub(super) fn read_member(
    path: &Path,
    maximum: u64,
    held: &mut Vec<File>,
) -> Result<Vec<u8>, String> {
    let file = guard(path, false, false)?;
    let length = file.metadata().map_err(io_error)?.len();
    if length == 0 || length > maximum {
        return Err(PACKAGE.into());
    }
    let mut data = Vec::with_capacity(length as usize);
    (&file)
        .take(length + 1)
        .read_to_end(&mut data)
        .map_err(io_error)?;
    if data.len() as u64 != length {
        return Err(PACKAGE.into());
    }
    held.push(file);
    Ok(data)
}

fn installed(held: &mut Vec<File>) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(io_error)?;
    let root = exe.parent().ok_or(PACKAGE)?;
    for ancestor in root.ancestors() {
        held.push(guard(ancestor, true, false)?);
    }
    held.push(guard(&root.join("helpers"), true, false)?);
    let raw = read_member(&root.join("payload-manifest.json"), 16 << 20, held)?;
    let digest = read_member(&root.join("payload-manifest.sha256"), 128, held)?;
    let manifest: Value = serde_json::from_slice(&raw).map_err(|_| PACKAGE)?;
    if std::str::from_utf8(&digest).map_err(|_| PACKAGE)?.trim() != sha256(&raw)
        || manifest["schema_version"] != 1
        || manifest["producer"] != "noetome-windows-installer-payload"
        || manifest["target"] != "x86_64-pc-windows-msvc"
        || manifest["version"] != env!("CARGO_PKG_VERSION")
    {
        return Err(PACKAGE.into());
    }
    let files = manifest["files"].as_array().ok_or(PACKAGE)?;
    for (name, expected) in [
        ("noetome.exe", None),
        (
            "helpers/invoke_compile_credential.ps1",
            Some(include_bytes!("../../../../scripts/invoke_compile_credential.ps1").as_slice()),
        ),
        (
            "helpers/text_api_support.ps1",
            Some(include_bytes!("../../../../scripts/text_api_support.ps1").as_slice()),
        ),
    ] {
        let mut matches = files.iter().filter(|item| item["path"] == name);
        let member = matches.next().ok_or(PACKAGE)?;
        let bytes = read_member(
            &root.join(name),
            if expected.is_some() {
                1 << 20
            } else {
                256 << 20
            },
            held,
        )?;
        if matches.next().is_some()
            || member["bytes"] != bytes.len()
            || member["sha256"] != sha256(&bytes)
            || expected.is_some_and(|script| script != bytes)
            || (expected.is_none()
                && manifest["source_inputs"]["cli"]["sha256"] != member["sha256"])
        {
            return Err(PACKAGE.into());
        }
    }
    Ok(root.to_owned())
}

fn check_send(report: &Value, limit: u32, revision: Option<&str>) -> Result<(), String> {
    if report["mode"] != "live_audit"
        || report["blocked"] != false
        || report["unsealed_response"] != false
        || report["recheck_required"] != false
        || report["stage"] == "ready"
        || report["next_reservation"].as_u64().is_none()
    {
        return Err("该作业不可发送，请查看最新额度和检查点。".into());
    }
    let metered = report["budget"]["metered"] == true;
    if limit == 0
        || (!metered && limit > 48)
        || (report["trial_required"] != false && limit != 1)
        || match report["budget"].get("remaining_calls") {
            Some(Value::Null) => report["reasoning_effort"] != "max",
            Some(remaining) => remaining.as_u64().is_none_or(|n| u64::from(limit) > n),
            None => true,
        }
    {
        return Err("首发仅限 1 次，每次执行至多 48 批，请核对最新用量和授权。".into());
    }
    if report["resume_required"] != revision.is_some()
        || revision.is_some_and(|value| {
            report["pause_revision"]
                .as_u64()
                .is_none_or(|actual| actual.to_string() != value)
        })
    {
        return Err(CHANGED.into());
    }
    Ok(())
}

fn check_parallel(parallel: &[usize]) -> Result<(), String> {
    draft::live::validate_reading_ids(parallel).map_err(core_error)
}

fn check_selection(report: &Value, parallel: &[usize]) -> Result<(), String> {
    if local_digest(report).is_none() && !parallel.is_empty() {
        return Err("仅本地编排草稿可手选同段对读。".into());
    }
    Ok(())
}

fn local_digest(report: &Value) -> Option<&str> {
    report["local_outline"]["digest"]
        .as_str()
        .filter(|digest| !digest.is_empty())
}

fn local_stopped(report: &Value) -> bool {
    report["mode"] == "live_audit"
        && report["budget"]["pending_calls"] == 0
        && report["local_outline_invalid"] != true
        && report["stage"] == "coordinate"
        && report["blocked"] == true
        && report["budget"]["request_overrun"] == true
}

fn clean_checkpoint(report: &Value) -> bool {
    report["unsealed_response"] == false
        && report["recheck_required"] == false
        && report["trial_required"] == false
}

fn bind_pair_report(report: &Value, job: &str, digest: &str) -> Result<(), String> {
    identify(report, job)?;
    if report["digest"] != digest {
        return Err(CHANGED.into());
    }
    Ok(())
}

fn bridge_args(
    root: &Path,
    credential: &Path,
    paths: &Paths,
    limit: u32,
    revision: Option<&str>,
) -> Result<Vec<OsString>, String> {
    let mut args = vec![
        "-NoProfile".into(),
        "-NonInteractive".into(),
        "-ExecutionPolicy".into(),
        "Bypass".into(),
        "-File".into(),
        argument(&root.join("helpers/invoke_compile_credential.ps1"))?,
        "-Binary".into(),
        argument(&root.join("noetome.exe"))?,
        "-CredentialFile".into(),
        argument(credential)?,
        "-DraftLive".into(),
        if revision.is_some() { "resume" } else { "run" }.into(),
        "-Work".into(),
        argument(&paths.work)?,
        "-MainProject".into(),
        argument(&paths.main)?,
        "-OverlapProject".into(),
        argument(&paths.overlap)?,
        if limit > 48 { "-BatchCount" } else { "-Limit" }.into(),
        limit.to_string().into(),
    ];
    if let Some(value) = revision {
        args.extend([OsString::from("-PauseRevision"), value.into()]);
    }
    Ok(args)
}

fn worker_result(output: ChildOutput, job: &str) -> Result<Value, String> {
    if output.failure.is_some() {
        return Err("核对已停止，执行时间或输出超限。未结算的调用仍占额度。".into());
    }
    if output.code != Some(0) {
        let message = String::from_utf8_lossy(&output.stderr);
        return Err(if message.contains("credential-missing")
            || message.contains("credential-unavailable")
        {
            "当前 Windows 用户的凭据缺失或不可用。"
        } else if message.contains("暂停") {
            "已暂停或暂停版本已变化，请重新确认。"
        } else if message.contains("已有执行者") {
            "工作目录已有执行者，请等待其结束。"
        } else {
            "本次核对未通过，已停止。请查看最近尝试和检查点。"
        }
        .into());
    }
    let report: Value =
        serde_json::from_slice(&output.stdout).map_err(|_| "核对进程未返回有效状态。")?;
    identify(&report, job)?;
    if report["mode"] != "live_audit" {
        return Err(CHANGED.into());
    }
    Ok(json!({"job":job}))
}

fn public_report(mut report: Value, session: &str) -> Result<Value, String> {
    report["session"] = json!(session);
    report["pause_revision"] = json!(
        report["pause_revision"]
            .as_i64()
            .ok_or(CHANGED)?
            .to_string()
    );
    for item in report["attempts"].as_array_mut().ok_or(CHANGED)? {
        *item = json!({
            "stage":item["stage"], "result":item["result"], "state":item["state"],
            "sent":item["settlement"]["network_attempts"] == 1,
            "isolated_invalid":item["isolated_invalid"]
        });
    }
    Ok(report)
}

impl Paths {
    fn guards(&self) -> Result<Vec<File>, String> {
        let mut held = self
            .work
            .ancestors()
            .map(|path| guard(path, true, false))
            .collect::<Result<Vec<_>, _>>()?;
        held.push(guard(&self.work.join("draft.v1"), false, false)?);
        held.push(guard(&self.work.join("draft.sqlite"), false, true)?);
        Ok(held)
    }

    fn audit(&self) -> Result<Value, String> {
        outside(&self.work, true)?;
        let report =
            draft::live::status(&self.work, &self.main, &self.overlap).map_err(core_error)?;
        if report["mode"] != "live_audit"
            || report["runs"][0]["run"] != MAIN
            || report["runs"][1]["run"] != OVERLAP
        {
            return Err(CHANGED.into());
        }
        Ok(report)
    }
}

fn worker_timeout_ms(limit: u32) -> u64 {
    // Allow two minutes for setup and 30 seconds per audited checkpoint.
    120_000 + u64::from(limit) * (draft::live::REQUEST_TIMEOUT_SECONDS + 30) * 1_000
}

impl Session {
    fn claim(&mut self, id: &str, main: &Path, sending: bool) -> Result<Self, String> {
        if self.id != id || self.paths.main != main || (sending && self.spent) {
            return Err(CHANGED.into());
        }
        self.spent |= sending;
        Ok(self.clone())
    }

    fn send(&self, limit: u32, revision: Option<&str>) -> Result<Value, String> {
        let mut held = self.paths.guards()?;
        let report = self.current()?;
        check_send(&report, limit, revision)?;
        let root = installed(&mut held).map_err(|_| PACKAGE)?;
        let (credential, _) = profile_paths_in(&production_root()?, LIVE_LEDGER_NAME);
        ensure_plain_ancestors(&credential)?;
        let program = powershell()?;
        if !program.is_absolute() {
            return Err("Windows PowerShell 路径无效。".into());
        }
        let args = bridge_args(&root, &credential, &self.paths, limit, revision)?;
        let timeout_ms = if report["budget"]["metered"] == true {
            0
        } else {
            worker_timeout_ms(limit)
        };
        let output = run_bounded(
            &program,
            &args,
            &Arc::new(AtomicBool::new(false)),
            None,
            timeout_ms,
        )
        .map_err(|_| "受控核对进程启动或清理失败，请先查看状态。")?;
        worker_result(output, &self.job)
    }

    fn progress(&self) -> Result<Value, String> {
        let report = draft::status(&self.paths.work).map_err(core_error)?;
        identify(&report, &self.job)?;
        Ok(report)
    }

    fn current(&self) -> Result<Value, String> {
        let report = self.paths.audit()?;
        identify(&report, &self.job)?;
        if fingerprint(&report) != self.snapshot {
            return Err(CHANGED.into());
        }
        Ok(report)
    }

    fn hold_current(&self) -> Result<(Vec<File>, File, Value), String> {
        let held = self.paths.guards()?;
        let lock = guard(&self.paths.work.join("live.lock"), false, true).map_err(|_| BUSY)?;
        lock.try_lock().map_err(|_| BUSY)?;
        let report = self.current()?;
        Ok((held, lock, report))
    }

    fn publish(&self, output: &str, verify: bool, parallel: &[usize]) -> Result<Value, String> {
        check_parallel(parallel)?;
        let target = local(output)?;
        outside(&target, false)?;
        let exists = target.try_exists().map_err(io_error)?;
        if exists != verify {
            return Err(if exists {
                "导出目录已存在，请使用全新的目录名。"
            } else {
                "请指定已导出的目录。"
            }
            .into());
        }
        let (_held, _lock, report) = self.hold_current()?;
        check_selection(&report, parallel)?;
        let edition = local_digest(&report);
        let allowed = match edition {
            None => report["stage"] == "ready" && report["blocked"] == false,
            Some(_) => local_stopped(&report),
        };
        if !allowed || !clean_checkpoint(&report) || self.progress()?["head"] != report["head"] {
            return Err("需完成正式核对、协调、编排并确认全部检查点。".into());
        }
        let checked = if let Some(digest) = edition {
            draft::live::local_vault_with_reading(
                &self.paths.work,
                &self.paths.main,
                &self.paths.overlap,
                &target,
                digest,
                verify,
                parallel,
            )
        } else if verify {
            draft::verify(&self.paths.work, &target)
        } else {
            draft::export(&self.paths.work, &target)
        }
        .map_err(core_error)?;
        if checked["revision"] != report["revision"] {
            return Err(CHANGED.into());
        }
        Ok(json!({"job":self.job,"output":target,"check":checked}))
    }

    fn local_pairs(&self) -> Result<Value, String> {
        let (_held, _lock, report) = self.hold_current()?;
        let digest = local_digest(&report).ok_or("仅已认证的本地编排停机版可查看同段对读。")?;
        if !local_stopped(&report)
            || !clean_checkpoint(&report)
            || self.progress()?["head"] != report["head"]
        {
            return Err("仅已认证的本地编排停机版可查看同段对读。".into());
        }
        let pairs = draft::live::local_pairs(
            &self.paths.work,
            &self.paths.main,
            &self.paths.overlap,
            digest,
        )
        .map_err(core_error)?;
        bind_pair_report(&pairs, &self.job, digest)?;
        Ok(pairs)
    }
}

impl WorkbenchState {
    fn draft_session(&self) -> Result<std::sync::MutexGuard<'_, Option<Session>>, String> {
        self.inner.draft.lock().map_err(|_| CHANGED.into())
    }

    fn observe(&self, paths: Paths, report: Value) -> Result<Value, String> {
        let job = report["job"].as_str().ok_or(CHANGED)?.to_owned();
        let id = format!("B20-R02:{job}:{}", NEXT_JOB.fetch_add(1, Ordering::SeqCst));
        let snapshot = fingerprint(&report);
        let view = public_report(report, &id)?;
        *self.draft_session()? = Some(Session {
            paths,
            job,
            id,
            snapshot,
            spent: false,
            reader: None,
        });
        Ok(view)
    }

    pub fn study_draft(
        &self,
        project: String,
        run_id: String,
        request: Request,
    ) -> Result<Value, String> {
        use Request::*;
        let _operation = match request {
            Pause {} | Progress {} => None,
            _ => Some(self.begin()?),
        };
        let main = local(&project)?;
        let init = matches!(request, Init { .. });
        if let Init { work, overlap } | Open { work, overlap } = request {
            if run_id != "B20-R02" {
                return Err(CHANGED.into());
            }
            *self.draft_session()? = None;
            let paths = Paths {
                main,
                overlap: local(&overlap)?,
                work: local(&work)?,
            };
            outside(&paths.work, true)?;
            let created = if init {
                if paths.work.try_exists().map_err(io_error)? {
                    return Err("草稿工作目录已存在，请打开已有草稿或换一个新目录。".into());
                }
                let inputs = [(paths.main.clone(), MAIN), (paths.overlap.clone(), OVERLAP)];
                Some(draft::init(&paths.work, &inputs).map_err(core_error)?)
            } else {
                None
            };
            let _held = paths.guards()?;
            let report = paths.audit().map_err(|error| {
                if init {
                    format!("已初始化，保留工作目录，请用打开已有草稿重新检查。{error}")
                } else {
                    error
                }
            })?;
            if let Some(initial) = created {
                identify(&report, initial["job"].as_str().ok_or(CHANGED)?)?;
            }
            return self.observe(paths, report);
        }
        let sending = matches!(request, Run { .. } | Resume { .. });
        let session = {
            let mut current = self.draft_session()?;
            let active = current.as_mut().ok_or(CHANGED)?;
            let claimed = active.claim(&run_id, &main, sending)?;
            if !matches!(request, ReadCheck { .. }) {
                active.reader = None;
            }
            claimed
        };
        match request {
            Progress {} => {
                let _held = session.paths.guards()?;
                session.progress()
            }
            Pause {} => {
                let _held = session.paths.guards()?;
                session.progress()?;
                let paused = draft::live::pause(&session.paths.work).map_err(core_error)?;
                identify(&paused, &session.job)?;
                Ok(json!({"job":session.job,"pause_requested":true}))
            }
            Status {} | Recheck {} => {
                let paths = &session.paths;
                let _held = paths.guards()?;
                let report = if matches!(request, Recheck {}) {
                    session.progress()?;
                    draft::live::recheck(&paths.work, &paths.main, &paths.overlap)
                        .map_err(core_error)?
                } else {
                    paths.audit()?
                };
                identify(&report, &session.job)?;
                self.observe(session.paths, report)
            }
            Run { limit } => session.send(limit, None),
            Resume {
                limit,
                pause_revision,
            } => session.send(limit, Some(&pause_revision)),
            Export { output, parallel } => session.publish(&output, false, &parallel),
            Verify { output, parallel } => session.publish(&output, true, &parallel),
            LocalPairs {} => session.local_pairs(),
            Read { output, parallel } => {
                let (data, binding) = session.read(&output, &parallel)?;
                let mut current = self.draft_session()?;
                current
                    .as_mut()
                    .filter(|s| s.id == session.id)
                    .ok_or(CHANGED)?
                    .reader = Some(binding);
                Ok(data)
            }
            ReadCheck { manifest } => {
                let binding = session.reader.as_ref().ok_or(reader::EXPIRED)?;
                if binding.confirm(&session.paths, &manifest).is_err() {
                    if let Some(s) = self
                        .draft_session()?
                        .as_mut()
                        .filter(|s| s.id == session.id)
                    {
                        s.reader = None;
                    }
                    return Err(reader::EXPIRED.into());
                }
                Ok(json!({"session":session.id,"manifest":manifest}))
            }
            Init { .. } | Open { .. } => unreachable!(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report() -> Value {
        json!({"job":"offline-example", "mode":"live_audit", "stage":"review", "blocked":false,
            "resume_required":false, "trial_required":true, "recheck_required":false, "unsealed_response":false,
            "pause_revision":0, "next_reservation":20000, "budget":{"remaining_calls":12},
            "attempts":[{"result":"unsealed", "request":{"internal":true}, "ticket":"hidden"}]})
    }

    #[test]
    fn worker_timeout_keeps_fixed_and_per_request_margin() {
        assert_eq!(worker_timeout_ms(1), 450_000);
        assert_eq!(worker_timeout_ms(48), 15_960_000);
    }

    #[test]
    fn commands_are_closed_and_pause_revision_is_resume_only() {
        assert!(matches!(
            serde_json::from_value::<crate::CompileControl>(json!("pause")),
            Ok(crate::CompileControl::Legacy(_))
        ));
        assert!(matches!(
            serde_json::from_value::<crate::CompileControl>(json!({"study_draft":"pause"})),
            Ok(crate::CompileControl::StudyDraft(Request::Pause {}))
        ));
        for command in [
            json!({"study_draft":"apply"}),
            json!({"study_draft":"resume","limit":1}),
            json!({"study_draft":"run","limit":1,"pause_revision":"0"}),
            json!({"study_draft":"status","script":"file"}),
            json!({"study_draft":"open","work":"dir","overlap":"other","ledger":"file"}),
            json!({"study_draft":"run","limit":1,"model":"fake","body":"request"}),
        ] {
            assert!(serde_json::from_value::<Request>(command).is_err());
        }
        let mut view = report();
        assert!(check_send(&view, 1, None).is_ok());
        assert!(check_send(&view, 1, Some("0")).is_err());
        assert!(check_send(&view, 2, None).is_err());
        view["resume_required"] = json!(true);
        assert!(check_send(&view, 1, Some("0")).is_ok());
        view["pause_revision"] = json!(1);
        assert!(check_send(&view, 1, Some("0")).is_err());
        view["trial_required"] = json!(false);
        assert!(check_send(&view, 12, Some("1")).is_ok());
        for limit in [0, 13, 49] {
            assert!(check_send(&view, limit, Some("1")).is_err());
        }
        view["budget"]["remaining_calls"] = Value::Null;
        assert!(check_send(&view, 1, Some("1")).is_err());
        view["reasoning_effort"] = json!("max");
        assert!(check_send(&view, 48, Some("1")).is_ok());
        assert!(check_send(&view, 49, Some("1")).is_err());
        let mut metered = view.clone();
        metered["budget"]["metered"] = json!(true);
        assert!(check_send(&metered, 49, Some("1")).is_ok());
        assert!(check_send(&metered, 0, Some("1")).is_err());
        assert!(check_send(&metered, 49, Some("0")).is_err());
        view["budget"]
            .as_object_mut()
            .unwrap()
            .remove("remaining_calls");
        assert!(check_send(&view, 1, Some("1")).is_err());
        view["budget"]["remaining_calls"] = Value::Null;
        for field in ["blocked", "recheck_required", "unsealed_response"] {
            let mut blocked = view.clone();
            blocked[field] = json!(true);
            assert!(check_send(&blocked, 1, Some("1")).is_err());
        }
        view["mode"] = json!("offline_unverified");
        assert!(check_send(&view, 1, Some("1")).is_err());
    }

    #[test]
    fn observation_is_single_use_and_keeps_pause_available() {
        let mut session = Session {
            paths: Paths {
                main: "main".into(),
                overlap: "other".into(),
                work: "work".into(),
            },
            job: "example".into(),
            id: "view".into(),
            snapshot: fingerprint(&report()),
            spent: false,
            reader: None,
        };
        let main = Path::new("main");
        assert!(session.claim("view", Path::new("other"), true).is_err());
        assert!(session.claim("old", main, true).is_err());
        assert!(session.claim("view", main, true).is_ok());
        assert!(session.claim("view", main, true).is_err());
        assert!(session.claim("view", main, false).is_ok());
        let mut changed = report();
        changed["pause_revision"] = json!(1);
        assert_ne!(fingerprint(&changed), session.snapshot);
    }

    #[test]
    fn worker_output_never_reaches_the_view_unfiltered() {
        let output = |code| ChildOutput {
            code: Some(code),
            failure: None,
            stdout: report().to_string().into_bytes(),
            stderr: b"private worker diagnostic".to_vec(),
        };
        assert_eq!(
            worker_result(output(0), "offline-example").unwrap(),
            json!({"job":"offline-example"})
        );
        assert!(worker_result(output(0), "other").is_err());
        assert!(
            !worker_result(output(3), "offline-example")
                .unwrap_err()
                .contains("private")
        );
    }

    #[test]
    fn fixed_bridge_binds_exact_paths_and_click_version_without_launch() {
        let root = if cfg!(windows) {
            Path::new(r"D:\离线 示例")
        } else {
            Path::new("/离线 示例")
        };
        let paths = Paths {
            main: root.join("原项目"),
            overlap: root.join("同章"),
            work: root.join("工作"),
        };
        for revision in [None, Some("0"), Some("9007199254740993")] {
            let args = bridge_args(root, &root.join("fixture"), &paths, 1, revision).unwrap();
            let parameter = |name: &str| {
                args.windows(2)
                    .find(|pair| pair[0] == name)
                    .and_then(|pair| pair[1].to_str())
            };
            assert_eq!(parameter("-PauseRevision"), revision);
            assert_eq!(
                parameter("-DraftLive"),
                Some(if revision.is_some() { "resume" } else { "run" })
            );
            assert_eq!(parameter("-Limit"), Some("1"));
            assert_eq!(parameter("-MainProject"), paths.main.to_str());
            assert_eq!(parameter("-OverlapProject"), paths.overlap.to_str());
            assert_eq!(parameter("-Work"), paths.work.to_str());
            assert!(parameter("-Project").is_none());
        }
        let mut view = report();
        view["pause_revision"] = json!(9007199254740993_i64);
        let visible = public_report(view, "session").unwrap();
        assert_eq!(visible["pause_revision"], "9007199254740993");
        assert!(visible["attempts"][0].get("request").is_none());
        assert!(visible["attempts"][0].get("ticket").is_none());
        assert!(identify(&visible, "other").is_err());
    }

    fn local_report() -> Value {
        let mut view = report();
        view["stage"] = json!("coordinate");
        view["blocked"] = json!(true);
        view["trial_required"] = json!(false);
        view["budget"]["request_overrun"] = json!(true);
        view["budget"]["pending_calls"] = json!(0);
        view["local_outline"] = json!({"digest": "d0"});
        view
    }

    #[test]
    fn local_pairs_are_explicit_and_parallel_fields_stay_closed() {
        assert!(matches!(
            serde_json::from_value::<Request>(json!({"study_draft": "local_pairs"})),
            Ok(Request::LocalPairs {})
        ));
        assert!(matches!(
            serde_json::from_value::<Request>(json!({"study_draft": "export", "output": "vault"})),
            Ok(Request::Export { output, parallel }) if output == "vault" && parallel.is_empty()
        ));
        assert!(matches!(
            serde_json::from_value::<Request>(
                json!({"study_draft": "verify", "output": "vault", "parallel": [29, 30, 131]})
            ),
            Ok(Request::Verify { output, parallel })
                if output == "vault" && parallel == vec![29, 30, 131]
        ));
        for command in [
            json!({"study_draft": "local_pairs", "work": "dir"}),
            json!({"study_draft": "local_pairs", "digest": "d0"}),
            json!({"study_draft": "export", "output": "vault", "parallel": "29"}),
            json!({"study_draft": "export", "output": "vault", "parallel": [-1]}),
            json!({"study_draft": "verify", "output": "vault", "parallel": [1], "extra": true}),
            json!({"study_draft": "run", "limit": 1, "parallel": [1]}),
            json!({"study_draft": "status", "parallel": []}),
        ] {
            assert!(serde_json::from_value::<Request>(command).is_err());
        }
    }

    #[test]
    fn parallel_selection_is_unique_positive_and_not_normal_export() {
        assert!(check_parallel(&[]).is_ok());
        assert!(check_parallel(&[29, 30, 131]).is_ok());
        assert!(check_parallel(&[131, 29, 30]).is_ok());
        for parallel in [
            vec![0],
            vec![455],
            vec![1, 1],
            vec![0, 2],
            vec![2, 0, 2],
            vec![1; 455],
        ] {
            assert!(check_parallel(&parallel).is_err(), "{parallel:?}");
        }
        assert!(check_selection(&report(), &[]).is_ok());
        assert!(check_selection(&report(), &[29]).is_err());
        assert!(check_selection(&local_report(), &[]).is_ok());
        assert!(check_selection(&local_report(), &[29]).is_ok());
    }

    #[test]
    fn local_pairs_only_allow_the_authenticated_stopped_checkpoint() {
        let view = local_report();
        assert_eq!(local_digest(&view), Some("d0"));
        assert!(local_stopped(&view));
        assert!(clean_checkpoint(&view));
        let normal = report();
        assert_eq!(local_digest(&normal), None);
        assert!(!local_stopped(&normal));
        for field in ["unsealed_response", "recheck_required", "trial_required"] {
            let mut view = local_report();
            view[field] = json!(true);
            assert!(!clean_checkpoint(&view), "{field}");
        }
        let mut view = local_report();
        view["budget"]["pending_calls"] = json!(1);
        assert!(!local_stopped(&view));
        let mut view = local_report();
        view["local_outline_invalid"] = json!(true);
        assert!(!local_stopped(&view));
        let mut view = local_report();
        view["stage"] = json!("ready");
        assert!(!local_stopped(&view));
        let mut view = local_report();
        view["blocked"] = json!(false);
        assert!(!local_stopped(&view));
        let mut view = local_report();
        view["budget"]["request_overrun"] = json!(false);
        assert!(!local_stopped(&view));
        let mut view = local_report();
        view["local_outline"] = Value::Null;
        assert_eq!(local_digest(&view), None);
        let mut view = local_report();
        view["local_outline"]["digest"] = json!("");
        assert_eq!(local_digest(&view), None);
        let changed = local_report();
        let mut other = local_report();
        other["local_outline"]["digest"] = json!("d1");
        assert_ne!(fingerprint(&changed), fingerprint(&other));
    }

    #[test]
    fn pair_report_binds_job_and_outline_digest() {
        let pairs = json!({"job": "offline-example", "digest": "d0", "pairs": []});
        assert!(bind_pair_report(&pairs, "offline-example", "d0").is_ok());
        assert!(bind_pair_report(&pairs, "other", "d0").is_err());
        assert!(bind_pair_report(&pairs, "offline-example", "d1").is_err());
        assert!(
            bind_pair_report(&json!({"job": "offline-example"}), "offline-example", "d0").is_err()
        );
    }
}
