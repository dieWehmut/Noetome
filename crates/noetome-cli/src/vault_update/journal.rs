//! 发布先提交 SQLite 的单项状态，再追加一行日志。日志里的序号独立于账本顺序。
use super::*;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

// 保留既有 commit.log 的字段顺序与每行末尾的 LF。
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Confirmation {
    at: String,
    sequence: u64,
    index: usize,
    action: EntryAction,
    path: String,
    sha256: String,
    byte_length: u64,
    state: String,
}

pub(super) fn append(
    dir: &Path,
    sequence: u64,
    index: usize,
    item: &ReleaseEntryState,
) -> Result<(), ProjectError> {
    let mut line = canonical(&Confirmation {
        at: now()?,
        sequence,
        index,
        action: item.action,
        path: item.path.clone(),
        sha256: item.sha256.clone(),
        byte_length: item.byte_length,
        state: item.state.clone(),
    })?;
    line.push('\n');
    append_bytes(&dir.join(RELEASE_LOG), line.as_bytes())
}

fn mismatch() -> ProjectError {
    integrity("发布日志与账本的顺序或逐项确认不符。请保留现场，核对发布记录。")
}

fn verified_count(
    dir: &Path,
    sequence: u64,
    confirmed: &[ReleaseEntryState],
) -> Result<usize, ProjectError> {
    let path = dir.join(RELEASE_LOG);
    project::check_components(&path)?;
    if !project::exists(&path)? {
        return Ok(0);
    }
    project::checked_file(&path)?;
    let bytes = read_bounded(&path, crate::vault_store::MAX_BYTES)?;
    let mut count = 0;
    for line in bytes.split_inclusive(|&c| c == b'\n') {
        let item = confirmed.get(count).ok_or_else(mismatch)?;
        let row: Confirmation = strict(line.strip_suffix(b"\n").ok_or_else(mismatch)?)?;
        if row.sequence != sequence
            || row.index != count
            || row.path != item.path
            || row.action != item.action
            || row.sha256 != item.sha256
            || row.byte_length != item.byte_length
            || row.state != item.state
            || OffsetDateTime::parse(&row.at, &Rfc3339).is_err()
        {
            return Err(mismatch());
        }
        count += 1;
    }
    Ok(count)
}

pub(super) fn require_complete(
    dir: &Path,
    sequence: u64,
    states: &[ReleaseEntryState],
) -> Result<(), ProjectError> {
    if verified_count(dir, sequence, states)? != states.len() {
        return Err(mismatch());
    }
    Ok(())
}

/// 仅在原批准、现场和暂存候选均已复核后调用。一次中断最多欠最后一条确认，
/// 以本次复核时间追加，不重写笔记、已有日志或已发布历史。
pub(super) fn resume(
    dir: &Path,
    sequence: u64,
    states: &[ReleaseEntryState],
    confirmed: usize,
) -> Result<(), ProjectError> {
    let (done, pending) = states.split_at(confirmed);
    if done.iter().any(|s| s.state == STATE_PENDING)
        || pending.iter().any(|s| s.state != STATE_PENDING)
    {
        return Err(mismatch());
    }
    let logged = verified_count(dir, sequence, done)?;
    match confirmed - logged {
        0 => Ok(()),
        1 => append(dir, sequence, logged, &done[logged]),
        _ => Err(mismatch()),
    }
}
