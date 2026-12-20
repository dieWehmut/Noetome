//! A reading is a point-in-time view, never an approval. Keep the verified
//! file list and source versions, not private page text or open database locks.
use super::*;
use std::collections::BTreeMap;
use std::time::SystemTime;

pub(super) const EXPIRED: &str =
    "来源、工作版本或导出已变化，需重建映射。请重新查看状态并复验导出。";
const LIMIT: u64 = 4 << 20;
const MAX_FILES: usize = 512;

#[derive(Clone, PartialEq, Eq)]
struct Version {
    length: u64,
    modified: SystemTime,
    content: Option<String>,
    #[cfg(windows)]
    identity: (u64, u64),
}

fn version(path: &Path, require_bytes: bool) -> Result<Version, String> {
    let file = guard(path, false, false)?;
    let meta = file.metadata().map_err(io_error)?;
    #[cfg(windows)]
    let info = winapi_util::file::information(&file).map_err(io_error)?;
    // The full archive is authenticated at open. Include small source
    // databases in the live byte comparison too. Rehashing both complete
    // textbook corpora on each paragraph click would reread hundreds of MB.
    let len = meta.len();
    let content = if len <= 16 << 20 {
        let mut bytes = Vec::with_capacity(len as usize);
        file.take(len + 1)
            .read_to_end(&mut bytes)
            .map_err(io_error)?;
        if bytes.len() as u64 != len {
            return Err(EXPIRED.into());
        }
        Some(sha256(&bytes))
    } else if require_bytes {
        return Err(EXPIRED.into());
    } else {
        None
    };
    Ok(Version {
        content,
        length: meta.len(),
        modified: meta.modified().map_err(io_error)?,
        #[cfg(windows)]
        identity: (info.volume_serial_number(), info.file_index()),
    })
}

fn inputs(paths: &Paths) -> Result<Vec<Version>, String> {
    let mut versions = Vec::new();
    for project in [&paths.main, &paths.overlap] {
        for name in [
            ".noetome-compile/compile.sqlite",
            ".noetome-corpus/corpus.sqlite",
        ] {
            versions.push(version(&project.join(name), false)?);
        }
    }
    for name in ["draft.v1", "draft.sqlite", "local-outline.v1.json"] {
        versions.push(version(&paths.work.join(name), true)?);
    }
    Ok(versions)
}

// Rehash every note, even on a coarse or restored timestamp. The names
// originate in read_dir; the UI cannot supply a member path or a new root.
fn inventory(root: &Path) -> Result<BTreeMap<String, String>, String> {
    let _root = guard(root, true, false)?;
    let mut files = BTreeMap::new();
    let mut left = LIMIT;
    for entry in std::fs::read_dir(root).map_err(io_error)? {
        let entry = entry.map_err(io_error)?;
        let name = entry.file_name().into_string().map_err(|_| EXPIRED)?;
        if files.len() >= MAX_FILES || !(name.ends_with(".md") || name == "对账.json") {
            return Err(EXPIRED.into());
        }
        let file = guard(&entry.path(), false, false)?;
        let size = file.metadata().map_err(io_error)?.len();
        left = left.checked_sub(size).ok_or(EXPIRED)?;
        let mut bytes = Vec::with_capacity(size as usize);
        file.take(size + 1)
            .read_to_end(&mut bytes)
            .map_err(io_error)?;
        if bytes.len() as u64 != size || files.insert(name, sha256(&bytes)).is_some() {
            return Err(EXPIRED.into());
        }
    }
    Ok(files)
}

#[derive(Clone)]
pub(super) struct Binding {
    root: PathBuf,
    files: BTreeMap<String, String>,
    versions: Vec<Version>,
}

impl Binding {
    pub(super) fn confirm(&self, paths: &Paths, manifest: &str) -> Result<(), String> {
        if self.files.get("对账.json").map(String::as_str) != Some(manifest)
            || inputs(paths)? != self.versions
            || inventory(&self.root)? != self.files
        {
            return Err(EXPIRED.into());
        }
        Ok(())
    }
}

impl Session {
    pub(super) fn read(
        &self,
        output: &str,
        parallel: &[usize],
    ) -> Result<(Value, Binding), String> {
        check_parallel(parallel)?;
        let target = local(output)?;
        outside(&target, false)?;
        let versions = inputs(&self.paths)?;
        let (_held, _lock, report) = self.hold_current()?;
        let digest = local_digest(&report).ok_or(CHANGED)?;
        if !local_stopped(&report)
            || !clean_checkpoint(&report)
            || self.progress()?["head"] != report["head"]
        {
            return Err(CHANGED.into());
        }
        let mut response = draft::live::local_read(
            &self.paths.work,
            &self.paths.main,
            &self.paths.overlap,
            &target,
            digest,
            parallel,
        )
        .map_err(|_| EXPIRED)?;
        let reader = &response["reader"];
        if reader["job"] != self.job
            || reader["revision"] != report["revision"]
            || reader["digest"] != digest
            || reader["human_review"] != "pending"
        {
            return Err(EXPIRED.into());
        }
        let files = inventory(&target)?;
        if response["inventory"] != sha256(&serde_json::to_vec(&files).map_err(|_| EXPIRED)?)
            || files.get("对账.json").map(String::as_str) != reader["manifest"].as_str()
            || inputs(&self.paths)? != versions
        {
            return Err(EXPIRED.into());
        }
        let binding = Binding {
            root: target.clone(),
            versions,
            files,
        };
        response.as_object_mut().ok_or(EXPIRED)?.remove("inventory");
        response["session"] = json!(self.id);
        response["output"] = json!(target);
        Ok((response, binding))
    }
}

#[cfg(test)]
mod tests;
