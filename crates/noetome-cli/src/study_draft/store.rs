use super::*;
use rusqlite::{TransactionBehavior, params};

pub(super) fn create(work: &Path, roots: &[PathBuf], input: Snapshot) -> Result<Value> {
    create_with(work, roots, input, |stage| open(stage)?.status())
}

pub(super) fn create_with(
    work: &Path,
    roots: &[PathBuf],
    input: Snapshot,
    finish: impl FnOnce(&Path) -> Result<Value>,
) -> Result<Value> {
    files::publish(work, roots, |stage| {
        let raw = serde_json::to_vec(&input)?;
        let job = uuid::Uuid::new_v4().to_string();
        let pin = hash(&[job.as_bytes(), &raw].concat());
        files::write(&stage.join("draft.v1"), pin.as_bytes())?;
        let db = Connection::open(stage.join("draft.sqlite"))?;
        db.execute_batch("PRAGMA user_version=1; PRAGMA application_id=1314145329;
            CREATE TABLE projection(singleton INTEGER PRIMARY KEY CHECK(singleton=1),job TEXT NOT NULL,input BLOB NOT NULL,revision INTEGER NOT NULL,head TEXT NOT NULL) STRICT;
            CREATE TABLE events(revision INTEGER PRIMARY KEY,action TEXT NOT NULL,response BLOB NOT NULL,head TEXT NOT NULL) STRICT;")?;
        db.execute(
            "INSERT INTO projection VALUES(1,?,?,0,?)",
            params![job, raw, pin],
        )?;
        drop(db);
        finish(stage)
    })
}

fn connection(work: &Path, write: bool) -> Result<(Connection, String)> {
    let root = files::directory(work)?;
    let pin = String::from_utf8(files::read(&root.join("draft.v1"), 64)?)?;
    check(
        pin.len() == 64 && pin.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "工作目录指纹无效",
    )?;
    let path = root.join("draft.sqlite");
    check(files::regular(&path)? <= 32 << 20, "投影库超限")?;
    for suffix in ["-journal", "-wal", "-shm"] {
        let side = root.join(format!("draft.sqlite{suffix}"));
        if side.symlink_metadata().is_ok() {
            files::regular(&side)?;
        }
    }
    let flags = if write {
        OpenFlags::SQLITE_OPEN_READ_WRITE
    } else {
        OpenFlags::SQLITE_OPEN_READ_ONLY
    };
    let db = Connection::open_with_flags(path, flags | OpenFlags::SQLITE_OPEN_NOFOLLOW)?;
    Ok((db, pin))
}

fn verify_version(db: &Connection) -> Result<()> {
    check(
        db.query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0))? == 1
            && db.query_row("PRAGMA application_id", [], |row| row.get::<_, u32>(0))? == 1314145329,
        "不支持的投影版本",
    )
}

fn connect(work: &Path, write: bool) -> Result<(Connection, String)> {
    let (db, pin) = connection(work, write)?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA temp_store=MEMORY;")?;
    verify_version(&db)?;
    Ok((db, pin))
}

pub(super) struct Pause {
    pub job: String,
    pub revision: i64,
    pub paused: bool,
}

fn legacy_pause(work: &Path) -> Result<bool> {
    let path = work.join("live.pause");
    match path.symlink_metadata() {
        Ok(_) => {
            check(files::regular(&path)? == 0, "暂停标记已改变")?;
            Ok(true)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

fn control(db: &Connection, legacy: bool, requesting: bool) -> Result<Pause> {
    let job = db.query_row("SELECT job FROM projection WHERE singleton=1", [], |row| {
        row.get(0)
    })?;
    if !db.table_exists(None, "live_control")? {
        return Ok(Pause {
            job,
            revision: i64::from(legacy),
            paused: legacy,
        });
    }
    check(
        !legacy || requesting,
        "新旧暂停记录并存，请停用旧版并重新 pause 后核对",
    )?;
    let (revision, paused): (i64, u8) = db.query_row(
        "SELECT revision,paused FROM live_control WHERE singleton=1",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    check(revision > 0 && paused <= 1, "暂停记录无效")?;
    Ok(Pause {
        job,
        revision,
        paused: paused == 1,
    })
}

pub(super) fn pause_state(work: &Path) -> Result<Pause> {
    let (mut db, _) = connection(work, false)?;
    db.busy_timeout(std::time::Duration::ZERO)?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA temp_store=MEMORY;")?;
    let transaction = db.transaction()?;
    verify_version(&transaction)?;
    control(&transaction, legacy_pause(work)?, false)
}

pub(super) fn change_pause(work: &Path, job: &str, resume: Option<i64>) -> Result<i64> {
    let (mut db, _) = connect(work, true)?;
    let transaction = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let legacy = legacy_pause(work)?;
    let current = control(&transaction, legacy, resume.is_none())?;
    check(current.job == job, "暂停作业已变化")?;
    if let Some(expected) = resume {
        check(current.revision == expected, "暂停版本已变化，请重新确认")?;
        if !current.paused {
            return Ok(expected);
        }
    }
    let next = current.revision.checked_add(1).ok_or("暂停版本已耗尽")?;
    transaction.execute_batch(
        "CREATE TABLE IF NOT EXISTS live_control(
            singleton INTEGER PRIMARY KEY CHECK(singleton=1),
            revision INTEGER NOT NULL CHECK(revision>0),
            paused INTEGER NOT NULL CHECK(paused IN (0,1))
        ) STRICT;",
    )?;
    let changed = transaction.execute(
        "INSERT INTO live_control VALUES(1,?,?) ON CONFLICT(singleton) DO UPDATE
         SET revision=excluded.revision,paused=excluded.paused WHERE live_control.revision=?",
        params![next, resume.is_none(), current.revision],
    )?;
    check(changed == 1, "暂停版本已变化，请重新确认")?;
    transaction.commit()?;
    if legacy {
        fs::remove_file(work.join("live.pause"))?;
    }
    Ok(next)
}

fn initial(input: Snapshot, job: String, pin: String) -> Result<State> {
    let batches = review::batches(&input)?;
    Ok(State {
        chapter: chapter::bind(&input)?,
        input,
        job,
        head: pin,
        revision: 0,
        batches,
        reviewed: 0,
        support: Default::default(),
        sections: None,
        edition: None,
        reading: BTreeSet::new(),
        claims: BTreeMap::new(),
        risks: BTreeMap::new(),
        coordination: None,
        previous: Vec::new(),
        roots: BTreeMap::new(),
        holds: BTreeSet::new(),
        plan: None,
    })
}

pub(super) fn authorized(work: &Path, input: Snapshot) -> Result<State> {
    let (db, pin) = connect(work, false)?;
    let (job, bytes): (String, Vec<u8>) = db.query_row(
        "SELECT job,input FROM projection WHERE singleton=1",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let id = uuid::Uuid::parse_str(&job)?;
    check(
        id.get_version_num() == 4
            && id.to_string() == job
            && bytes == serde_json::to_vec(&input)?
            && hash(&[job.as_bytes(), &bytes].concat()) == pin,
        "工作库作业或输入与核准的双运行原件不符",
    )?;
    initial(input, job, pin)
}

fn replay(db: &Connection, pin: String) -> Result<State> {
    let (job, raw, revision, head): (String, Vec<u8>, u32, String) = db.query_row(
        "SELECT job,input,revision,head FROM projection WHERE singleton=1",
        [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    )?;
    check(
        hash(&[job.as_bytes(), &raw].concat()) == pin,
        "输入快照指纹不符",
    )?;
    let mut state = initial(serde_json::from_slice(&raw)?, job, pin)?;
    if state.chapter.is_some() {
        // Snapshot also reads older, extensible inputs. For a bundled example
        // no unknown JSON field may disappear during typed deserialization.
        check(
            raw == serde_json::to_vec(&state.input)?,
            "样例输入含非标准字段或编码",
        )?;
    }
    let mut statement =
        db.prepare("SELECT revision,action,response,head FROM events ORDER BY revision")?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        state.process(&row.get::<_, String>(1)?, &row.get::<_, Vec<u8>>(2)?)?;
        check(
            row.get::<_, u32>(0)? == state.revision && row.get::<_, String>(3)? == state.head,
            "事件顺序或指纹不符",
        )?;
    }
    check(
        state.revision == revision && state.head == head,
        "投影事件不完整",
    )?;
    Ok(state)
}

pub(super) fn open(work: &Path) -> Result<State> {
    let (mut db, pin) = connect(work, false)?;
    let transaction = db.transaction()?;
    replay(&transaction, pin)
}

pub(super) fn append(work: &Path, action: &str, bytes: &[u8]) -> Result<Value> {
    append_at(work, action, bytes, None)
}

pub(super) fn append_at(
    work: &Path,
    action: &str,
    bytes: &[u8],
    expected: Option<&str>,
) -> Result<Value> {
    let (mut db, pin) = connect(work, true)?;
    let transaction = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut state = replay(&transaction, pin)?;
    check(
        expected.is_none_or(|head| head == state.head),
        "工作库在请求期间已变化",
    )?;
    state.process(action, bytes)?;
    let report = state.status()?;
    transaction.execute(
        "INSERT INTO events VALUES(?,?,?,?)",
        params![state.revision, action, bytes, state.head],
    )?;
    transaction.execute(
        "UPDATE projection SET revision=?,head=? WHERE singleton=1",
        params![state.revision, state.head],
    )?;
    transaction.commit()?;
    Ok(report)
}
