//! The JSON-in-git store's claims store (the Python atm's `db/jsongit/claims.py`, docs/parallel-agents-design.md):
//! which agent works on which task until when, what was finished, waits or was decided in another worktree, and when
//! hints were last shown. It lives in the git common folder, so all worktrees of a clone see it; outside git, in the
//! task folder. Lock order: the task folder, then the claims store, so two commands can never wait on each other.

use std::path::{Path, PathBuf};

use atm_common::PathText;

use atm_common::home::write_text_atomic;
use atm_common::py::to_json;
use atm_common::time::now_iso;
use atm_common::{Claim, CoordinationRecord, Error, Result};
use serde_json::json;

use super::files::read_json;
use super::lock::{Lock, lock};
use super::paths::Paths;

const CLAIMS_STORE: &str = "claims.json"; // in <git common dir>/atm/, shared by all worktrees of a clone
const CLAIMS_STORE_NO_GIT: &str = "claims-store.json"; // in the task folder, outside git
/// The snapshot of the live claims the dashboard reads, in the task folder (gitignored).
pub const CLAIMS_SNAPSHOT: &str = "claims.json";

/// Where the claims store is: `<git common dir>/atm/`, or the task folder outside git.
#[must_use]
pub fn claims_dir(paths: &Paths) -> PathBuf {
    match crate::git::where_in_git("--git-common-dir", &paths.root) {
        Some(common) => normalize(&paths.root.join(common)).join("atm"),
        None => paths.dir.clone(),
    }
}

/// A path with `.` and `..` worked out, without reading links (Python's `os.path.normpath`).
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// The claims store's file.
#[must_use]
pub fn claims_store_path(paths: &Paths) -> PathBuf {
    let dir = claims_dir(paths);
    let name = if dir == paths.dir {
        CLAIMS_STORE_NO_GIT
    } else {
        CLAIMS_STORE
    };
    dir.join(name)
}

/// The locks a change holds: the task folder's, and the claims store's when it is elsewhere (always in this order).
#[derive(Debug)]
pub struct Locks {
    _task_folder: Lock,
    _claims: Option<Lock>,
}

/// Take the task folder's lock and, if it is elsewhere, the claims store's.
///
/// # Errors
/// When either lock can't be taken in time.
pub fn locked_with_claims(paths: &Paths) -> Result<Locks> {
    let task_folder = lock(&paths.dir, None)?;
    let dir = claims_dir(paths);
    let claims = if dir == paths.dir {
        None
    } else {
        Some(lock(&dir, None)?)
    };
    Ok(Locks {
        _task_folder: task_folder,
        _claims: claims,
    })
}

/// The shared store, for reading: a store that can't be read reads as empty. A change reads it with [`load_store`].
#[must_use]
pub fn read_store(paths: &Paths) -> CoordinationRecord {
    let data = read_json(&claims_store_path(paths))
        .and_then(|d| d.as_object().cloned())
        .unwrap_or_default();
    CoordinationRecord::from_map(&data)
}

/// The shared store, for a change: as [`read_store`], but a store that is there and can't be read is an error rather
/// than empty (ATM-674, audit R9: written back, the empty store dropped every live claim), as a task file that can't
/// be read is. A store not there yet is empty.
///
/// # Errors
/// When the store's file is there but isn't a JSON object.
pub fn load_store(paths: &Paths) -> Result<CoordinationRecord> {
    let file = claims_store_path(paths);
    if !file.exists() {
        return Ok(CoordinationRecord::default());
    }
    let data = read_json(&file)
        .and_then(|d| d.as_object().cloned())
        .ok_or_else(|| {
            Error::failed(format!(
                "{} can't be read (not a JSON object): nothing was changed, so the claims it holds aren't lost. \
                 Fix it, or remove it to drop them",
                file.shown()
            ))
        })?;
    Ok(CoordinationRecord::from_map(&data))
}

/// Write the claims store, and the gitignored snapshot of its live claims the dashboard polls.
///
/// # Errors
/// When a file can't be written.
pub fn write_store(paths: &Paths, store: &CoordinationRecord) -> Result<()> {
    let dir = claims_dir(paths);
    std::fs::create_dir_all(&dir).map_err(|e| Error::failed(format!("{}: {e}", dir.shown())))?;
    let file = claims_store_path(paths);
    write_text_atomic(&file, &(to_json(&json!(store)) + "\n"))
        .map_err(|e| Error::failed(format!("{}: {e}", file.shown())))?;
    write_claims_snapshot(paths, store)
}

/// The gitignored copy of the live claims the dashboard polls, as a list by task (a claim without one first).
///
/// # Errors
/// When the file can't be written.
pub fn write_claims_snapshot(paths: &Paths, store: &CoordinationRecord) -> Result<()> {
    if !paths.dir.is_dir() {
        return Ok(());
    }
    let mut list: Vec<Claim> = store.claims();
    list.sort_by(|a, b| a.task().cmp(&b.task()));
    let file = paths.dir.join(CLAIMS_SNAPSHOT);
    write_text_atomic(
        &file,
        &(to_json(&json!({"generated_at": now_iso(), "claims": list})) + "\n"),
    )
    .map_err(|e| Error::failed(format!("{}: {e}", file.shown())))
}

#[cfg(test)]
mod tests;
