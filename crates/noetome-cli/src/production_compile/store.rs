//! Project-owned production IR and incremental task persistence.
use super::{error, model::*};
use crate::{
    compile_identity::{Identity, identity, sqlite_identity, sqlite_sidecars},
    corpus, domain,
    production_budget::{BudgetAttemptState, BudgetAuthority, BudgetStatus},
    project::{self, ProjectError},
    text::sha256,
};
use rusqlite::{
    Connection, OpenFlags, OptionalExtension, Transaction, TransactionBehavior, params,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

const APP: i64 = 0x4e504952;
const ATTEMPTS: &str = "CREATE TABLE attempts(request_id TEXT PRIMARY KEY,run_id TEXT NOT NULL,unit_id TEXT NOT NULL,attempt_no INTEGER NOT NULL CHECK(attempt_no BETWEEN 1 AND 4294967295),state TEXT NOT NULL,directory TEXT NOT NULL,request_sha256 TEXT NOT NULL,response_sha256 TEXT,receipt_sha256 TEXT,directory_identity TEXT NOT NULL,FOREIGN KEY(run_id,unit_id) REFERENCES units(run_id,unit_id),UNIQUE(run_id,unit_id,attempt_no));";
const DISPOSITION_PINS: &str = "ALTER TABLE attempts ADD COLUMN disposition_count INTEGER;
    ALTER TABLE attempts ADD COLUMN disposition_rejected INTEGER;
    ALTER TABLE attempts ADD COLUMN disposition_sha256 TEXT;";
fn retryable(config: &CompileConfig) -> &'static str {
    if config.metered() {
        "units.run_id=?1 AND units.status='failed'"
    } else {
        "units.run_id=?1 AND units.status='failed' AND
        (SELECT count(*) FROM attempts a WHERE a.run_id=units.run_id AND a.unit_id=units.unit_id AND a.state!='no_request')<2"
    }
}
const SCHEMA: &str = "
CREATE TABLE metadata(singleton INTEGER PRIMARY KEY CHECK(singleton=1),schema_version INTEGER NOT NULL CHECK(schema_version=1),project_id TEXT NOT NULL);
CREATE TABLE runs(run_id TEXT PRIMARY KEY,config_json TEXT NOT NULL,config_sha256 TEXT NOT NULL,status TEXT NOT NULL,stage TEXT NOT NULL,created_at TEXT NOT NULL,ir_revision INTEGER NOT NULL DEFAULT 0,pause_requested INTEGER NOT NULL DEFAULT 0,cancel_requested INTEGER NOT NULL DEFAULT 0,error_code TEXT,error_message TEXT,directory_identity TEXT NOT NULL);
CREATE TABLE sources(run_id TEXT NOT NULL REFERENCES runs(run_id),source_id TEXT NOT NULL,ordinal INTEGER NOT NULL,scope_json TEXT NOT NULL,scope_sha256 TEXT NOT NULL,prepared_pages INTEGER NOT NULL DEFAULT 0,PRIMARY KEY(run_id,source_id),UNIQUE(run_id,ordinal));
CREATE TABLE pages(run_id TEXT NOT NULL,source_id TEXT NOT NULL,page_number INTEGER NOT NULL,page_sha256 TEXT NOT NULL,status TEXT NOT NULL,units_json TEXT NOT NULL,issues_json TEXT NOT NULL,PRIMARY KEY(run_id,source_id,page_number),FOREIGN KEY(run_id,source_id) REFERENCES sources(run_id,source_id));
CREATE TABLE units(run_id TEXT NOT NULL,unit_id TEXT NOT NULL,source_id TEXT NOT NULL,page_number INTEGER NOT NULL,ordinal INTEGER NOT NULL,unit_json TEXT NOT NULL,unit_sha256 TEXT NOT NULL,status TEXT NOT NULL DEFAULT 'pending',PRIMARY KEY(run_id,unit_id),FOREIGN KEY(run_id,source_id,page_number) REFERENCES pages(run_id,source_id,page_number),UNIQUE(run_id,source_id,page_number,ordinal));
CREATE TABLE batches(request_id TEXT PRIMARY KEY REFERENCES attempts(request_id),run_id TEXT NOT NULL,unit_id TEXT NOT NULL,batch_sha256 TEXT NOT NULL,ir_revision INTEGER NOT NULL);
CREATE TABLE concepts(run_id TEXT NOT NULL,concept_id TEXT NOT NULL,request_id TEXT NOT NULL REFERENCES attempts(request_id),local_id TEXT NOT NULL,name TEXT NOT NULL,json TEXT NOT NULL,sha256 TEXT NOT NULL,PRIMARY KEY(run_id,concept_id),UNIQUE(request_id,local_id));
CREATE TABLE atoms(run_id TEXT NOT NULL,atom_id TEXT NOT NULL,request_id TEXT NOT NULL REFERENCES attempts(request_id),local_id TEXT NOT NULL,json TEXT NOT NULL,sha256 TEXT NOT NULL,measurement_json TEXT NOT NULL,measurement_sha256 TEXT NOT NULL,PRIMARY KEY(run_id,atom_id),UNIQUE(request_id,local_id));
CREATE TABLE atom_concepts(run_id TEXT NOT NULL,atom_id TEXT NOT NULL,concept_id TEXT NOT NULL,PRIMARY KEY(run_id,atom_id,concept_id),FOREIGN KEY(run_id,atom_id) REFERENCES atoms(run_id,atom_id),FOREIGN KEY(run_id,concept_id) REFERENCES concepts(run_id,concept_id));
CREATE TABLE evidence(run_id TEXT NOT NULL,evidence_id TEXT NOT NULL,request_id TEXT NOT NULL REFERENCES attempts(request_id),local_id TEXT NOT NULL,json TEXT NOT NULL,sha256 TEXT NOT NULL,PRIMARY KEY(run_id,evidence_id),UNIQUE(request_id,local_id));
CREATE TABLE issues(issue_id TEXT PRIMARY KEY,run_id TEXT NOT NULL REFERENCES runs(run_id),scope TEXT NOT NULL,code TEXT NOT NULL,json TEXT NOT NULL,sha256 TEXT NOT NULL,UNIQUE(run_id,scope,code));
CREATE INDEX units_schedule ON units(run_id,status,source_id,page_number,ordinal);
CREATE INDEX attempts_recovery ON attempts(run_id,state);
CREATE INDEX concepts_name ON concepts(run_id,name,concept_id);
";

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Owner {
    schema_version: u32,
    producer: String,
    project_id: String,
    project: Identity,
    root: Identity,
    database: Identity,
}

pub(super) struct Store {
    pub(super) root: PathBuf,
    project: PathBuf,
    project_id: String,
    connection: Connection,
    owner: Owner,
    _database_guard: Option<File>,
    _directory_guards: Vec<File>,
}

pub(super) enum FailureEvidence<'a> {
    Dispositions(&'a Attempt, &'a [Option<Value>]),
    UnknownUsage(&'a Attempt, Option<&'a str>),
}

fn db(e: rusqlite::Error) -> ProjectError {
    error("COMPILE_DATABASE", e.to_string())
}
fn table_exists(connection: &Connection, name: &str) -> Result<bool, ProjectError> {
    connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name=?1)",
            [name],
            |row| row.get(0),
        )
        .map_err(db)
}
fn has_disposition_pins(connection: &Connection) -> Result<bool, ProjectError> {
    connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('attempts') WHERE name='disposition_count')",
        [], |row| row.get(0),
    ).map_err(db)
}
fn widen_legacy_attempt_numbers(tx: &Transaction<'_>) -> Result<(), ProjectError> {
    let legacy: bool = tx.query_row(
        "SELECT instr(sql,'CHECK(attempt_no BETWEEN 1 AND 2)')>0 FROM sqlite_schema WHERE type='table' AND name='attempts'",
        [], |row| row.get(0),
    ).map_err(db)?;
    if !legacy {
        return Ok(());
    }
    let custom: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE tbl_name='attempts' AND type IN ('trigger','index') AND sql IS NOT NULL AND name!='attempts_recovery')",
        [], |row| row.get(0),
    ).map_err(db)?;
    if custom {
        return Err(invalid("旧请求表含未知触发器或索引，不自动迁移。"));
    }
    tx.execute_batch("PRAGMA defer_foreign_keys=ON;")
        .map_err(db)?;
    tx.execute_batch(&ATTEMPTS.replace("TABLE attempts", "TABLE widened_attempts"))
        .map_err(db)?;
    if has_disposition_pins(tx)? {
        tx.execute_batch(&DISPOSITION_PINS.replace("TABLE attempts", "TABLE widened_attempts"))
            .map_err(db)?;
    }
    tx.execute_batch(
        "INSERT INTO widened_attempts SELECT * FROM attempts ORDER BY rowid;
         DROP TABLE attempts;
         ALTER TABLE widened_attempts RENAME TO attempts;
         CREATE INDEX attempts_recovery ON attempts(run_id,state);",
    )
    .map_err(db)?;
    if tx
        .prepare("PRAGMA foreign_key_check")
        .map_err(db)?
        .exists([])
        .map_err(db)?
    {
        return Err(invalid("旧请求表迁移后的外键检查失败。"));
    }
    tx.execute_batch("PRAGMA defer_foreign_keys=OFF;")
        .map_err(db)
}
// A per-request overrun is terminal even when the shared ledger still
// has funds. Test under the same transaction that would clear the error.
fn ensure_resumable(
    tx: &rusqlite::Connection,
    run_id: &str,
    cancelled_message: &str,
) -> Result<(), ProjectError> {
    let (cancelled, overrun): (bool, bool) = tx.query_row(
        "SELECT cancel_requested!=0, COALESCE(error_code='COMPILE_BUDGET_STOP',0) OR status='budget_stop' FROM runs WHERE run_id=?1",
        [run_id], |row| Ok((row.get(0)?, row.get(1)?))
    ).map_err(db)?;
    if cancelled {
        return Err(error("COMPILE_CANCELLED", cancelled_message));
    }
    if overrun {
        return Err(error(
            "COMPILE_BUDGET_STOP",
            "本次任务已触发用量上限，保留已保存的结果，不能继续或重试。",
        ));
    }
    Ok(())
}

fn pause_revision(connection: &Connection, run_id: &str) -> Result<u32, ProjectError> {
    if !table_exists(connection, "pause_revisions")? {
        return Ok(0);
    }
    connection
        .query_row(
            "SELECT coalesce((SELECT revision FROM pause_revisions WHERE run_id=?1),0)",
            [run_id],
            |row| row.get(0),
        )
        .map_err(db)
}
fn budget_version(
    connection: &Connection,
    run_id: &str,
    authority: &mut BudgetAuthority,
) -> Result<(String, bool), ProjectError> {
    version_for_attempts(connection, run_id, |attempt| {
        super::recovery_record(run_id, attempt, authority)
    })
}

fn version_for_attempts(
    connection: &Connection,
    run_id: &str,
    mut recovery: impl FnMut(&Attempt) -> Result<(Option<super::BudgetAttempt>, bool), ProjectError>,
) -> Result<(String, bool), ProjectError> {
    let progress: (i64,i64,i64) = connection.query_row(
        "SELECT ir_revision, (SELECT count(*) FROM pages WHERE run_id=?1),
         (SELECT count(*) FROM units WHERE run_id=?1 AND status='failed') FROM runs WHERE run_id=?1",
        [run_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    ).map_err(db)?;
    let mut hash = Sha256::new();
    let mut recoverable = false;
    hash.update(encoded(&(2, run_id, progress))?);
    let mut query = connection.prepare(
        "SELECT request_id,unit_id,attempt_no,state,directory,request_sha256,response_sha256,receipt_sha256
         FROM attempts WHERE run_id=?1 ORDER BY request_id",
    ).map_err(db)?;
    for row in query.query_map([run_id], read_attempt).map_err(db)? {
        let attempt = row.map_err(db)?;
        let (pending, matches) = recovery(&attempt)?;
        recoverable |= matches;
        hash.update(encoded(&(
            attempt.request_id,
            attempt.unit_id,
            attempt.attempt_no,
            attempt.state,
            attempt.request_sha256,
            attempt.response_sha256,
            attempt.receipt_sha256,
            pending,
        ))?);
    }
    Ok((format!("{:x}", hash.finalize()), recoverable))
}

#[derive(Default)]
pub(super) struct ExportBudget {
    pub version: String,
    pub saved: Value,
    pub recoverable: bool,
}

fn frozen_budget(
    connection: &Connection,
    run_id: &str,
    version: &str,
    current: &BudgetStatus,
) -> Result<Value, ProjectError> {
    let (raw, digest): (String, String) = connection
        .query_row(
            "SELECT json,sha256 FROM export_budget_versions JOIN export_budget_pins USING(run_id,version,sha256)
             WHERE run_id=?1 AND version=?2",
            params![run_id, version],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(db)?
        .ok_or_else(|| invalid("导出预算版本或固定摘要缺失、不一致。"))?;
    let saved: Value = pinned(&raw, &digest)?;
    let budget: BudgetStatus = serde_json::from_value(saved["budget"].clone())
        .map_err(|_| invalid("导出预算快照格式错误。"))?;
    if saved["schema_version"] != 2
        || saved["run_id"] != run_id
        || saved["version"] != version
        || budget.authority_id != current.authority_id
        || budget.baseline_sha256 != current.baseline_sha256
        || budget.approved_total_tokens != current.approved_total_tokens
    {
        return Err(invalid("导出预算快照与运行、进度或权威账本不符。"));
    }
    Ok(saved["budget"].clone())
}

fn initialize_failure_run(tx: &Transaction<'_>, run_id: &str) -> Result<bool, ProjectError> {
    tx.execute_batch("CREATE TABLE IF NOT EXISTS unit_failure_runs(run_id TEXT PRIMARY KEY REFERENCES runs(run_id))")
        .map_err(db)?;
    tx.execute(
        "INSERT INTO unit_failure_runs(run_id) VALUES(?1) ON CONFLICT(run_id) DO NOTHING",
        [run_id],
    )
    .map(|inserted| inserted == 1)
    .map_err(db)
}
fn uncertain_history() -> ProjectError {
    error(
        "COMPILE_FAILURE_HISTORY",
        "无法核实旧运行的连续失败记录，已停止新请求；检查后显式重试。",
    )
}
fn zero_send_pins(attempt: &Attempt) -> bool {
    attempt.receipt_sha256.is_some() == attempt.response_sha256.is_some()
        && attempt
            .response_sha256
            .as_ref()
            .is_none_or(|digest| digest == &sha256(b""))
}
fn legacy_failure_sent(
    budget: &mut BudgetAuthority,
    run_id: &str,
    attempt: &Attempt,
) -> Result<bool, ProjectError> {
    let record = budget
        .attempt(&super::key(run_id, attempt))?
        .filter(|entry| entry.request.request_sha256 == attempt.request_sha256)
        .ok_or_else(uncertain_history)?;
    let pin = attempt.receipt_sha256.as_ref();
    match (record.state, record.settlement) {
        (BudgetAttemptState::Sent, None) if pin.is_none() && attempt.response_sha256.is_none() => {
            Ok(true)
        }
        (BudgetAttemptState::Known | BudgetAttemptState::Unknown, Some(receipt))
            if receipt.network_attempts == 1
                && pin == Some(&receipt.receipt_sha256)
                && attempt.response_sha256.is_some() =>
        {
            Ok(true)
        }
        (BudgetAttemptState::NotSent, Some(receipt))
            if receipt.network_attempts == 0
                && zero_send_pins(attempt)
                && pin.is_none_or(|saved| saved == &receipt.receipt_sha256) =>
        {
            Ok(false)
        }
        _ => Err(uncertain_history()),
    }
}
fn record_failure(tx: &Transaction<'_>, run_id: &str, unit_id: &str) -> Result<(), ProjectError> {
    tx.execute_batch("CREATE TABLE IF NOT EXISTS unit_failures(run_id TEXT NOT NULL,unit_id TEXT NOT NULL,PRIMARY KEY(run_id,unit_id),FOREIGN KEY(run_id,unit_id) REFERENCES units(run_id,unit_id))").map_err(db)?;
    tx.execute(
        "INSERT OR IGNORE INTO unit_failures VALUES(?1,?2)",
        params![run_id, unit_id],
    )
    .map_err(db)?;
    Ok(())
}
fn clear_failures(tx: &Transaction<'_>, run_id: &str) -> Result<(), ProjectError> {
    if table_exists(tx, "unit_failures")? {
        tx.execute("DELETE FROM unit_failures WHERE run_id=?1", [run_id])
            .map_err(db)?;
    }
    Ok(())
}
fn invalid(message: impl Into<String>) -> ProjectError {
    error("COMPILE_INTEGRITY", message)
}
fn encoded<T: Serialize + ?Sized>(value: &T) -> Result<String, ProjectError> {
    serde_json::to_string(value).map_err(|e| invalid(e.to_string()))
}
fn decode<T: serde::de::DeserializeOwned>(value: &str) -> Result<T, ProjectError> {
    serde_json::from_str(value).map_err(|e| invalid(e.to_string()))
}
fn pinned<T: serde::de::DeserializeOwned>(raw: &str, sha: &str) -> Result<T, ProjectError> {
    if sha256(raw.as_bytes()) != sha {
        return Err(invalid("保存输入的原字节摘要不匹配。"));
    }
    decode(raw)
}
fn integer(value: u64) -> Result<i64, ProjectError> {
    i64::try_from(value).map_err(|_| invalid("计数超过SQLite整数范围。"))
}
fn uuid(id: &str) -> Result<(), ProjectError> {
    if Uuid::parse_str(id)
        .is_ok_and(|v| v.to_string() == id && v.get_version() == Some(uuid::Version::Random))
    {
        Ok(())
    } else {
        Err(invalid("应用身份必须为规范UUID v4。"))
    }
}
fn now() -> Result<String, ProjectError> {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .map_err(|e| invalid(e.to_string()))
}
pub(super) fn guarded(path: &Path, create: bool, directory: bool) -> Result<File, ProjectError> {
    project::check_components(path)?;
    if !create {
        let metadata = fs::symlink_metadata(path).map_err(|e| ProjectError::io(path, e))?;
        if project::is_link(&metadata)
            || metadata.is_dir() != directory
            || !(metadata.is_file() || metadata.is_dir())
        {
            return Err(ProjectError::unsafe_path(path));
        }
    }
    let mut options = OpenOptions::new();
    options.read(true);
    if !directory {
        options.write(true).create_new(create);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(3).custom_flags(0x02200000);
    }
    let file = options.open(path).map_err(|e| ProjectError::io(path, e))?;
    let opened_metadata = file.metadata().map_err(|e| ProjectError::io(path, e))?;
    if project::is_link(&opened_metadata)
        || opened_metadata.is_dir() != directory
        || !(opened_metadata.is_file() || opened_metadata.is_dir())
    {
        return Err(ProjectError::unsafe_path(path));
    }
    let current = same_file::Handle::from_path(path).map_err(|e| ProjectError::io(path, e))?;
    let opened =
        same_file::Handle::from_file(file.try_clone().map_err(|e| ProjectError::io(path, e))?)
            .map_err(|e| ProjectError::io(path, e))?;
    if current != opened {
        return Err(invalid("拥有文件在打开期间被替换。"));
    }
    identity(path)?;
    Ok(file)
}

pub(super) struct ReadSnapshot<'a> {
    store: &'a Store,
    transaction: Option<Transaction<'a>>,
    verified_pages: RefCell<BTreeSet<String>>,
    verified_dispositions: RefCell<BTreeSet<String>>,
    verified_originals: RefCell<BTreeSet<String>>,
}
impl ReadSnapshot<'_> {
    fn connection(&self) -> &Connection {
        &**self
            .transaction
            .as_ref()
            .expect("read snapshot transaction remains open")
    }
    pub(super) fn summary(&self, run_id: &str) -> Result<RunSummary, ProjectError> {
        self.store.summary_in(self, run_id, false)
    }
    /// Summary for a caller that already owns the run lease. A persisted
    /// `running` status is stale in that case: the lease proves no live
    /// compiler owns the worker lock, so report it as interrupted instead of
    /// probing the same lock again (which the lease itself would block).
    pub(super) fn summary_with_lease(&self, run_id: &str) -> Result<RunSummary, ProjectError> {
        self.store.summary_in(self, run_id, true)
    }
    // A study sample can only use terminal attempts. Reproduce the existing
    // version without opening the external ledger or pinning a new export.
    pub(super) fn settled_version(&self, run_id: &str) -> Result<String, ProjectError> {
        version_for_attempts(self.connection(), run_id, |attempt| {
            match attempt.state.as_str() {
                "accepted" | "failed" | "no_request" => Ok((None, false)),
                _ => Err(invalid("存在尚未结束的尝试，不能冻结学习样章。")),
            }
        })
        .map(|(version, _)| version)
    }
    pub(super) fn export_budget(&self, run_id: &str) -> Result<ExportBudget, ProjectError> {
        let mut authority = BudgetAuthority::open(&self.config(run_id)?.usage_ledger)?;
        let (version, recoverable) = budget_version(self.connection(), run_id, &mut authority)?;
        let saved = frozen_budget(self.connection(), run_id, &version, &authority.status()?)?;
        Ok(ExportBudget {
            version,
            saved,
            recoverable,
        })
    }
    fn verify_page_states(&self, run_id: &str) -> Result<(), ProjectError> {
        if !self.verified_pages.borrow().contains(run_id) {
            self.store.verify_page_states(self.connection(), run_id)?;
            self.verified_pages.borrow_mut().insert(run_id.to_owned());
        }
        Ok(())
    }
    pub(super) fn verify_dispositions(&self, run_id: &str) -> Result<(), ProjectError> {
        if self.verified_originals.borrow().contains(run_id) {
            return Ok(());
        }
        self.verify_disposition_records(run_id)?;
        let connection = self.connection();
        if has_disposition_pins(connection)? {
            let mut query = connection.prepare(
                "SELECT request_id,unit_id,attempt_no,state,directory,request_sha256,response_sha256,receipt_sha256
                 FROM attempts WHERE run_id=?1 AND disposition_count IS NOT NULL",
            ).map_err(db)?;
            for row in query.query_map([run_id], read_attempt).map_err(db)? {
                let attempt = row.map_err(db)?;
                let directory = self.store.attempt_directory(run_id, &attempt)?;
                let receipt = super::read_attempt_artifacts(&directory, &attempt)?.receipt;
                if attempt.response_sha256.is_none()
                    || attempt.receipt_sha256.is_none()
                    || receipt.network_attempts != 1
                    || receipt.status != Some(200)
                    || !receipt.complete
                    || receipt.failure_code.is_some()
                {
                    return Err(invalid("候选处置缺少封存的成功传输回执。"));
                }
            }
        }
        self.verified_originals
            .borrow_mut()
            .insert(run_id.to_owned());
        Ok(())
    }
    fn verify_disposition_records(&self, run_id: &str) -> Result<(), ProjectError> {
        if self.verified_dispositions.borrow().contains(run_id) {
            return Ok(());
        }
        let connection = self.connection();
        let (expected, _) = self.store.disposition_counts(connection, run_id)?;
        let mut partial = self.store.count_in(
            connection,
            "SELECT count(*) FROM issues WHERE run_id=?1 AND scope GLOB 'request:*' AND code='COMPILE_PARTIAL_REJECTION'",
            run_id,
        )?;
        if expected == 0 {
            if partial != 0 {
                return Err(invalid("部分拒绝缺少对应的候选处置。"));
            }
            self.verified_dispositions
                .borrow_mut()
                .insert(run_id.to_owned());
            return Ok(());
        }
        let sources = self.store.sources_in(connection, run_id)?;
        let by_source: BTreeMap<_, _> = sources
            .iter()
            .map(|source| (source.source_id.as_str(), source))
            .collect();
        let mut failures = connection
            .prepare(
                "SELECT issue_id,scope,code,json,sha256 FROM issues
                 WHERE run_id=?1 AND scope IN ('unit:'||?2,'request:'||?3)",
            )
            .map_err(db)?;
        let mut groups = connection
            .prepare(
                "SELECT a.request_id,a.unit_id,a.attempt_no,a.request_sha256,a.response_sha256,a.state,
                    a.disposition_count,a.disposition_rejected,a.disposition_sha256,
                    u.source_id,u.page_number,p.page_sha256,i.issue_id,i.json,i.sha256,
                    b.request_id IS NOT NULL AND u.status='confirmed'
             FROM attempts a JOIN units u ON u.run_id=a.run_id AND u.unit_id=a.unit_id
             JOIN pages p ON p.run_id=u.run_id AND p.source_id=u.source_id AND p.page_number=u.page_number
             LEFT JOIN batches b ON b.request_id=a.request_id AND b.run_id=a.run_id AND b.unit_id=a.unit_id
             LEFT JOIN issues i ON i.run_id=a.run_id AND i.scope='request:'||a.request_id AND i.code='COMPILE_PARTIAL_REJECTION'
             WHERE a.run_id=?1 AND a.disposition_count IS NOT NULL ORDER BY a.request_id",
            )
            .map_err(db)?;
        let mut items = connection
            .prepare(
                "SELECT d.ordinal,d.atom_id,d.json,d.sha256,d.request_id,
                        ir.local_id,ir.json,ir.sha256,ir.measurement_json,ir.measurement_sha256
                 FROM dispositions d LEFT JOIN atoms ir
                   ON ir.run_id=d.run_id AND ir.atom_id=d.atom_id AND ir.request_id=d.request_id
                 WHERE d.run_id=?1 ORDER BY d.request_id,d.ordinal",
            )
            .map_err(db)?;
        let mut groups = groups.query([run_id]).map_err(db)?;
        let mut rows = items.query([run_id]).map_err(db)?;
        while let Some(group) = groups.next().map_err(db)? {
            let request: String = group.get(0).map_err(db)?;
            let count: u32 = group.get(6).map_err(db)?;
            let rejected: u32 = group.get(7).map_err(db)?;
            let unit_id: String = group.get(1).map_err(db)?;
            let failure = if rejected == count {
                Some(rejected_request_code(
                    &mut failures,
                    run_id,
                    &unit_id,
                    &request,
                )?)
            } else {
                None
            };
            let mut failure_seen = failure.is_none();
            let source_id: String = group.get(9).map_err(db)?;
            let page_number: u32 = group.get(10).map_err(db)?;
            let source = by_source
                .get(source_id.as_str())
                .filter(|source| source.contains_page(page_number))
                .ok_or_else(|| invalid("候选处置不在固定来源页范围内。"))?;
            if rejected < count && !group.get::<_, bool>(15).map_err(db)? {
                return Err(invalid("接受处置未绑定本次请求和已确认单元的批次。"));
            }
            let mut digests = String::new();
            let mut first = Value::Null;
            let mut accepted = 0u32;
            let mut rejected_ordinals = Vec::new();
            for ordinal in 1..=count {
                let row = rows
                    .next()
                    .map_err(db)?
                    .ok_or_else(|| invalid("候选处置组缺行。"))?;
                let atom: Option<String> = row.get(1).map_err(db)?;
                let digest: String = row.get(3).map_err(db)?;
                let item: Value = pinned(&row.get::<_, String>(2).map_err(db)?, &digest)?;
                if row.get::<_, u32>(0).map_err(db)? != ordinal
                    || row.get::<_, String>(4).map_err(db)? != request
                    || item["run_id"] != run_id
                    || item["request_id"] != request
                    || item["unit_id"] != unit_id
                    || item["attempt_no"] != group.get::<_, u32>(2).map_err(db)?
                    || item["request_sha256"] != group.get::<_, String>(3).map_err(db)?
                    || item["response_sha256"] != group.get::<_, String>(4).map_err(db)?
                    || item["source_id"] != source_id
                    || item["source_sha256"] != source.source_sha256
                    || item["page_number"] != page_number
                    || item["page_sha256"] != group.get::<_, String>(11).map_err(db)?
                    || !disposition_evidence_matches(&item, failure.as_deref())
                    || item["disposition"]
                        != if atom.is_some() {
                            "accepted"
                        } else {
                            "rejected"
                        }
                    || item["atom_id"] != json!(atom)
                    || item["original_ordinal"] != ordinal
                    || item["original_count"] != count
                {
                    return Err(invalid("候选处置与请求封存记录不一致。"));
                }
                if let Some(atom_id) = atom {
                    accepted += 1;
                    let local_id = format!("compact-atom-{accepted}");
                    if item["local_id"] != local_id
                        || row.get::<_, Option<String>>(5).map_err(db)? != Some(local_id)
                    {
                        return Err(invalid("接受处置与实际原子的请求或本地身份不一致。"));
                    }
                    let saved: Value = pinned(
                        &row.get::<_, String>(6).map_err(db)?,
                        &row.get::<_, String>(7).map_err(db)?,
                    )?;
                    if saved["atom_id"] != atom_id {
                        return Err(invalid("接受处置与保存的原子身份不一致。"));
                    }
                    pinned::<Value>(
                        &row.get::<_, String>(8).map_err(db)?,
                        &row.get::<_, String>(9).map_err(db)?,
                    )?;
                } else {
                    if !item["local_id"].is_null() {
                        return Err(invalid("拒绝处置不能携带接受身份。"));
                    }
                    failure_seen |= failure
                        .as_deref()
                        .is_some_and(|code| item["rejection"]["code"] == code);
                    rejected_ordinals.push(ordinal);
                }
                if ordinal == 1 {
                    first = item;
                }
                digests.push_str(&digest);
            }
            if count == 0
                || !failure_seen
                || rejected_ordinals.len() != rejected as usize
                || group.get::<_, String>(5).map_err(db)?
                    != if rejected == count {
                        "failed"
                    } else {
                        "accepted"
                    }
                || sha256(digests.as_bytes()) != group.get::<_, String>(8).map_err(db)?
            {
                return Err(invalid("候选处置组分母、拒绝数或摘要与封存请求不一致。"));
            }
            if rejected > 0 && rejected < count {
                let id: Option<String> = group.get(12).map_err(db)?;
                let id = id.ok_or_else(|| invalid("部分拒绝缺少请求问题记录。"))?;
                let issue: Value = pinned(
                    &group.get::<_, String>(13).map_err(db)?,
                    &group.get::<_, String>(14).map_err(db)?,
                )?;
                if issue["issue_id"] != id
                    || !partial_rejection_matches(&issue, &first, &rejected_ordinals)
                {
                    return Err(invalid("部分拒绝问题与封存处置不一致。"));
                }
                partial = partial
                    .checked_sub(1)
                    .ok_or_else(|| invalid("部分拒绝问题缺失。"))?;
            }
        }
        if partial != 0 || rows.next().map_err(db)?.is_some() {
            return Err(invalid("部分拒绝问题或候选处置未绑定封存请求。"));
        }
        self.verified_dispositions
            .borrow_mut()
            .insert(run_id.to_owned());
        Ok(())
    }
    pub(super) fn config(&self, run_id: &str) -> Result<CompileConfig, ProjectError> {
        self.store.config_in(self.connection(), run_id)
    }
    pub(super) fn evidence(&self, run_id: &str, id: &str) -> Result<Value, ProjectError> {
        self.store.evidence_in(self.connection(), run_id, id)
    }
    pub(super) fn query(
        &self,
        run_id: &str,
        kind: &str,
        offset: u64,
        limit: u32,
        search: &str,
    ) -> Result<Value, ProjectError> {
        self.store
            .query_in(self, run_id, kind, offset, limit, search)
    }
    /// Concept links are stored separately from the atom JSON. The exporter
    /// must prove the two agree rather than trusting either copy alone.
    pub(super) fn atom_concept_links(
        &self,
        run_id: &str,
    ) -> Result<BTreeMap<String, BTreeSet<String>>, ProjectError> {
        self.store.run_directory_in(self.connection(), run_id)?;
        let mut statement = self
            .connection()
            .prepare("SELECT atom_id,concept_id FROM atom_concepts WHERE run_id=?1 ORDER BY atom_id,concept_id")
            .map_err(db)?;
        let mut links = BTreeMap::<String, BTreeSet<String>>::new();
        for row in statement
            .query_map(params![run_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(db)?
        {
            let (atom_id, concept_id) = row.map_err(db)?;
            links.entry(atom_id).or_default().insert(concept_id);
        }
        Ok(links)
    }
}
impl Drop for ReadSnapshot<'_> {
    fn drop(&mut self) {
        if let Some(transaction) = self.transaction.take() {
            let _ = transaction.rollback();
        }
    }
}

impl Store {
    pub(super) fn open(project: &Path) -> Result<Option<Self>, ProjectError> {
        Self::open_inner(project, false)
    }
    pub(super) fn create(project: &Path) -> Result<Self, ProjectError> {
        Self::open_inner(project, true)?.ok_or_else(|| invalid("编译库创建失败。"))
    }
    fn open_inner(project_path: &Path, create: bool) -> Result<Option<Self>, ProjectError> {
        let info = project::inspect(project_path)?;
        let project = project::check_components(project_path)?
            .canonicalize()
            .map_err(|e| ProjectError::io(project_path, e))?;
        crate::extraction_preview::ensure_outside_vault(&project)?;
        let root = project.join(".noetome-compile");
        project::check_components(&root)?;
        let mut created = false;
        if !root.exists() {
            if !create {
                return Ok(None);
            }
            match fs::create_dir(&root) {
                Ok(()) => created = true,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(e) => return Err(ProjectError::io(&root, e)),
            }
        }
        let dirs = vec![
            guarded(&project, false, true)?,
            guarded(&root, false, true)?,
        ];
        let lock_path = root.join("initialize.lock");
        let lock = if lock_path.exists() {
            guarded(&lock_path, false, false)?
        } else if created {
            guarded(&lock_path, true, false)?
        } else {
            return Err(invalid("既有编译目录缺初始化所有权，未接管。"));
        };
        lock.lock().map_err(|e| ProjectError::io(&lock_path, e))?;
        let database = root.join("compile.sqlite");
        let owner_path = root.join("owner.json");
        let database_guard;
        let owner;
        if created {
            let initial_database = guarded(&database, true, false)?;
            owner = Owner {
                schema_version: 1,
                producer: "production_compile".into(),
                project_id: info.project_id.clone(),
                project: identity(&project)?,
                root: identity(&root)?,
                database: sqlite_identity(&database)?,
            };
            let mut marker = guarded(&owner_path, true, false)?;
            marker
                .write_all(encoded(&owner)?.as_bytes())
                .map_err(|e| ProjectError::io(&owner_path, e))?;
            marker
                .sync_all()
                .map_err(|e| ProjectError::io(&owner_path, e))?;
            #[cfg(windows)]
            {
                database_guard = Some(initial_database);
            }
            #[cfg(not(windows))]
            {
                drop(initial_database);
                database_guard = None;
            }
        } else {
            project::checked_file(&owner_path)?;
            identity(&owner_path)?;
            let guard = project::read_guard(&owner_path)?;
            if guard
                .metadata()
                .map_err(|e| ProjectError::io(&owner_path, e))?
                .len()
                > 16384
            {
                return Err(invalid("所有权标记过大。"));
            }
            owner = decode(
                &fs::read_to_string(&owner_path).map_err(|e| ProjectError::io(&owner_path, e))?,
            )?;
            #[cfg(windows)]
            {
                database_guard = Some(guarded(&database, false, false)?);
            }
            #[cfg(not(windows))]
            {
                database_guard = None;
            }
            if owner.schema_version != 1
                || owner.producer != "production_compile"
                || owner.project_id != info.project_id
                || owner.project != identity(&project)?
                || owner.root != identity(&root)?
                || owner.database != sqlite_identity(&database)?
            {
                return Err(invalid("编译库的项目、目录或数据库持久身份不匹配。"));
            }
        }
        sqlite_sidecars(&database)?;
        let connection = Connection::open_with_flags(&database, OpenFlags::SQLITE_OPEN_READ_WRITE)
            .map_err(db)?;
        connection
            .busy_timeout(Duration::from_secs(5))
            .map_err(db)?;
        if created {
            let tx = connection.unchecked_transaction().map_err(db)?;
            tx.execute_batch(ATTEMPTS).map_err(db)?;
            tx.execute_batch(SCHEMA).map_err(db)?;
            tx.execute("INSERT INTO metadata VALUES(1,1,?1)", [&info.project_id])
                .map_err(db)?;
            tx.execute_batch(&format!(
                "PRAGMA application_id={APP}; PRAGMA user_version=1;"
            ))
            .map_err(db)?;
            tx.commit().map_err(db)?;
            fs::create_dir(root.join("runs")).map_err(|e| ProjectError::io(&root, e))?;
        }
        let metadata: (i64, String) = connection
            .query_row(
                "SELECT schema_version,project_id FROM metadata WHERE singleton=1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(db)?;
        let app: i64 = connection
            .query_row("PRAGMA application_id", [], |r| r.get(0))
            .map_err(db)?;
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(db)?;
        if metadata != (1, info.project_id.clone()) || app != APP || version != 1 {
            return Err(error("COMPILE_SCHEMA", "生产IR版本或项目绑定不匹配。"));
        }
        connection
            .execute_batch(
                "PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;",
            )
            .map_err(db)?;
        project::check_components(&root.join("runs"))?;
        let store = Self {
            root,
            project,
            project_id: info.project_id,
            connection,
            owner,
            _database_guard: database_guard,
            _directory_guards: dirs,
        };
        store.verify()?;
        Ok(Some(store))
    }
    fn verify(&self) -> Result<(), ProjectError> {
        if identity(&self.project)? != self.owner.project
            || identity(&self.root)? != self.owner.root
            || sqlite_identity(&self.root.join("compile.sqlite"))? != self.owner.database
        {
            return Err(invalid("编译库拥有身份变化。"));
        }
        sqlite_sidecars(&self.root.join("compile.sqlite"))?;
        Ok(())
    }
    fn transaction(&self) -> Result<Transaction<'_>, ProjectError> {
        self.verify()?;
        Transaction::new_unchecked(&self.connection, TransactionBehavior::Immediate).map_err(db)
    }
    pub(super) fn read_snapshot(&self) -> Result<ReadSnapshot<'_>, ProjectError> {
        self.verify()?;
        let transaction =
            Transaction::new_unchecked(&self.connection, TransactionBehavior::Deferred)
                .map_err(db)?;
        Ok(ReadSnapshot {
            store: self,
            transaction: Some(transaction),
            verified_pages: RefCell::default(),
            verified_dispositions: RefCell::default(),
            verified_originals: RefCell::default(),
        })
    }
    pub(super) fn pin_export_budget(
        &self,
        run_id: &str,
        authority: &mut BudgetAuthority,
    ) -> Result<(), ProjectError> {
        let tx = self.transaction()?;
        let (version, _) = budget_version(&tx, run_id, authority)?;
        let current = authority.status()?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS export_budget_versions(run_id TEXT NOT NULL REFERENCES runs(run_id),version TEXT NOT NULL,json TEXT NOT NULL,sha256 TEXT NOT NULL,PRIMARY KEY(run_id,version))").map_err(db)?;
        if !table_exists(&tx, "export_budget_pins")? {
            tx.execute_batch(
                "CREATE TABLE export_budget_pins(run_id TEXT NOT NULL REFERENCES runs(run_id),
                    version TEXT NOT NULL,sha256 TEXT NOT NULL,PRIMARY KEY(run_id,version));
                 INSERT INTO export_budget_pins SELECT run_id,version,sha256 FROM export_budget_versions;",
            ).map_err(db)?;
        }
        let recorded: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM export_budget_versions WHERE run_id=?1 AND version=?2)
                 OR EXISTS(SELECT 1 FROM export_budget_pins WHERE run_id=?1 AND version=?2)",
                params![run_id, version],
                |row| row.get(0),
            )
            .map_err(db)?;
        if !recorded {
            let raw = encoded(
                &json!({"schema_version":2,"run_id":run_id,"version":version,"budget":current}),
            )?;
            let digest = sha256(raw.as_bytes());
            tx.execute(
                "INSERT INTO export_budget_versions VALUES(?1,?2,?3,?4)",
                params![run_id, version, raw, digest],
            )
            .map_err(db)?;
            tx.execute(
                "INSERT INTO export_budget_pins VALUES(?1,?2,?3)",
                params![run_id, version, digest],
            )
            .map_err(db)?;
        }
        frozen_budget(&tx, run_id, &version, &current)?;
        tx.commit().map_err(db)
    }
    pub(super) fn run_directory(&self, run_id: &str) -> Result<PathBuf, ProjectError> {
        self.verify()?;
        self.run_directory_in(&self.connection, run_id)
    }
    fn run_directory_in(
        &self,
        connection: &Connection,
        run_id: &str,
    ) -> Result<PathBuf, ProjectError> {
        uuid(run_id)?;
        let expected: String = connection
            .query_row(
                "SELECT directory_identity FROM runs WHERE run_id=?1",
                [run_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db)?
            .ok_or_else(|| error("COMPILE_NOT_FOUND", "运行不在当前项目中。"))?;
        let directory = project::check_components(&self.root.join("runs").join(run_id))?;
        if identity(&directory)? != decode::<Identity>(&expected)? {
            return Err(invalid("运行目录的持久身份变化。"));
        }
        Ok(directory)
    }
    pub(super) fn lease(&self, run_id: &str) -> Result<File, ProjectError> {
        let path = self.run_directory(run_id)?.join("worker.lock");
        let file = if path.exists() {
            guarded(&path, false, false)?
        } else {
            guarded(&path, true, false)?
        };
        file.try_lock()
            .map_err(|_| error("COMPILE_BUSY", "本运行已有活动工作进程。"))?;
        Ok(file)
    }
    pub(super) fn create_run(
        &self,
        config: &CompileConfig,
        sources: &[SourceScope],
    ) -> Result<String, ProjectError> {
        if !matches!(config.schema_version, 1 | 2) || sources.is_empty() {
            return Err(invalid("运行版本或来源范围为空。"));
        }
        config.strategy_version()?;
        let mut seen = BTreeSet::new();
        for source in sources {
            source.validate_ranges()?;
            uuid(&source.source_id)?;
            if !seen.insert(&source.source_id)
                || !domain::is_sha(&source.source_sha256)
                || source.physical_pages == 0
            {
                return Err(invalid("来源范围身份重复或摘要/页数无效。"));
            }
            let actual = corpus::verify_source(&self.project, &source.source_id)?;
            if actual.content_sha256.as_deref() != Some(&source.source_sha256)
                || actual.byte_length != source.byte_length
                || actual.page_count != Some(source.physical_pages)
            {
                return Err(invalid("运行来源范围不符合当前确认原件。"));
            }
        }
        let run_id = Uuid::new_v4().to_string();
        let directory = self.root.join("runs").join(&run_id);
        project::check_components(&directory)?;
        fs::create_dir(&directory).map_err(|e| ProjectError::io(&directory, e))?;
        fs::create_dir(directory.join("attempts")).map_err(|e| ProjectError::io(&directory, e))?;
        let tx = self.transaction()?;
        let raw_config = encoded(config)?;
        tx.execute("INSERT INTO runs(run_id,config_json,config_sha256,status,stage,created_at,directory_identity) VALUES(?1,?2,?3,'queued','prepare',?4,?5)",params![run_id,raw_config,sha256(raw_config.as_bytes()),now()?,encoded(&identity(&directory)?)?]).map_err(db)?;
        initialize_failure_run(&tx, &run_id)?;
        for (ordinal, source) in sources.iter().enumerate() {
            let raw = encoded(source)?;
            tx.execute(
                "INSERT INTO sources(run_id,source_id,ordinal,scope_json,scope_sha256) VALUES(?1,?2,?3,?4,?5)",
                params![
                    run_id,
                    source.source_id,
                    integer(ordinal as u64)?,
                    raw,
                    sha256(raw.as_bytes())
                ],
            )
            .map_err(db)?;
        }
        tx.commit().map_err(db)?;
        Ok(run_id)
    }
    pub(super) fn config(&self, run_id: &str) -> Result<CompileConfig, ProjectError> {
        self.verify()?;
        self.config_in(&self.connection, run_id)
    }
    fn config_in(
        &self,
        connection: &Connection,
        run_id: &str,
    ) -> Result<CompileConfig, ProjectError> {
        self.run_directory_in(connection, run_id)?;
        let (raw, hash): (String, String) = connection
            .query_row(
                "SELECT config_json,config_sha256 FROM runs WHERE run_id=?1",
                [run_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(db)?;
        let config: CompileConfig = pinned(&raw, &hash)?;
        config.strategy_version()?;
        Ok(config)
    }
    fn sources(&self, run_id: &str) -> Result<Vec<SourceScope>, ProjectError> {
        self.sources_in(&self.connection, run_id)
    }
    fn sources_in(
        &self,
        connection: &Connection,
        run_id: &str,
    ) -> Result<Vec<SourceScope>, ProjectError> {
        let mut query = connection
            .prepare("SELECT scope_json,scope_sha256 FROM sources WHERE run_id=?1 ORDER BY ordinal")
            .map_err(db)?;
        query
            .query_map([run_id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(db)?
            .map(|row| {
                let (raw, hash) = row.map_err(db)?;
                let source: SourceScope = pinned(&raw, &hash)?;
                source.validate_ranges()?;
                Ok(source)
            })
            .collect()
    }
    pub(super) fn list(&self) -> Result<Vec<RunSummary>, ProjectError> {
        self.verify()?;
        let mut query = self
            .connection
            .prepare("SELECT run_id FROM runs ORDER BY created_at DESC,run_id")
            .map_err(db)?;
        let ids = query
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(db)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db)?;
        ids.iter().map(|id| self.summary(id)).collect()
    }
    fn count(&self, sql: &str, run_id: &str) -> Result<u64, ProjectError> {
        self.count_in(&self.connection, sql, run_id)
    }
    fn count_in(
        &self,
        connection: &Connection,
        sql: &str,
        run_id: &str,
    ) -> Result<u64, ProjectError> {
        let value: i64 = connection
            .query_row(sql, [run_id], |r| r.get(0))
            .map_err(db)?;
        u64::try_from(value).map_err(|_| invalid("负计数。"))
    }
    pub(super) fn summary(&self, run_id: &str) -> Result<RunSummary, ProjectError> {
        self.read_snapshot()?.summary(run_id)
    }
    fn disposition_counts(
        &self,
        connection: &Connection,
        run_id: &str,
    ) -> Result<(u64, u64), ProjectError> {
        let counts: (i64, i64) = if has_disposition_pins(connection)? {
            connection.query_row(
                "SELECT coalesce(sum(disposition_count),0),coalesce(sum(disposition_rejected),0) FROM attempts WHERE run_id=?1",
                [run_id], |row| Ok((row.get(0)?,row.get(1)?)),
            ).map_err(db)?
        } else {
            (0, 0)
        };
        let actual = if table_exists(connection, "dispositions")? {
            self.count_in(
                connection,
                "SELECT count(*) FROM dispositions WHERE run_id=?1",
                run_id,
            )?
        } else {
            0
        };
        if counts.0 != integer(actual)? || counts.1 < 0 || counts.1 > counts.0 {
            return Err(invalid("候选处置清单与请求分母不一致。"));
        }
        Ok((actual, counts.1 as u64))
    }
    fn summary_in(
        &self,
        snapshot: &ReadSnapshot<'_>,
        run_id: &str,
        lease_held: bool,
    ) -> Result<RunSummary, ProjectError> {
        let connection = snapshot.connection();
        self.run_directory_in(connection, run_id)?;
        let (mut status,stage,created_at,revision,code,message,paused,cancelled):(String,String,String,i64,Option<String>,Option<String>,bool,bool)=connection.query_row("SELECT status,stage,created_at,ir_revision,error_code,error_message,pause_requested!=0,cancel_requested!=0 FROM runs WHERE run_id=?1",[run_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?,r.get(7)?))).map_err(db)?;
        let sources = self.sources_in(connection, run_id)?;
        let physical_pages = sources.iter().try_fold(0u64, |n, s| {
            n.checked_add(s.physical_pages as u64)
                .ok_or_else(|| invalid("物理页计数溢出。"))
        })?;
        let selected_pages = sources.iter().try_fold(0u64, |n, source| {
            n.checked_add(source.selected_pages())
                .ok_or_else(|| invalid("所选页计数溢出。"))
        })?;
        let out_of_scope_pages = physical_pages
            .checked_sub(selected_pages)
            .ok_or_else(|| invalid("所选页数超过原书总页数。"))?;
        let config = self.config_in(connection, run_id)?;
        let request_strategy_version = config.strategy_version()?;
        let bound_provider = reqwest::Url::parse(&config.endpoint).ok().and_then(|endpoint| {
            matches!(config.transport_mode.as_str(), "live" | "local_openai" | "local_http_test")
                .then(|| {
                    let mut bound = json!({"mode":config.transport_mode, "service":endpoint.origin().ascii_serialization(), "model":config.model});
                    if config.metered() { bound["metered"] = json!(true); }
                    bound
                })
        });
        let prepared_pages = self.count_in(
            connection,
            "SELECT count(*) FROM pages WHERE run_id=?1",
            run_id,
        )?;
        if prepared_pages > selected_pages {
            return Err(invalid("已准备页数超过固定范围。"));
        }
        snapshot.verify_page_states(run_id)?;
        let unprepared_pages = selected_pages - prepared_pages;
        let failed_pages = self.count_in(connection, "SELECT count(*) FROM pages p WHERE p.run_id=?1 AND (p.status='failed' OR EXISTS (SELECT 1 FROM units u WHERE u.run_id=p.run_id AND u.source_id=p.source_id AND u.page_number=p.page_number AND u.status='failed'))", run_id)?;
        if cancelled {
            status = "cancelled".into();
        } else if code.is_some()
            && matches!(status.as_str(), "failed" | "budget_stop" | "budget_stopped")
        {
            // A pause is a scheduling request, not permission to clear a global stop.
        } else if paused {
            status = "paused".into();
        } else if status == "running" {
            if lease_held || !self.active(run_id)? {
                status = "interrupted".into();
            }
        }
        let atoms = self.count_in(
            connection,
            "SELECT count(*) FROM atoms WHERE run_id=?1",
            run_id,
        )?;
        let (dispositions, rejected_candidates) = self.disposition_counts(connection, run_id)?;
        if rejected_candidates > 0 {
            snapshot.verify_disposition_records(run_id)?;
        }
        let unresolved_prepared_count: i64 = connection.query_row(
            "SELECT count(*) FROM pages p WHERE p.run_id=?1 AND (
                p.status IN ('needs_ocr','needs_review','failed')
                OR coalesce(json_array_length(p.issues_json, '$.source_issues'),json_array_length(p.issues_json),0)>0
                OR (p.source_id,p.page_number) IN (SELECT json_extract(json,'$.detail.source_id'),json_extract(json,'$.detail.page_number') FROM issues WHERE run_id=?1 AND scope GLOB 'request:*' AND code='COMPILE_PARTIAL_REJECTION')
                OR EXISTS (SELECT 1 FROM units u WHERE u.run_id=p.run_id AND u.source_id=p.source_id AND u.page_number=p.page_number AND u.status!='confirmed')
                OR (?2 AND coalesce(json_array_length(p.issues_json, '$.compile_issues'), 0) > 0)
            )",
            params![run_id, uses_sentence_boundaries(request_strategy_version)],
            |row| row.get(0),
        ).map_err(db)?;
        let unresolved_prepared_pages =
            u64::try_from(unresolved_prepared_count).map_err(|_| invalid("负计数。"))?;
        Ok(RunSummary {
            schema_version: 1,
            run_id: run_id.into(),
            status,
            stage,
            pause_revision: pause_revision(connection, run_id)?,
            has_recoverable_attempt: false,
            sources,
            physical_pages,
            selected_pages,
            out_of_scope_pages,
            request_strategy_version,
            bound_provider,
            dispositions,
            rejected_candidates,
            blank_pages: self.count_in(
                connection,
                "SELECT count(*) FROM pages WHERE run_id=?1 AND status='blank'",
                run_id,
            )?,
            retryable_units: self.count_in(
                connection,
                &format!("SELECT count(*) FROM units WHERE {}", retryable(&config)),
                run_id,
            )?,
            prepared_pages,
            unprepared_pages,
            failed_pages,
            units_total: self.count_in(
                connection,
                "SELECT count(*) FROM units WHERE run_id=?1",
                run_id,
            )?,
            units_confirmed: self.count_in(
                connection,
                "SELECT count(*) FROM units WHERE run_id=?1 AND status='confirmed'",
                run_id,
            )?,
            units_failed: self.count_in(
                connection,
                "SELECT count(*) FROM units WHERE run_id=?1 AND status='failed'",
                run_id,
            )?,
            pending_ocr_pages: self.count_in(
                connection,
                "SELECT count(*) FROM pages WHERE run_id=?1 AND status='needs_ocr'",
                run_id,
            )?,
            unresolved_pages: unprepared_pages + unresolved_prepared_pages,
            concepts: self.count_in(
                connection,
                "SELECT count(*) FROM concepts WHERE run_id=?1",
                run_id,
            )?,
            atoms,
            evidence: self.count_in(
                connection,
                "SELECT count(*) FROM evidence WHERE run_id=?1",
                run_id,
            )?,
            attempts: self.count_in(
                connection,
                "SELECT count(*) FROM attempts WHERE run_id=?1",
                run_id,
            )?,
            ir_revision: u64::try_from(revision).map_err(|_| invalid("IR修订号无效。"))?,
            knowledge_status: if atoms > 0 { "unverified" } else { "pending" }.into(),
            scientific_quality: "not_run".into(),
            budget_version: None,
            budget: None,
            error: code.map(|code| Failure {
                code,
                message: message.unwrap_or_default(),
            }),
            created_at,
        })
    }
    fn verify_page_states(
        &self,
        connection: &Connection,
        run_id: &str,
    ) -> Result<(), ProjectError> {
        let mut pages = connection.prepare(
            "SELECT p.source_id,p.page_number,p.page_sha256,p.status,json_array_length(p.units_json),
                    count(u.unit_id),count(u.unit_id) FILTER (WHERE
                        json_extract(u.unit_json,'$.source_status') IS NOT p.status OR
                        json_extract(u.unit_json,'$.page_sha256') IS NOT p.page_sha256)
             FROM pages p LEFT JOIN units u USING(run_id,source_id,page_number)
             WHERE p.run_id=?1 GROUP BY p.source_id,p.page_number",
        ).map_err(db)?;
        let mut rows = pages.query([run_id]).map_err(db)?;
        while let Some(row) = rows.next().map_err(db)? {
            let status: String = row.get(3).map_err(db)?;
            let units: i64 = row.get(5).map_err(db)?;
            if !corpus::valid_page_status(&status)
                || row.get::<_, i64>(4).map_err(db)? != units
                || row.get::<_, i64>(6).map_err(db)? != 0
                || status == "blank" && units != 0
            {
                return Err(invalid("保存的页状态或单元与固定页不符。"));
            }
            if units == 0 {
                let source: String = row.get(0).map_err(db)?;
                let number = row.get(1).map_err(db)?;
                let sha: String = row.get(2).map_err(db)?;
                let page = corpus::page_revision(&self.project, &source, number, &sha)?;
                if page["status"] != status {
                    return Err(invalid("无单元页状态与原页版本不符。"));
                }
            }
        }
        Ok(())
    }
    pub(super) fn next_unprepared_page(
        &self,
        run_id: &str,
    ) -> Result<Option<(SourceScope, u32)>, ProjectError> {
        self.run_directory(run_id)?;
        let mut query = self
            .connection
            .prepare(
                "SELECT scope_json,scope_sha256,prepared_pages FROM sources WHERE run_id=?1 ORDER BY ordinal",
            )
            .map_err(db)?;
        for row in query
            .query_map([run_id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, u32>(2)?,
                ))
            })
            .map_err(db)?
        {
            let (raw, hash, prepared) = row.map_err(db)?;
            let source: SourceScope = pinned(&raw, &hash)?;
            source.validate_ranges()?;
            if u64::from(prepared) > source.selected_pages() {
                return Err(invalid("来源准备游标超过固定页范围。"));
            }
            if let Some(number) = source.page_at(prepared) {
                return Ok(Some((source, number)));
            }
        }
        Ok(None)
    }
    #[cfg(test)]
    pub(super) fn save_page(
        &self,
        run_id: &str,
        source: &SourceScope,
        number: u32,
        page_sha: &str,
        status: &str,
        units: Vec<Unit>,
        issues: Vec<Value>,
    ) -> Result<(), ProjectError> {
        self.save_prepared_page(run_id, source, number, page_sha, status, units, issues, &[])
    }

    pub(super) fn save_prepared_page(
        &self,
        run_id: &str,
        source: &SourceScope,
        number: u32,
        page_sha: &str,
        status: &str,
        units: Vec<Unit>,
        issues: Vec<Value>,
        compile_issues: &[Value],
    ) -> Result<(), ProjectError> {
        self.run_directory(run_id)?;
        source.validate_ranges()?;
        if !domain::is_sha(page_sha) || !source.contains_page(number) {
            return Err(invalid("页版本摘要或物理页号无效。"));
        }
        let selected = self
            .sources(run_id)?
            .into_iter()
            .find(|s| s.source_id == source.source_id)
            .ok_or_else(|| invalid("页来源未注册。"))?;
        if encoded(&selected)? != encoded(source)? {
            return Err(invalid("页来源范围改变。"));
        }
        let page = corpus::page_revision(&self.project, &source.source_id, number, page_sha)?;
        if page["status"] != status
            || !corpus::valid_page_status(status)
            || (status == "blank" && !units.is_empty())
        {
            return Err(invalid("页状态不符合固定来源页版本。"));
        }
        let text = page["text"]
            .as_str()
            .ok_or_else(|| invalid("固定页缺少文本。"))?;
        let mut cursor = 0;
        let mut ids = BTreeSet::new();
        for unit in &units {
            if !domain::is_id(&unit.unit_id)
                || !ids.insert(&unit.unit_id)
                || unit.source_id != source.source_id
                || unit.source_sha256 != source.source_sha256
                || unit.page_number != number
                || unit.page_sha256 != page_sha
                || unit.source_status != status
                || unit.start_byte != cursor
                || unit.end_byte <= cursor
                || text.get(unit.start_byte..unit.end_byte) != Some(unit.text.as_str())
                || unit.bbox
                    != [
                        0.0,
                        0.0,
                        page["width_pt"].as_f64().unwrap_or(0.0),
                        page["height_pt"].as_f64().unwrap_or(0.0),
                    ]
                || unit.bbox.iter().any(|n| !n.is_finite())
            {
                return Err(invalid(
                    "拆分单元必须完整连续覆盖固定页的真实UTF8文本及实际全页框。",
                ));
            }
            cursor = unit.end_byte;
        }
        if !units.is_empty() && cursor != text.len() {
            return Err(invalid("页拆分不得截断尾部正文。"));
        }
        if matches!(status, "text_ready" | "ocr_ready")
            && !text.trim().is_empty()
            && units.is_empty()
        {
            return Err(invalid("可读页不得遗漏全部正文。"));
        }
        let sentence_boundaries =
            uses_sentence_boundaries(self.config(run_id)?.strategy_version()?);
        if !compile_issues.is_empty() {
            if !sentence_boundaries {
                return Err(invalid("旧版任务不能写入新版切分问题。"));
            }
            let mut boundaries: BTreeSet<_> = units
                .iter()
                .take(units.len().saturating_sub(1))
                .map(|unit| unit.end_byte as u64)
                .collect();
            for issue in compile_issues {
                if issue["code"] != FRAGMENT_BOUNDARY_CODE
                    || issue["source_id"] != source.source_id
                    || issue["page_number"] != number
                    || issue["page_sha256"] != page_sha
                    || !issue["cut_byte"]
                        .as_u64()
                        .is_some_and(|cut| boundaries.remove(&cut))
                {
                    return Err(invalid("编译切分问题未绑定固定页的内部片段边界。"));
                }
            }
        }
        let raw_units = encoded(&units)?;
        let raw_issues = if sentence_boundaries {
            encoded(&json!({"source_issues": issues, "compile_issues": compile_issues}))?
        } else {
            encoded(&issues)?
        };
        let tx = self.transaction()?;
        let prior:Option<(String,String,String,String)>=tx.query_row("SELECT page_sha256,status,units_json,issues_json FROM pages WHERE run_id=?1 AND source_id=?2 AND page_number=?3",params![run_id,source.source_id,number],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(db)?;
        if let Some(prior) = prior {
            if prior == (page_sha.into(), status.into(), raw_units, raw_issues) {
                return Ok(());
            }
            return Err(invalid("已确认拆页输入发生变化；不覆盖。"));
        }
        let prepared: u32 = tx
            .query_row(
                "SELECT prepared_pages FROM sources WHERE run_id=?1 AND source_id=?2",
                params![run_id, source.source_id],
                |r| r.get(0),
            )
            .map_err(db)?;
        if source.page_at(prepared) != Some(number) {
            return Err(invalid("拆页须按所选范围内的物理页顺序确认。"));
        }
        tx.execute(
            "INSERT INTO pages VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![
                run_id,
                source.source_id,
                number,
                page_sha,
                status,
                raw_units,
                raw_issues
            ],
        )
        .map_err(db)?;
        for (ordinal, unit) in units.iter().enumerate() {
            let raw = encoded(unit)?;
            tx.execute("INSERT INTO units(run_id,unit_id,source_id,page_number,ordinal,unit_json,unit_sha256) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![run_id,unit.unit_id,source.source_id,number,integer(ordinal as u64)?,raw,sha256(raw.as_bytes())]).map_err(db)?;
        }
        for (ordinal, issue) in issues.iter().enumerate() {
            let code = issue["code"].as_str().unwrap_or("SOURCE_REVIEW");
            add_issue(
                &tx,
                run_id,
                &format!("page:{}:{number}:{ordinal}", source.source_id),
                code,
                issue,
            )?;
        }
        for issue in compile_issues {
            let cut = &issue["cut_byte"];
            add_issue(
                &tx,
                run_id,
                &format!("page:{}:{number}:cut:{cut}", source.source_id),
                FRAGMENT_BOUNDARY_CODE,
                issue,
            )?;
        }
        tx.execute(
            "UPDATE sources SET prepared_pages=?3 WHERE run_id=?1 AND source_id=?2",
            params![run_id, source.source_id, prepared + 1],
        )
        .map_err(db)?;
        tx.commit().map_err(db)
    }
    pub(super) fn unit(&self, run_id: &str, id: &str) -> Result<Unit, ProjectError> {
        self.run_directory(run_id)?;
        let (raw, sha, status, page_sha): (String, String, String, String) = self
            .connection
            .query_row(
                "SELECT u.unit_json,u.unit_sha256,p.status,p.page_sha256
                 FROM units u JOIN pages p USING(run_id,source_id,page_number)
                 WHERE u.run_id=?1 AND u.unit_id=?2",
                params![run_id, id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()
            .map_err(db)?
            .ok_or_else(|| error("COMPILE_UNIT_NOT_FOUND", "任务单元不存在。"))?;
        if sha256(raw.as_bytes()) != sha {
            return Err(invalid("任务单元保存摘要不符。"));
        }
        let unit: Unit = decode(&raw)?;
        if unit.unit_id != id
            || !corpus::valid_page_status(&status)
            || status == "blank"
            || status != unit.source_status
            || page_sha != unit.page_sha256
        {
            return Err(invalid("任务单元身份或固定页状态不符。"));
        }
        let source = self
            .sources(run_id)?
            .into_iter()
            .find(|source| source.source_id == unit.source_id)
            .ok_or_else(|| invalid("任务单元来源不在固定范围中。"))?;
        if source.source_sha256 != unit.source_sha256 || !source.contains_page(unit.page_number) {
            return Err(invalid("任务单元位于固定来源范围外。"));
        }
        Ok(unit)
    }
    pub(super) fn next_unit(&self, run_id: &str) -> Result<Option<Unit>, ProjectError> {
        self.run_directory(run_id)?;
        let id:Option<String>=self.connection.query_row("SELECT u.unit_id FROM units u JOIN sources s ON s.run_id=u.run_id AND s.source_id=u.source_id WHERE u.run_id=?1 AND u.status='pending' ORDER BY s.ordinal,u.page_number,u.ordinal LIMIT 1",[run_id],|r|r.get(0)).optional().map_err(db)?;
        id.map(|id| self.unit(run_id, &id)).transpose()
    }
    pub(super) fn pause(&self, run_id: &str) -> Result<(), ProjectError> {
        self.control(run_id, false)
    }
    pub(super) fn cancel(&self, run_id: &str) -> Result<(), ProjectError> {
        self.control(run_id, true)
    }
    fn control(&self, run_id: &str, cancel: bool) -> Result<(), ProjectError> {
        self.run_directory(run_id)?;
        let tx = self.transaction()?;
        if !cancel {
            tx.execute_batch("CREATE TABLE IF NOT EXISTS pause_revisions(run_id TEXT PRIMARY KEY REFERENCES runs(run_id),revision INTEGER NOT NULL CHECK(revision BETWEEN 1 AND 4294967295))").map_err(db)?;
            tx.execute("INSERT INTO pause_revisions VALUES(?1,1) ON CONFLICT(run_id) DO UPDATE SET revision=revision+1", [run_id]).map_err(db)?;
        }
        tx.execute(
            if cancel {
                "UPDATE runs SET cancel_requested=1,status='cancelled' WHERE run_id=?1"
            } else {
                "UPDATE runs SET pause_requested=1 WHERE run_id=?1"
            },
            [run_id],
        )
        .map_err(db)?;
        tx.commit().map_err(db)
    }
    pub(super) fn should_stop(&self, run_id: &str) -> Result<bool, ProjectError> {
        let (paused, cancelled) = self.stop_flags(run_id)?;
        Ok(paused || cancelled)
    }
    pub(super) fn stop_flags(&self, run_id: &str) -> Result<(bool, bool), ProjectError> {
        self.run_directory(run_id)?;
        self.connection
            .query_row(
                "SELECT pause_requested!=0,cancel_requested!=0 FROM runs WHERE run_id=?1",
                [run_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(db)
    }
    pub(super) fn set_status(
        &self,
        run_id: &str,
        status: &str,
        stage: &str,
    ) -> Result<(), ProjectError> {
        self.run_directory(run_id)?;
        if ![
            "queued",
            "running",
            "paused",
            "cancelled",
            "failed",
            "ready",
            "needs_review",
            "budget_stopped",
            "budget_stop",
            "completed",
            "succeeded",
        ]
        .contains(&status)
            || !domain::is_id(stage)
        {
            return Err(invalid("运行状态或阶段不受支持。"));
        }
        let tx = self.transaction()?;
        let cancelled: bool = tx
            .query_row(
                "SELECT cancel_requested!=0 FROM runs WHERE run_id=?1",
                [run_id],
                |r| r.get(0),
            )
            .map_err(db)?;
        if cancelled && status != "cancelled" {
            return Err(error("COMPILE_CANCELLED", "已取消运行不恢复调度。"));
        }
        tx.execute(
            "UPDATE runs SET status=?2,stage=?3 WHERE run_id=?1",
            params![run_id, status, stage],
        )
        .map_err(db)?;
        tx.commit().map_err(db)
    }
    pub(super) fn set_error(
        &self,
        run_id: &str,
        code: &str,
        message: &str,
    ) -> Result<(), ProjectError> {
        self.run_directory(run_id)?;
        let tx = self.transaction()?;
        tx.execute(
            "UPDATE runs SET error_code=?2,error_message=?3 WHERE run_id=?1",
            params![run_id, code, message],
        )
        .map_err(db)?;
        tx.commit().map_err(db)
    }
    pub(super) fn project_id(&self) -> &str {
        &self.project_id
    }
    pub(super) fn current_pause_revision(&self, run_id: &str) -> Result<u32, ProjectError> {
        self.run_directory(run_id)?;
        pause_revision(&self.connection, run_id)
    }
    #[cfg(test)]
    pub(super) fn resume(&self, run_id: &str) -> Result<bool, ProjectError> {
        self.resume_at(run_id, self.current_pause_revision(run_id)?)
    }
    pub(super) fn resume_at(&self, run_id: &str, expected: u32) -> Result<bool, ProjectError> {
        self.run_directory(run_id)?;
        let tx = self.transaction()?;
        ensure_resumable(&tx, run_id, "取消是终态，不能恢复。")?;
        if pause_revision(&tx, run_id)? != expected {
            return Ok(false);
        }
        tx.execute("UPDATE runs SET pause_requested=0,status='queued',error_code=NULL,error_message=NULL WHERE run_id=?1",[run_id]).map_err(db)?;
        tx.commit().map_err(db)?;
        Ok(true)
    }
    fn active(&self, run_id: &str) -> Result<bool, ProjectError> {
        let path = self.run_directory(run_id)?.join("worker.lock");
        if !path.exists() {
            return Ok(false);
        }
        let file = guarded(&path, false, false)?;
        match file.try_lock() {
            Ok(()) => {
                file.unlock().map_err(|e| ProjectError::io(&path, e))?;
                Ok(false)
            }
            Err(std::fs::TryLockError::WouldBlock) => Ok(true),
            Err(e) => Err(ProjectError::io(&path, e)),
        }
    }
    fn verify_no_requests(
        &self,
        tx: &Transaction<'_>,
        run_id: &str,
        unit_id: Option<&str>,
    ) -> Result<(), ProjectError> {
        let mut query = tx.prepare(
            "SELECT request_id,unit_id,attempt_no,state,directory,request_sha256,response_sha256,receipt_sha256
             FROM attempts WHERE run_id=?1 AND state='no_request' AND (?2 IS NULL OR unit_id=?2)",
        ).map_err(db)?;
        let mut claims = Vec::new();
        for row in query
            .query_map(params![run_id, unit_id], read_attempt)
            .map_err(db)?
        {
            let attempt = row.map_err(db)?;
            if !zero_send_pins(&attempt) {
                return Err(invalid("零发送声明与封存响应不符。"));
            }
            claims.push((
                super::key(run_id, &attempt),
                attempt.request_sha256,
                attempt.receipt_sha256,
            ));
        }
        if !claims.is_empty() {
            let config = self.config_in(tx, run_id)?;
            BudgetAuthority::open(&config.usage_ledger)?.verify_no_requests(&claims)?;
        }
        Ok(())
    }
    /// Queue the exact displayed failure. Never clear a service error, resume
    /// an active/paused run, or turn a stale selection into a second request.
    pub(super) fn retry_unit(
        &self,
        run_id: &str,
        unit: &str,
        request: &str,
    ) -> Result<(), ProjectError> {
        uuid(unit)?;
        uuid(request)?;
        let tx = self.transaction()?;
        ensure_resumable(&tx, run_id, "已取消运行不能重试。")?;
        if !self.config_in(&tx, run_id)?.metered() {
            return Err(error(
                "COMPILE_CONTROL",
                "旧任务请保留原记录，按需新建任务。",
            ));
        }
        self.verify_no_requests(&tx, run_id, None)?;
        let changed=tx.execute(
            "UPDATE units SET status='pending' WHERE run_id=?1 AND unit_id=?2 AND status='failed'
             AND EXISTS (SELECT 1 FROM runs WHERE run_id=?1 AND stage='finished'
               AND status IN ('needs_review','queued') AND error_code IS NULL
               AND cancel_requested=0 AND pause_requested=0)
             AND EXISTS (SELECT 1 FROM attempts a WHERE a.run_id=?1 AND a.unit_id=?2
               AND a.request_id=?3 AND a.state='failed' AND a.attempt_no=(
                  SELECT max(attempt_no) FROM attempts WHERE run_id=?1 AND unit_id=?2))",
            params![run_id,unit,request]).map_err(db)?;
        if changed != 1 {
            return Err(error(
                "COMPILE_CONTROL",
                "该片段状态已变化，请刷新后重新选择。",
            ));
        }
        initialize_failure_run(&tx, run_id)?;
        clear_failures(&tx, run_id)?;
        tx.execute("UPDATE runs SET status='queued' WHERE run_id=?1", [run_id])
            .map_err(db)?;
        tx.commit().map_err(db)
    }

    pub(super) fn retry_failed(&self, run_id: &str) -> Result<(), ProjectError> {
        self.run_directory(run_id)?;
        let tx = self.transaction()?;
        ensure_resumable(&tx, run_id, "已取消运行不能重试。")?;
        self.verify_no_requests(&tx, run_id, None)?;
        initialize_failure_run(&tx, run_id)?;
        tx.execute(
            &format!(
                "UPDATE units SET status='pending' WHERE {}",
                retryable(&self.config_in(&tx, run_id)?)
            ),
            [run_id],
        )
        .map_err(db)?;
        clear_failures(&tx, run_id)?;
        tx.execute(
            "UPDATE runs SET pause_requested=0,status='queued',error_code=NULL,error_message=NULL WHERE run_id=?1",
            [run_id],
        )
        .map_err(db)?;
        tx.commit().map_err(db)
    }
    pub(super) fn begin_attempt(
        &self,
        run_id: &str,
        unit: &Unit,
        request_id: &str,
        request_sha: &str,
    ) -> Result<Attempt, ProjectError> {
        uuid(request_id)?;
        if !domain::is_sha(request_sha)
            || encoded(&self.unit(run_id, &unit.unit_id)?)? != encoded(unit)?
        {
            return Err(invalid("请求摘要或单元绑定改变。"));
        }
        let tx = self.transaction()?;
        let status: String = tx
            .query_row(
                "SELECT status FROM units WHERE run_id=?1 AND unit_id=?2",
                params![run_id, unit.unit_id],
                |r| r.get(0),
            )
            .map_err(db)?;
        let stopped: bool = tx
            .query_row(
                "SELECT pause_requested!=0 OR cancel_requested!=0 FROM runs WHERE run_id=?1",
                [run_id],
                |r| r.get(0),
            )
            .map_err(db)?;
        if status != "pending" || stopped {
            return Err(error(
                "COMPILE_STOPPED",
                "单元已终止、已确认或运行停止，不开始新请求。",
            ));
        }
        let active:i64=tx.query_row("SELECT count(*) FROM attempts WHERE run_id=?1 AND unit_id=?2 AND state NOT IN ('accepted','failed','no_request')",params![run_id,unit.unit_id],|r|r.get(0)).map_err(db)?;
        if active > 0 {
            return Err(error(
                "COMPILE_ATTEMPT_RECOVERY_REQUIRED",
                "原请求尚未恢复或结算，不开始第二个请求。",
            ));
        }
        let (count, last): (u32, u32) = tx
            .query_row(
                "SELECT count(*) FILTER (WHERE state!='no_request'),coalesce(max(attempt_no),0) FROM attempts WHERE run_id=?1 AND unit_id=?2",
                params![run_id, unit.unit_id],
                |row| Ok((row.get(0)?,row.get(1)?)),
            )
            .map_err(db)?;
        if count >= 2 && !self.config_in(&tx, run_id)?.metered() {
            return Err(error("COMPILE_ATTEMPT_LIMIT", "本单元已达到两次请求上限。"));
        }
        if last > count {
            self.verify_no_requests(&tx, run_id, Some(&unit.unit_id))?;
        }
        let attempt_no = last
            .checked_add(1)
            .ok_or_else(|| invalid("请求序号溢出。"))?;
        if attempt_no == 3 {
            widen_legacy_attempt_numbers(&tx)?;
        }
        let directory = PathBuf::from("runs")
            .join(run_id)
            .join("attempts")
            .join(request_id);
        let path = project::check_components(&self.root.join(&directory))?;
        fs::create_dir(&path).map_err(|e| ProjectError::io(&path, e))?;
        let attempt = Attempt {
            request_id: request_id.into(),
            unit_id: unit.unit_id.clone(),
            attempt_no,
            state: "prepared".into(),
            directory,
            request_sha256: request_sha.into(),
            response_sha256: None,
            receipt_sha256: None,
        };
        tx.execute(
            "INSERT INTO attempts(request_id,run_id,unit_id,attempt_no,state,directory,request_sha256,directory_identity) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![
                request_id,
                run_id,
                unit.unit_id,
                attempt.attempt_no,
                attempt.state,
                attempt.directory.to_string_lossy(),
                request_sha,
                encoded(&identity(&path)?)?
            ],
        )
        .map_err(db)?;
        tx.commit().map_err(db)?;
        Ok(attempt)
    }
    pub(super) fn attempts(&self, run_id: &str) -> Result<Vec<Attempt>, ProjectError> {
        self.run_directory(run_id)?;
        let mut query=self.connection.prepare("SELECT request_id,unit_id,attempt_no,state,directory,request_sha256,response_sha256,receipt_sha256 FROM attempts WHERE run_id=?1 ORDER BY unit_id,attempt_no").map_err(db)?;
        query
            .query_map([run_id], read_attempt)
            .map_err(db)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db)
    }
    pub(super) fn attempts_needing_recovery(
        &self,
        run_id: &str,
    ) -> Result<Vec<Attempt>, ProjectError> {
        self.run_directory(run_id)?;
        // Match the serial dispatch order used by restore_failure_history.
        // An opaque unit UUID cannot say which receipt came before the stop.
        let mut query = self.connection.prepare(
            "SELECT request_id,unit_id,attempt_no,state,directory,request_sha256,response_sha256,receipt_sha256
             FROM attempts WHERE run_id=?1 AND state NOT IN ('accepted','failed','no_request')
             ORDER BY rowid"
        ).map_err(db)?;
        query
            .query_map([run_id], read_attempt)
            .map_err(db)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db)
    }
    fn attempt(&self, run_id: &str, request_id: &str) -> Result<Attempt, ProjectError> {
        self.connection.query_row("SELECT request_id,unit_id,attempt_no,state,directory,request_sha256,response_sha256,receipt_sha256 FROM attempts WHERE run_id=?1 AND request_id=?2",params![run_id,request_id],read_attempt).optional().map_err(db)?.ok_or_else(||invalid("请求不在本运行中。"))
    }
    pub(super) fn attempt_directory(
        &self,
        run_id: &str,
        attempt: &Attempt,
    ) -> Result<PathBuf, ProjectError> {
        self.run_directory(run_id)?;
        uuid(&attempt.request_id)?;
        let expected = PathBuf::from("runs")
            .join(run_id)
            .join("attempts")
            .join(&attempt.request_id);
        if attempt.directory != expected {
            return Err(invalid("请求目录不符合应用拥有范围。"));
        }
        let saved: String = self
            .connection
            .query_row(
                "SELECT directory_identity FROM attempts WHERE run_id=?1 AND request_id=?2",
                params![run_id, attempt.request_id],
                |r| r.get(0),
            )
            .map_err(db)?;
        let path = project::check_components(&self.root.join(&expected))?;
        if identity(&path)? != decode::<Identity>(&saved)? {
            return Err(invalid("请求目录被替换。"));
        }
        Ok(path)
    }
    pub(super) fn update_attempt(
        &self,
        run_id: &str,
        attempt: &Attempt,
    ) -> Result<(), ProjectError> {
        self.run_directory(run_id)?;
        let old = self.attempt(run_id, &attempt.request_id)?;
        same_attempt(&old, attempt)?;
        let path = self.attempt_directory(run_id, attempt)?;
        if ![
            "prepared",
            "reserved",
            "may_send",
            "sending",
            "sent",
            "response_saved",
            "accepted",
            "failed",
            "unknown",
            "no_request",
        ]
        .contains(&attempt.state.as_str())
            || attempt
                .response_sha256
                .as_ref()
                .is_some_and(|s| !domain::is_sha(s))
            || attempt
                .receipt_sha256
                .as_ref()
                .is_some_and(|s| !domain::is_sha(s))
        {
            return Err(invalid("请求状态或原响应摘要无效。"));
        }
        if old.state == "accepted" || attempt.state == "accepted" {
            return Err(invalid("成功请求只能经原子IR提交确认。"));
        }
        if matches!(old.state.as_str(), "failed" | "no_request") && old.state != attempt.state
            || old.state == "response_saved"
                && !matches!(
                    attempt.state.as_str(),
                    "response_saved" | "failed" | "unknown"
                )
            || old.state == "unknown"
                && !matches!(
                    attempt.state.as_str(),
                    "unknown" | "response_saved" | "failed"
                )
            || matches!(old.state.as_str(), "sending" | "may_send" | "sent")
                && matches!(attempt.state.as_str(), "prepared" | "reserved")
        {
            return Err(invalid("请求状态不能退回重新发送阶段。"));
        }
        if old.response_sha256.is_some() && old.response_sha256 != attempt.response_sha256
            || old.receipt_sha256.is_some() && old.receipt_sha256 != attempt.receipt_sha256
        {
            return Err(invalid("已封存原响应或回执不能覆盖。"));
        }
        if let Some(sha) = &attempt.response_sha256 {
            let (_guard, bytes) = artifact(&path.join("response.bin"), 16 * 1024 * 1024)?;
            if sha256(&bytes) != *sha {
                return Err(invalid("实际原响应摘要不符。"));
            }
        }
        if let Some(sha) = &attempt.receipt_sha256 {
            let (_guard, bytes) = artifact(&path.join("receipt.json"), 65536)?;
            if sha256(&bytes) != *sha {
                return Err(invalid("实际回执摘要不符。"));
            }
        }
        let tx = self.transaction()?;
        tx.execute("UPDATE attempts SET state=?3,response_sha256=?4,receipt_sha256=?5 WHERE run_id=?1 AND request_id=?2",params![run_id,attempt.request_id,attempt.state,attempt.response_sha256,attempt.receipt_sha256]).map_err(db)?;
        tx.commit().map_err(db)
    }
    pub(super) fn restore_failure_history(
        &self,
        run_id: &str,
        budget: &mut BudgetAuthority,
    ) -> Result<(), ProjectError> {
        let tx = self.transaction()?;
        if !initialize_failure_run(&tx, run_id)? {
            return Ok(());
        }
        self.verify_no_requests(&tx, run_id, None)?;
        if tx
            .prepare(
                "SELECT 1 FROM units u WHERE u.run_id=?1 AND u.status='failed' AND NOT EXISTS(
                SELECT 1 FROM attempts a WHERE a.run_id=u.run_id AND a.unit_id=u.unit_id
                AND a.state IN ('failed','no_request'))",
            )
            .map_err(db)?
            .exists([run_id])
            .map_err(db)?
        {
            return Err(uncertain_history());
        }
        let mut failures = Vec::new();
        {
            let mut query = tx.prepare(
                "SELECT a.request_id,a.unit_id,a.attempt_no,a.state,a.directory,a.request_sha256,
                        a.response_sha256,a.receipt_sha256,u.status,
                        EXISTS(SELECT 1 FROM attempts newer WHERE newer.run_id=a.run_id
                            AND newer.unit_id=a.unit_id AND newer.rowid>a.rowid),
                        b.request_id IS NOT NULL
                 FROM attempts a LEFT JOIN units u ON u.run_id=a.run_id AND u.unit_id=a.unit_id
                 LEFT JOIN batches b ON b.request_id=a.request_id AND b.run_id=a.run_id AND b.unit_id=a.unit_id
                 WHERE a.run_id=?1 ORDER BY a.rowid DESC",
            ).map_err(db)?;
            let mut rows = query.query([run_id]).map_err(db)?;
            while let Some(row) = rows.next().map_err(db)? {
                let attempt = read_attempt(row).map_err(db)?;
                let status: String = row.get(8).map_err(db)?;
                let retried: bool = row.get(9).map_err(db)?;
                let committed: bool = row.get(10).map_err(db)?;
                if committed != (attempt.state == "accepted") {
                    return Err(uncertain_history());
                }
                match (attempt.state.as_str(), status.as_str()) {
                    ("accepted", "confirmed") if !retried => break,
                    ("failed" | "no_request", "pending") => break,
                    ("failed" | "no_request", "failed") if retried => break,
                    ("no_request", "failed") => continue,
                    ("failed", "failed") => {}
                    (
                        "prepared" | "reserved" | "may_send" | "sending" | "sent"
                        | "response_saved" | "unknown",
                        "pending",
                    ) if !retried => continue,
                    _ => return Err(uncertain_history()),
                }
                if !legacy_failure_sent(budget, run_id, &attempt)? {
                    continue;
                }
                failures.push(attempt.unit_id);
                if failures.len() as u64 >= super::MAX_CONSECUTIVE_UNIT_FAILURES {
                    break;
                }
            }
        }
        for unit_id in failures {
            record_failure(&tx, run_id, &unit_id)?;
        }
        tx.commit().map_err(db)
    }
    pub(super) fn consecutive_failures(&self, run_id: &str) -> Result<u64, ProjectError> {
        if !table_exists(&self.connection, "unit_failures")? {
            return Ok(0);
        }
        self.count("SELECT count(*) FROM unit_failures WHERE run_id=?1", run_id)
    }
    pub(super) fn mark_unit_failed(
        &self,
        run_id: &str,
        unit_id: &str,
        code: &str,
        message: &str,
    ) -> Result<(), ProjectError> {
        self.reject_batch(run_id, unit_id, code, message, None)
    }
    pub(super) fn reject_batch(
        &self,
        run_id: &str,
        unit_id: &str,
        code: &str,
        message: &str,
        audit: Option<FailureEvidence<'_>>,
    ) -> Result<(), ProjectError> {
        let unit = self.unit(run_id, unit_id)?;
        let tx = self.transaction()?;
        let mut detail = json!({"unit_id":unit_id,"message":message});
        match audit {
            Some(FailureEvidence::Dispositions(attempt, decisions)) => {
                let saved = self.attempt(run_id, &attempt.request_id)?;
                if saved.unit_id != unit_id
                    || saved.state != "response_saved"
                    || encoded(&saved)? != encoded(attempt)?
                {
                    return Err(invalid("拒绝处置未绑定本次单元的完整回执。"));
                }
                save_dispositions(&tx, run_id, &unit, attempt, decisions, Some(code))?;
            }
            Some(FailureEvidence::UnknownUsage(attempt, receipt_sha256)) => {
                let saved = self.attempt(run_id, &attempt.request_id)?;
                same_attempt(&saved, attempt)?;
                if saved.unit_id != unit_id
                    || matches!(
                        saved.state.as_str(),
                        "accepted" | "no_request" | "response_saved"
                    )
                {
                    return Err(invalid("未知用量与原请求状态不一致。"));
                }
                if saved.state == "failed" {
                    return Ok(());
                }
                if let Some(digest) = receipt_sha256 {
                    detail["unsealed_receipt_sha256"] = json!(digest);
                }
            }
            None => {}
        }
        tx.execute("UPDATE units SET status='failed' WHERE run_id=?1 AND unit_id=?2 AND status!='confirmed'",params![run_id,unit_id]).map_err(db)?;
        let terminal = if code == "COMPILE_NOT_SENT" {
            "no_request"
        } else {
            "failed"
        };
        let request_id: Option<String> = tx.query_row(
            "UPDATE attempts SET state=?3 WHERE run_id=?1 AND unit_id=?2 AND state NOT IN ('accepted','failed','no_request') RETURNING request_id",
            params![run_id,unit_id,terminal], |row| row.get(0),
        ).optional().map_err(db)?;
        if matches!(
            code,
            "COMPILE_BUDGET_STOP" | "COMPILE_SERVICE_STOP" | "COMPILE_CREDENTIAL_ECHO"
        ) {
            tx.execute(
                "UPDATE runs SET error_code=?2,error_message=?3,status=CASE WHEN cancel_requested!=0 THEN status WHEN ?2='COMPILE_BUDGET_STOP' THEN 'budget_stop' ELSE 'failed' END,stage='extracting' WHERE run_id=?1",
                params![run_id, code, message],
            )
            .map_err(db)?;
        }
        if code != "COMPILE_NOT_SENT" {
            record_failure(&tx, run_id, unit_id)?;
        }
        let mut scope = format!("unit:{unit_id}");
        if let Some(request_id) = request_id {
            detail["request_id"] = json!(request_id);
            let occupied: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM issues WHERE run_id=?1 AND scope=?2 AND code=?3
                     AND json_extract(json,'$.detail.request_id') IS NOT ?4)",
                    params![run_id, scope, code, request_id],
                    |row| row.get(0),
                )
                .map_err(db)?;
            if occupied {
                scope = format!("request:{request_id}");
            }
        }
        add_issue(&tx, run_id, &scope, code, &detail)?;
        tx.commit().map_err(db)
    }
    pub(super) fn commit_batch(
        &self,
        run_id: &str,
        unit: &Unit,
        attempt: &Attempt,
        batch: AcceptedBatch,
    ) -> Result<(), ProjectError> {
        self.run_directory(run_id)?;
        if encoded(&self.unit(run_id, &unit.unit_id)?)? != encoded(unit)? {
            return Err(invalid("接受批次的任务输入改变。"));
        }
        let old = self.attempt(run_id, &attempt.request_id)?;
        same_attempt(&old, attempt)?;
        let c = &batch.candidates;
        if c.schema_version != 1
            || c.request_id != attempt.request_id
            || attempt.unit_id != unit.unit_id
            || c.binding.project_id != self.project_id
            || c.binding.source_id != unit.source_id
            || c.binding.content_sha256 != unit.source_sha256
        {
            return Err(invalid("候选批次的请求、项目或来源绑定不符。"));
        }
        let hash=sha256(encoded(&json!({"candidates":c,"allowed_existing_concepts":batch.allowed_existing_concepts,"unit":unit,"request_sha256":attempt.request_sha256}))?.as_bytes());
        let tx = self.transaction()?;
        let prior: Option<String> = tx
            .query_row(
                "SELECT batch_sha256 FROM batches WHERE request_id=?1",
                [&attempt.request_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db)?;
        if let Some(prior) = prior {
            if prior == hash {
                return Ok(());
            }
            return Err(invalid("同一请求已经确认不同候选，拒绝替换。"));
        }
        if old.state == "accepted" || old.state == "failed" || old.response_sha256.is_none() {
            return Err(invalid("请求尚无封存响应或已经终止。"));
        }
        let directory = self.attempt_directory(run_id, &old)?;
        let (_request_guard, request_bytes) =
            artifact(&directory.join("request-body.json"), 256 * 1024)?;
        let (_response_guard, response_bytes) =
            artifact(&directory.join("response.bin"), 16 * 1024 * 1024)?;
        let (_receipt_guard, receipt_bytes) = artifact(&directory.join("receipt.json"), 65536)?;
        if sha256(&request_bytes) != old.request_sha256
            || old.response_sha256.as_deref() != Some(sha256(&response_bytes).as_str())
            || old.receipt_sha256.as_deref() != Some(sha256(&receipt_bytes).as_str())
        {
            return Err(invalid("原请求、原响应或回执未与封存摘要绑定。"));
        }
        let receipt: super::provider::Receipt =
            serde_json::from_slice(&receipt_bytes).map_err(|e| invalid(e.to_string()))?;
        if receipt.schema_version != 1
            || receipt.request_id != attempt.request_id
            || receipt.request_sha256 != old.request_sha256
            || receipt.status != Some(200)
            || receipt.network_attempts != 1
            || !receipt.complete
            || receipt.failure_code.is_some()
            || receipt.response_sha256 != sha256(&response_bytes)
            || receipt.response_bytes != response_bytes.len() as u64
        {
            return Err(invalid("成功候选缺少完整200原传输回执。"));
        }
        let body: Value =
            serde_json::from_slice(&request_bytes).map_err(|e| invalid(e.to_string()))?;
        let content = body["messages"]
            .as_array()
            .and_then(|messages| messages.iter().find(|m| m["role"] == "user"))
            .and_then(|m| m["content"].as_str())
            .ok_or_else(|| invalid("原请求缺输入JSON。"))?;
        let input: Value = serde_json::from_str(content).map_err(|e| invalid(e.to_string()))?;
        let config = self.config(run_id)?;
        let contexts: Vec<ConceptContext> = if uses_compact_wire(config.strategy_version()?) {
            Vec::new()
        } else {
            serde_json::from_value(input["request"]["existing_concepts"].clone())
                .map_err(|e| invalid(e.to_string()))?
        };
        let original_allowed = contexts
            .iter()
            .map(|context| &context.concept)
            .collect::<Vec<_>>();
        if encoded(&original_allowed)? != encoded(&batch.allowed_existing_concepts)? {
            return Err(invalid("接受概念上下文未精确绑定实际请求。"));
        }
        let page = corpus::page_revision(
            &self.project,
            &unit.source_id,
            unit.page_number,
            &unit.page_sha256,
        )?;
        let prepared = super::provider::prepare_with_source_page(
            &self.project_id,
            run_id,
            &attempt.request_id,
            unit,
            &config,
            &contexts,
            &page,
        )?;
        let mut decisions = Vec::new();
        if prepared.body != request_bytes
            || encoded(&super::provider::decode_with_decisions(
                &response_bytes,
                &prepared,
                &attempt.request_id,
                &mut decisions,
            )?)? != encoded(&batch.candidates)?
        {
            return Err(invalid("候选或请求输入不等于原件重验结果。"));
        }
        if page["text"]
            .as_str()
            .and_then(|t| t.get(unit.start_byte..unit.end_byte))
            != Some(unit.text.as_str())
        {
            return Err(invalid("固定证据输入不符合原页正文。"));
        }
        let mut allowed = BTreeMap::new();
        for concept in &batch.allowed_existing_concepts {
            uuid(&concept.concept_id)?;
            let stored: Option<(String, String)> = tx
                .query_row(
                    "SELECT json,sha256 FROM concepts WHERE run_id=?1 AND concept_id=?2",
                    params![run_id, concept.concept_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()
                .map_err(db)?;
            let expected = encoded(concept)?;
            if stored
                .as_ref()
                .is_none_or(|(raw, pin)| raw != &expected || sha256(raw.as_bytes()) != *pin)
                || allowed
                    .insert(concept.concept_id.as_str(), concept)
                    .is_some()
            {
                return Err(invalid("提供的既存概念上下文未与保存身份精确绑定。"));
            }
        }
        let mut concepts = c.concepts.clone();
        for concept in allowed.values() {
            match concepts
                .iter()
                .find(|entry| entry.concept_id == concept.concept_id)
            {
                Some(entry) if encoded(entry)? != encoded(*concept)? => {
                    return Err(invalid("模型不得修改明确提供的既存概念修订。"));
                }
                Some(_) => (),
                None => concepts.push((*concept).clone()),
            }
        }
        let issues = domain::validate_basics(
            &concepts,
            c.evidence.iter().map(|e| e.evidence_id.as_str()),
            &c.atoms.iter().map(|a| &a.atom).collect::<Vec<_>>(),
        );
        if !issues.is_empty()
            || c.atoms.is_empty()
            || c.concepts.len() > 1024
            || c.atoms.len() > 1024
            || c.evidence.len() > 1024
        {
            return Err(error(
                "COMPILE_CANDIDATES",
                "候选结构、修订、明文或引用规则未通过。",
            ));
        }
        let mut evidence_map = BTreeMap::new();
        for evidence in &c.evidence {
            if evidence.unit_id != unit.unit_id
                || evidence.excerpt_start_byte < unit.start_byte
                || evidence.excerpt_end_byte > unit.end_byte
                || evidence.excerpt_start_byte >= evidence.excerpt_end_byte
            {
                return Err(invalid("证据不在本真实来源单元中。"));
            }
            let excerpt = unit
                .text
                .get(
                    evidence.excerpt_start_byte - unit.start_byte
                        ..evidence.excerpt_end_byte - unit.start_byte,
                )
                .ok_or_else(|| invalid("证据不是UTF8字符边界。"))?;
            if excerpt != evidence.quote || sha256(excerpt.as_bytes()) != evidence.excerpt_sha256 {
                return Err(invalid("证据引文或摘要与真实UTF8切片不符。"));
            }
            evidence_map.insert(evidence.evidence_id.as_str(), Uuid::new_v4().to_string());
        }
        let mut concept_map = BTreeMap::new();
        for concept in &concepts {
            if allowed.contains_key(concept.concept_id.as_str()) {
                concept_map.insert(concept.concept_id.as_str(), concept.concept_id.clone());
                continue;
            }
            let id = Uuid::new_v4().to_string();
            let mut saved = concept.clone();
            saved.concept_id = id.clone();
            saved.revision = 1;
            let same_name: i64 = tx
                .query_row(
                    "SELECT count(*) FROM concepts WHERE run_id=?1 AND name=?2",
                    params![run_id, concept.canonical_name],
                    |r| r.get(0),
                )
                .map_err(db)?;
            if same_name > 0 {
                add_issue(
                    &tx,
                    run_id,
                    &format!("concept:{id}"),
                    "CONCEPT_IDENTITY_UNRESOLVED",
                    &json!({"concept_id":id,"canonical_name":concept.canonical_name,"message":"同名不证明同一概念；已保留独立身份，等待语义协调。"}),
                )?;
            }
            let raw = encoded(&saved)?;
            tx.execute(
                "INSERT INTO concepts VALUES(?1,?2,?3,?4,?5,?6,?7)",
                params![
                    run_id,
                    id,
                    attempt.request_id,
                    concept.concept_id,
                    concept.canonical_name,
                    raw,
                    sha256(raw.as_bytes())
                ],
            )
            .map_err(db)?;
            concept_map.insert(concept.concept_id.as_str(), id);
        }
        for e in &c.evidence {
            let id = &evidence_map[e.evidence_id.as_str()];
            let saved = json!({"schema_version":1,"evidence_id":id,"revision":1,"source_id":unit.source_id,"source_sha256":unit.source_sha256,"page_number":unit.page_number,"page_sha256":unit.page_sha256,"unit_id":unit.unit_id,"start_byte":e.excerpt_start_byte,"end_byte":e.excerpt_end_byte,"excerpt_sha256":e.excerpt_sha256,"quote":e.quote,"bbox":unit.bbox,"request_id":attempt.request_id});
            let raw = encoded(&saved)?;
            tx.execute(
                "INSERT INTO evidence VALUES(?1,?2,?3,?4,?5,?6)",
                params![
                    run_id,
                    id,
                    attempt.request_id,
                    e.evidence_id,
                    raw,
                    sha256(raw.as_bytes())
                ],
            )
            .map_err(db)?;
        }
        for candidate in &c.atoms {
            let atom = &candidate.atom;
            if atom.required
                || atom.verification != domain::Verification::Unverified
                || !atom.evidence_links.iter().any(|link| {
                    link.relation == domain::EvidenceRelation::Supports
                        && evidence_map.contains_key(link.evidence_id.as_str())
                })
            {
                return Err(invalid(
                    "模型原子必须保持unverified、required=false和有效supports。",
                ));
            }
            validate_measurement(candidate)?;
            let mut saved = atom.clone();
            saved.atom_id = Uuid::new_v4().to_string();
            saved.revision = 1;
            for id in &mut saved.concept_ids {
                *id = concept_map
                    .get(id.as_str())
                    .ok_or_else(|| invalid("概念身份未解析。"))?
                    .clone();
            }
            for link in &mut saved.evidence_links {
                link.evidence_id = evidence_map
                    .get(link.evidence_id.as_str())
                    .ok_or_else(|| invalid("证据身份未解析。"))?
                    .clone();
            }
            let raw = encoded(&saved)?;
            let measurement = encoded(&candidate.measurement)?;
            tx.execute(
                "INSERT INTO atoms VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                params![
                    run_id,
                    saved.atom_id,
                    attempt.request_id,
                    atom.atom_id,
                    raw,
                    sha256(raw.as_bytes()),
                    measurement,
                    sha256(measurement.as_bytes())
                ],
            )
            .map_err(db)?;
            for concept in &saved.concept_ids {
                tx.execute(
                    "INSERT INTO atom_concepts VALUES(?1,?2,?3)",
                    params![run_id, saved.atom_id, concept],
                )
                .map_err(db)?;
            }
            if matches!(
                prepared.strategy_version,
                PRECISE_REQUEST_STRATEGY
                    | ANCHOR_REQUEST_STRATEGY
                    | COMPACT_REQUEST_STRATEGY
                    | SENTENCE_REQUEST_STRATEGY
                    | INDEXED_REQUEST_STRATEGY
            ) && saved
                .evidence_links
                .iter()
                .any(|link| link.relation == domain::EvidenceRelation::Refutes)
            {
                add_issue(
                    &tx,
                    run_id,
                    &format!("atom:{}", saved.atom_id),
                    "ATOM_REFUTATION_UNRESOLVED",
                    &json!({"atom_id":saved.atom_id,"source_id":unit.source_id,"page_number":unit.page_number,"message":"原子同时有支持和反证依据，须独立核对其条件与结论；不能视为已解决。"}),
                )?;
            }
        }
        save_dispositions(&tx, run_id, unit, attempt, &decisions, None)?;
        tx.execute(
            "UPDATE runs SET ir_revision=ir_revision+1 WHERE run_id=?1",
            [run_id],
        )
        .map_err(db)?;
        let revision: i64 = tx
            .query_row(
                "SELECT ir_revision FROM runs WHERE run_id=?1",
                [run_id],
                |r| r.get(0),
            )
            .map_err(db)?;
        tx.execute(
            "INSERT INTO batches VALUES(?1,?2,?3,?4,?5)",
            params![attempt.request_id, run_id, unit.unit_id, hash, revision],
        )
        .map_err(db)?;
        tx.execute(
            "UPDATE attempts SET state='accepted' WHERE request_id=?1",
            [&attempt.request_id],
        )
        .map_err(db)?;
        tx.execute(
            "UPDATE units SET status='confirmed' WHERE run_id=?1 AND unit_id=?2",
            params![run_id, unit.unit_id],
        )
        .map_err(db)?;
        clear_failures(&tx, run_id)?;
        tx.commit().map_err(db)
    }
    pub(super) fn query(
        &self,
        run_id: &str,
        kind: &str,
        offset: u64,
        limit: u32,
        search: &str,
    ) -> Result<Value, ProjectError> {
        self.read_snapshot()?
            .query(run_id, kind, offset, limit, search)
    }
    fn query_in(
        &self,
        snapshot: &ReadSnapshot<'_>,
        run_id: &str,
        kind: &str,
        offset: u64,
        limit: u32,
        search: &str,
    ) -> Result<Value, ProjectError> {
        let connection = snapshot.connection();
        self.run_directory_in(connection, run_id)?;
        if !(1..=50).contains(&limit) || search.len() > 4096 {
            return Err(error(
                "COMPILE_QUERY",
                "查询须分页1至50项，搜索词不超过4096字节。",
            ));
        }
        snapshot.verify_dispositions(run_id)?;
        if matches!(kind, "pages" | "units" | "failed_units") {
            if !search.is_empty() {
                return Err(error("COMPILE_QUERY", "物理范围分页不提供全文搜索。"));
            }
            snapshot.verify_page_states(run_id)?;
            if kind == "failed_units" {
                return failed_units(connection, run_id, offset, limit);
            }
            return self.scope_query_in(connection, run_id, kind, offset, limit);
        }
        let table = match kind {
            "concepts" => "concepts",
            "atoms" => "atoms",
            "evidence" => "evidence",
            "issues" => "issues",
            "dispositions" if table_exists(connection, "dispositions")? => "dispositions",
            "dispositions" => {
                return Ok(
                    json!({"schema_version":1,"run_id":run_id,"kind":kind,"offset":offset,"limit":limit,"total":0,"items":[]}),
                );
            }
            _ => return Err(error("COMPILE_QUERY", "查询类型不受支持。")),
        };
        let sql = format!(
            "SELECT count(*) FROM {table} WHERE run_id=?1 AND instr(lower(json),lower(?2))>0"
        );
        let total: i64 = connection
            .query_row(&sql, params![run_id, search], |r| r.get(0))
            .map_err(db)?;
        let order = match kind {
            "concepts" => "concept_id",
            "atoms" => "atom_id",
            "evidence" => "evidence_id",
            "dispositions" => "request_id,ordinal",
            _ => "issue_id",
        };
        let columns = if kind == "atoms" {
            "json,sha256,measurement_json,measurement_sha256"
        } else {
            "json,sha256,'null','unused'"
        };
        // Atom rows are append-only. Their rowid preserves candidate order inside
        // a unit; source/page/unit keys also keep retries from changing the order.
        // Legacy queries retain their original UUID ordering and stored bytes.
        let sql = if kind == "atoms"
            && matches!(
                self.config_in(connection, run_id)?.strategy_version()?,
                PRECISE_REQUEST_STRATEGY
                    | ANCHOR_REQUEST_STRATEGY
                    | COMPACT_REQUEST_STRATEGY
                    | SENTENCE_REQUEST_STRATEGY
                    | INDEXED_REQUEST_STRATEGY
            ) {
            "SELECT atoms.json,atoms.sha256,atoms.measurement_json,atoms.measurement_sha256
             FROM atoms
             JOIN attempts ON atoms.run_id=attempts.run_id AND atoms.request_id=attempts.request_id
             JOIN units ON attempts.run_id=units.run_id AND attempts.unit_id=units.unit_id
             JOIN sources ON units.run_id=sources.run_id AND units.source_id=sources.source_id
             WHERE atoms.run_id=?1 AND instr(lower(atoms.json),lower(?2))>0
             ORDER BY sources.ordinal,units.page_number,units.ordinal,atoms.rowid LIMIT ?3 OFFSET ?4"
                .to_string()
        } else {
            format!(
                "SELECT {columns} FROM {table} WHERE run_id=?1 AND instr(lower(json),lower(?2))>0 ORDER BY {order} LIMIT ?3 OFFSET ?4"
            )
        };
        let mut query = connection.prepare(&sql).map_err(db)?;
        let mut items = vec![];
        for row in query
            .query_map(params![run_id, search, limit, integer(offset)?], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })
            .map_err(db)?
        {
            let (raw, hash, measurement, measurement_sha) = row.map_err(db)?;
            if sha256(raw.as_bytes()) != hash {
                return Err(invalid("保存IR对象的字节摘要不符。"));
            }
            let mut value: Value = decode(&raw)?;
            if kind == "atoms" {
                value["measurement"] = pinned(&measurement, &measurement_sha)?;
            }
            items.push(value);
        }
        Ok(
            json!({"schema_version":1,"run_id":run_id,"kind":kind,"offset":offset,"limit":limit,"total":total,"items":items}),
        )
    }
    fn scope_query_in(
        &self,
        connection: &Connection,
        run_id: &str,
        kind: &str,
        offset: u64,
        limit: u32,
    ) -> Result<Value, ProjectError> {
        let mut items = Vec::with_capacity(limit as usize);
        let total;
        if kind == "pages" {
            let sentence_boundaries =
                uses_sentence_boundaries(self.config_in(connection, run_id)?.strategy_version()?);
            let sources = self.sources_in(connection, run_id)?;
            total = sources.iter().try_fold(0u64, |n, source| {
                n.checked_add(u64::from(source.physical_pages))
                    .ok_or_else(|| invalid("物理范围计数溢出。"))
            })?;
            let mut skip = offset;
            for source in sources {
                let count = u64::from(source.physical_pages);
                if skip >= count {
                    skip -= count;
                    continue;
                }
                let first = skip as u32 + 1;
                skip = 0;
                for number in first..=source.physical_pages {
                    let in_scope = source.contains_page(number);
                    let status = if in_scope {
                        "unprepared"
                    } else {
                        "out_of_scope"
                    };
                    items.push(
                        json!({"source_id":source.source_id,"source_sha256":source.source_sha256,
                        "page_number":number,"page_sha256":null,"in_scope":in_scope,"status":status,
                        "units_total":0,"units_confirmed":0,"units_failed":0,"source_issues":[]}),
                    );
                    if items.len() == limit as usize {
                        break;
                    }
                }
                if items.len() == limit as usize {
                    break;
                }
            }
            let mut saved = connection.prepare(
                "SELECT wanted.key,p.page_sha256,p.status,p.issues_json,
                        count(DISTINCT u.unit_id),count(DISTINCT u.unit_id) FILTER(WHERE u.status='confirmed'),
                        count(DISTINCT u.unit_id) FILTER(WHERE u.status='failed'),
                        json_group_array(json(i.json) ORDER BY a.request_id) FILTER(WHERE i.issue_id IS NOT NULL)
                 FROM json_each(?2) wanted CROSS JOIN pages p
                 LEFT JOIN units u ON u.run_id=p.run_id AND u.source_id=p.source_id AND u.page_number=p.page_number
                 LEFT JOIN attempts a ON a.run_id=u.run_id AND a.unit_id=u.unit_id AND a.state='accepted'
                 LEFT JOIN issues i ON i.run_id=a.run_id AND i.scope='request:'||a.request_id AND i.code='COMPILE_PARTIAL_REJECTION'
                 WHERE p.run_id=?1 AND p.source_id=json_extract(wanted.value,'$.source_id')
                    AND p.page_number=json_extract(wanted.value,'$.page_number') GROUP BY wanted.key",
            ).map_err(db)?;
            let mut rows = saved.query(params![run_id, encoded(&items)?]).map_err(db)?;
            while let Some(row) = rows.next().map_err(db)? {
                let item = items
                    .get_mut(row.get::<_, u32>(0).map_err(db)? as usize)
                    .ok_or_else(|| invalid("物理页分页序号无效。"))?;
                if item["in_scope"] != true {
                    return Err(invalid("固定范围外出现已准备页。"));
                }
                let status: String = row.get(2).map_err(db)?;
                let units: i64 = row.get(4).map_err(db)?;
                if !corpus::valid_page_status(&status) || (status == "blank" && units != 0) {
                    return Err(invalid("范围内保存的页状态或空白页单元数无效。"));
                }
                item["page_sha256"] = json!(row.get::<_, String>(1).map_err(db)?);
                item["status"] = json!(status);
                item["units_total"] = json!(units);
                item["units_confirmed"] = json!(row.get::<_, i64>(5).map_err(db)?);
                item["units_failed"] = json!(row.get::<_, i64>(6).map_err(db)?);
                let issues: Value = decode(&row.get::<_, String>(3).map_err(db)?)?;
                if sentence_boundaries {
                    if !issues["source_issues"].is_array() || !issues["compile_issues"].is_array() {
                        return Err(invalid("固定页缺少原页或编译切分问题清单。"));
                    }
                    item["source_issues"] = issues["source_issues"].clone();
                    item["compile_issues"] = issues["compile_issues"].clone();
                } else if issues.is_array() {
                    item["source_issues"] = issues;
                } else {
                    return Err(invalid("固定页问题清单不是数组。"));
                }
                let partial: Vec<Value> = decode(&row.get::<_, String>(7).map_err(db)?)?;
                if !partial.is_empty() {
                    item["partial_rejections"] = Value::Array(partial);
                }
            }
        } else {
            total = self.count_in(
                connection,
                "SELECT count(*) FROM units WHERE run_id=?1",
                run_id,
            )?;
            let mut query=connection.prepare("SELECT u.unit_json,u.unit_sha256,u.status FROM units u JOIN sources s ON s.run_id=u.run_id AND s.source_id=u.source_id WHERE u.run_id=?1 ORDER BY s.ordinal,u.page_number,u.ordinal LIMIT ?2 OFFSET ?3").map_err(db)?;
            for row in query
                .query_map(params![run_id, limit, integer(offset)?], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                })
                .map_err(db)?
            {
                let (raw, hash, status) = row.map_err(db)?;
                let unit: Unit = pinned(&raw, &hash)?;
                items.push(json!({"unit_id":unit.unit_id,"source_id":unit.source_id,"source_sha256":unit.source_sha256,"page_number":unit.page_number,"page_sha256":unit.page_sha256,"start_byte":unit.start_byte,"end_byte":unit.end_byte,"excerpt_sha256":sha256(unit.text.as_bytes()),"status":status,"issue_codes":unit.issue_codes}));
            }
        }
        Ok(
            json!({"schema_version":1,"run_id":run_id,"kind":kind,"offset":offset,"limit":limit,"total":total,"items":items}),
        )
    }
    pub(super) fn evidence(&self, run_id: &str, id: &str) -> Result<Value, ProjectError> {
        self.verify()?;
        self.evidence_in(&self.connection, run_id, id)
    }
    fn evidence_in(
        &self,
        connection: &Connection,
        run_id: &str,
        id: &str,
    ) -> Result<Value, ProjectError> {
        self.run_directory_in(connection, run_id)?;
        uuid(id)?;
        let (raw, hash): (String, String) = connection
            .query_row(
                "SELECT json,sha256 FROM evidence WHERE run_id=?1 AND evidence_id=?2",
                params![run_id, id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db)?
            .ok_or_else(|| error("COMPILE_EVIDENCE_NOT_FOUND", "证据身份不在本运行中。"))?;
        if sha256(raw.as_bytes()) != hash {
            return Err(invalid("保存证据摘要不符。"));
        }
        decode(&raw)
    }
    pub(super) fn context_concepts(
        &self,
        run_id: &str,
        text: &str,
        limit: usize,
    ) -> Result<Vec<ConceptContext>, ProjectError> {
        self.run_directory(run_id)?;
        if !(1..=16).contains(&limit) {
            return Err(error("COMPILE_CONTEXT", "最多提供16项已有概念上下文。"));
        }
        let mut query=self.connection.prepare("SELECT concept_id,json,sha256 FROM concepts WHERE run_id=?1 AND instr(lower(?2),lower(name))>0 ORDER BY concept_id LIMIT ?3").map_err(db)?;
        let mut contexts = vec![];
        for row in query
            .query_map(params![run_id, text, integer(limit as u64)?], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(db)?
        {
            let (id, raw, hash) = row.map_err(db)?;
            if sha256(raw.as_bytes()) != hash {
                return Err(invalid("概念上下文字节摘要改变。"));
            }
            let concept = decode(&raw)?;
            let mut atoms=self.connection.prepare("SELECT a.json,a.sha256 FROM atoms a JOIN atom_concepts ac ON ac.run_id=a.run_id AND ac.atom_id=a.atom_id WHERE ac.run_id=?1 AND ac.concept_id=?2 ORDER BY a.atom_id LIMIT 3").map_err(db)?;
            let mut sample_atoms = vec![];
            for atom in atoms
                .query_map(params![run_id, id], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })
                .map_err(db)?
            {
                let (raw, hash) = atom.map_err(db)?;
                if sha256(raw.as_bytes()) != hash {
                    return Err(invalid("原子上下文摘要改变。"));
                }
                sample_atoms.push(decode(&raw)?);
            }
            contexts.push(ConceptContext {
                concept,
                sample_atoms,
            });
        }
        Ok(contexts)
    }
}

fn read_attempt(row: &rusqlite::Row<'_>) -> rusqlite::Result<Attempt> {
    Ok(Attempt {
        request_id: row.get(0)?,
        unit_id: row.get(1)?,
        attempt_no: row.get(2)?,
        state: row.get(3)?,
        directory: PathBuf::from(row.get::<_, String>(4)?),
        request_sha256: row.get(5)?,
        response_sha256: row.get(6)?,
        receipt_sha256: row.get(7)?,
    })
}
fn same_attempt(old: &Attempt, new: &Attempt) -> Result<(), ProjectError> {
    if old.request_id != new.request_id
        || old.unit_id != new.unit_id
        || old.attempt_no != new.attempt_no
        || old.directory != new.directory
        || old.request_sha256 != new.request_sha256
    {
        return Err(invalid("持久请求身份、目录或正文摘要变化。"));
    }
    Ok(())
}
fn artifact(path: &Path, limit: u64) -> Result<(File, Vec<u8>), ProjectError> {
    project::check_components(path)?;
    identity(path)?;
    let mut guard = project::read_guard(path)?;
    let before = guard.metadata().map_err(|e| ProjectError::io(path, e))?;
    if before.len() > limit {
        return Err(invalid("单请求原件超出边界，不读取或截断。"));
    }
    let handle =
        same_file::Handle::from_file(guard.try_clone().map_err(|e| ProjectError::io(path, e))?)
            .map_err(|e| ProjectError::io(path, e))?;
    let mut bytes = vec![];
    (&mut guard)
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| ProjectError::io(path, e))?;
    let after = guard.metadata().map_err(|e| ProjectError::io(path, e))?;
    if bytes.len() as u64 != before.len()
        || before.len() != after.len()
        || before.modified().ok() != after.modified().ok()
        || handle != same_file::Handle::from_path(path).map_err(|e| ProjectError::io(path, e))?
    {
        return Err(invalid("单请求原件在读取期间变化。"));
    }
    identity(path)?;
    Ok((guard, bytes))
}
fn validate_measurement(
    candidate: &crate::extraction_model::CandidateAtom,
) -> Result<(), ProjectError> {
    use domain::ValueStatus;
    let atom = &candidate.atom;
    let plain = |s: &str| domain::nonempty(s) && domain::plain_text(s);
    if atom.kind == domain::AtomKind::ComparisonValue && candidate.measurement.is_none() {
        return Err(invalid("数值原子缺measurement。"));
    }
    if let Some(m) = &candidate.measurement {
        if m.value_status != atom.value_status {
            return Err(invalid("measurement状态不符。"));
        }
        match m.value_status {
            ValueStatus::Known
                if !m.value.as_deref().is_some_and(&plain)
                    || !m.unit.as_deref().is_some_and(&plain) =>
            {
                return Err(invalid("known数值或单位不是非空明文。"));
            }
            ValueStatus::Unknown if m.value.is_some() => {
                return Err(invalid("unknown数值必须为null。"));
            }
            ValueStatus::NotApplicable if m.value.is_some() || m.unit.is_some() => {
                return Err(invalid("not_applicable数值和单位须为null。"));
            }
            _ => (),
        }
        if m.unit
            .as_ref()
            .is_some_and(|s| !plain(s) || !atom.qualifiers.contains(s))
            || m.conditions
                .iter()
                .any(|s| !plain(s) || !atom.qualifiers.contains(s))
        {
            return Err(invalid("测量单位或条件未完整保留在限定信息中。"));
        }
    }
    Ok(())
}

fn rejected_request_code(
    query: &mut rusqlite::Statement<'_>,
    run: &str,
    unit: &str,
    request: &str,
) -> Result<String, ProjectError> {
    let mut rows = query.query(params![run, unit, request]).map_err(db)?;
    let mut found = None;
    while let Some(row) = rows.next().map_err(db)? {
        let issue: Value = pinned(
            &row.get::<_, String>(3).map_err(db)?,
            &row.get::<_, String>(4).map_err(db)?,
        )?;
        if issue["detail"]["request_id"] != request {
            continue;
        }
        if issue["issue_id"] != row.get::<_, String>(0).map_err(db)?
            || issue["scope"] != row.get::<_, String>(1).map_err(db)?
            || issue["code"] != row.get::<_, String>(2).map_err(db)?
        {
            return Err(invalid("拒绝请求的问题记录与索引不一致。"));
        }
        let code = rejected_issue_code(&issue, request, unit)
            .ok_or_else(|| invalid("拒绝请求的问题记录绑定无效。"))?;
        if found.replace(code.to_owned()).is_some() {
            return Err(invalid("拒绝请求有多个失败记录。"));
        }
    }
    found.ok_or_else(|| invalid("全部拒绝的处置缺少对应请求的失败记录。"))
}

fn save_dispositions(
    tx: &Transaction<'_>,
    run_id: &str,
    unit: &Unit,
    attempt: &Attempt,
    decisions: &[Option<Value>],
    batch_failure: Option<&str>,
) -> Result<(), ProjectError> {
    if decisions.is_empty() {
        return Ok(());
    }
    if !has_disposition_pins(tx)? {
        tx.execute_batch(DISPOSITION_PINS).map_err(db)?;
    }
    tx.execute_batch("CREATE TABLE IF NOT EXISTS dispositions(
        run_id TEXT NOT NULL REFERENCES runs(run_id),request_id TEXT NOT NULL REFERENCES attempts(request_id),
        ordinal INTEGER NOT NULL CHECK(ordinal>0),atom_id TEXT,json TEXT NOT NULL,sha256 TEXT NOT NULL,
        PRIMARY KEY(run_id,request_id,ordinal),UNIQUE(run_id,atom_id),FOREIGN KEY(run_id,atom_id) REFERENCES atoms(run_id,atom_id))").map_err(db)?;
    let mut accepted = 0;
    let mut rejected = Vec::new();
    let mut digests = String::new();
    for (index, decision) in decisions.iter().enumerate() {
        let ordinal = index + 1;
        let rejection = decision.clone().or_else(|| {
            batch_failure.map(|code| json!({"code":code,"reason":"候选批次校验失败，未录入。"}))
        });
        let (local_id, atom_id) = if rejection.is_some() {
            rejected.push(ordinal);
            (None, None)
        } else {
            accepted += 1;
            let local_id = format!("compact-atom-{accepted}");
            let atom_id: String = tx
                .query_row(
                    "SELECT atom_id FROM atoms WHERE run_id=?1 AND request_id=?2 AND local_id=?3",
                    params![run_id, attempt.request_id, local_id],
                    |row| row.get(0),
                )
                .map_err(db)?;
            (Some(local_id), Some(atom_id))
        };
        // A missing support link makes no assertion about an anchor's location.
        let evidence_location = if decision
            .as_ref()
            .is_some_and(|item| item["code"] == "COMPILE_EVIDENCE")
        {
            "invalid"
        } else if rejection.is_some() {
            "not_confirmed"
        } else {
            "located"
        };
        let raw = encoded(&json!({
            "schema_version":1,"run_id":run_id,"unit_id":unit.unit_id,"source_id":unit.source_id,
            "source_sha256":unit.source_sha256,"page_number":unit.page_number,"page_sha256":unit.page_sha256,
            "request_id":attempt.request_id,"request_sha256":attempt.request_sha256,"response_sha256":attempt.response_sha256,
            "attempt_no":attempt.attempt_no,"original_ordinal":ordinal,"original_count":decisions.len(),
            "disposition":if rejection.is_some() {"rejected"} else {"accepted"},"rejection":rejection,
            "local_id":local_id,"atom_id":atom_id,"evidence_location":evidence_location,
            "semantic_status":"unverified"
        }))?;
        let digest = sha256(raw.as_bytes());
        digests.push_str(&digest);
        tx.execute(
            "INSERT INTO dispositions VALUES(?1,?2,?3,?4,?5,?6)",
            params![
                run_id,
                attempt.request_id,
                ordinal as i64,
                atom_id,
                raw,
                digest
            ],
        )
        .map_err(db)?;
    }
    if tx
        .execute(
            "UPDATE attempts SET disposition_count=?3,disposition_rejected=?4,disposition_sha256=?5
         WHERE run_id=?1 AND request_id=?2 AND disposition_count IS NULL",
            params![
                run_id,
                attempt.request_id,
                decisions.len() as i64,
                rejected.len() as i64,
                sha256(digests.as_bytes())
            ],
        )
        .map_err(db)?
        != 1
    {
        return Err(invalid("本次请求处置组无法唯一封存。"));
    }
    if accepted > 0 && !rejected.is_empty() {
        let count = |code: &str| {
            decisions
                .iter()
                .flatten()
                .filter(|item| item["code"] == code)
                .count()
        };
        let message = format!(
            "物理页 {} 共 {} 条候选，未录入 {} 条（缺少支持证据 {} 条，证据定位无效 {} 条）。原始序号 {:?}。已录入候选仍待语义核对。",
            unit.page_number,
            decisions.len(),
            rejected.len(),
            count("EXTRACT_SUPPORT"),
            count("COMPILE_EVIDENCE"),
            rejected
        );
        add_issue(
            tx,
            run_id,
            &format!("request:{}", attempt.request_id),
            PARTIAL_REJECTION,
            &json!({
                "request_id":attempt.request_id,"unit_id":unit.unit_id,"source_id":unit.source_id,"page_number":unit.page_number,
                "page_sha256":unit.page_sha256,"rejected_ordinals":rejected,
                "message":message
            }),
        )?;
    }
    Ok(())
}

/// Show only failures still affecting the current task. A previous attempt's
/// issue can remain after retry, so matching the unit alone is insufficient.
fn failed_units(
    dbh: &Connection,
    run: &str,
    offset: u64,
    limit: u32,
) -> Result<Value, ProjectError> {
    let total: i64 = dbh
        .query_row(
            "SELECT count(*) FROM units WHERE run_id=?1 AND status='failed'",
            [run],
            |r| r.get(0),
        )
        .map_err(db)?;
    let mut query = dbh
        .prepare(
            "SELECT u.unit_json,u.unit_sha256,u.unit_id,u.source_id,u.page_number,
                (SELECT a.request_id FROM attempts a WHERE a.run_id=u.run_id AND a.unit_id=u.unit_id
                 ORDER BY a.attempt_no DESC LIMIT 1)
         FROM units u JOIN sources s USING(run_id,source_id)
         WHERE u.run_id=?1 AND u.status='failed'
         ORDER BY s.ordinal,u.page_number,u.ordinal LIMIT ?2 OFFSET ?3",
        )
        .map_err(db)?;
    let mut issues = dbh
        .prepare(
            "SELECT json,sha256 FROM issues WHERE run_id=?1 AND scope IN (?2,?3) ORDER BY issue_id",
        )
        .map_err(db)?;
    let mut rows = query
        .query(params![run, limit, integer(offset)?])
        .map_err(db)?;
    let mut items = Vec::new();
    while let Some(row) = rows.next().map_err(db)? {
        let unit: Unit = pinned(
            &row.get::<_, String>(0).map_err(db)?,
            &row.get::<_, String>(1).map_err(db)?,
        )?;
        if unit.unit_id != row.get::<_, String>(2).map_err(db)?
            || unit.source_id != row.get::<_, String>(3).map_err(db)?
            || unit.page_number != row.get::<_, u32>(4).map_err(db)?
        {
            return Err(invalid("失败片段与固定页不一致。"));
        }
        let mut codes = BTreeSet::new();
        let latest = row.get::<_, Option<String>>(5).map_err(db)?;
        if let Some(request) = &latest {
            let mut matching = issues
                .query(params![
                    run,
                    format!("unit:{}", unit.unit_id),
                    format!("request:{request}")
                ])
                .map_err(db)?;
            while let Some(issue) = matching.next().map_err(db)? {
                let detail: Value = pinned(
                    &issue.get::<_, String>(0).map_err(db)?,
                    &issue.get::<_, String>(1).map_err(db)?,
                )?;
                if let Some(code) = rejected_issue_code(&detail, &request, &unit.unit_id) {
                    codes.insert(code.to_owned());
                }
            }
        }
        items.push(json!({"source_id":unit.source_id,"page_number":unit.page_number,"unit_id":unit.unit_id,"request_id":latest,"codes":codes}));
    }
    Ok(
        json!({"schema_version":1,"run_id":run,"kind":"failed_units","offset":offset,"limit":limit,"total":total,"items":items}),
    )
}

fn add_issue(
    tx: &Transaction<'_>,
    run_id: &str,
    scope: &str,
    code: &str,
    value: &Value,
) -> Result<(), ProjectError> {
    let id = Uuid::new_v4().to_string();
    let raw = encoded(
        &json!({"issue_id":id,"scope":scope,"code":code,"detail":value,"resolution":"pending"}),
    )?;
    tx.execute(
        "INSERT OR IGNORE INTO issues VALUES(?1,?2,?3,?4,?5,?6)",
        params![id, run_id, scope, code, raw, sha256(raw.as_bytes())],
    )
    .map_err(db)?;
    Ok(())
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
