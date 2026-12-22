//! What only the JSON-in-git store has (ADR-003 §4, `project.store_maintenance()`): atm-db's `StoreMaintenance`, the
//! types it answers with, which the CLI's `atm db` group reaches here, never through atm-db; and the merge driver git
//! runs, which sends a review's files to the review merge and the store's to the store's.

use std::path::Path;

pub use atm_db::readme::ReadmeState;
pub use atm_db::{
    HookState, KeysMigration, LegacyTaskFile, Migration, RenumberedTask, RewriteHook,
    StoreMaintenance, StoreSetup, TaskPaths,
};
use atm_fs::git::Git;

use atm_common::{PathText, Result};

use crate::project::ProjectRuntime;

/// The task file and archive of the collection whose file git merges, `path` (ADR-019): the inbox's for one of its
/// files, the tasks' otherwise (and for a driver registered before reviews, which names no path).
fn collection_files(path: Option<&str>) -> [&'static str; 2] {
    use atm_common::inbox::{INBOX_ARCHIVE_FILE, INBOX_FILE};
    let name = path.map(|p| p.rsplit('/').next().unwrap_or(p));
    if matches!(name, Some(n) if n == INBOX_FILE || n == INBOX_ARCHIVE_FILE) {
        [INBOX_FILE, INBOX_ARCHIVE_FILE]
    } else {
        [atm_common::TASKS_FILE, atm_common::ARCHIVE_FILE]
    }
}

/// The task UUIDs on the project's base branch (`meta.workflow.base` of this branch's file, else the remote's default
/// branch), as `origin/<base>` has them in the collection's `files`, its task file and archive (ADR-009: a clash
/// moves the task that isn't there), asked of `git` in `here`, where git runs the merge driver (the working copy's
/// top); none when git has no such branch here.
fn tasks_on_base_branch(ours: &Path, files: [&str; 2], here: &Path, git: Git) -> Vec<String> {
    let vcs = atm_vcs::GitVcs::with_git(here, git);
    let document = std::fs::read_to_string(ours)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
    let branch = document
        .as_ref()
        .and_then(|d| d.pointer("/meta/workflow/base"))
        .and_then(serde_json::Value::as_str)
        .and_then(|base| atm_common::BranchName::parse(base).ok())
        .unwrap_or_else(|| vcs.default_base());
    files
        .iter()
        .flat_map(|file| {
            let relative = format!("{}/{file}", atm_common::TASK_DIR);
            ids_in(vcs.file_on_remote_branch(&branch, &relative).as_deref())
        })
        .collect()
}

/// The task IDs a task file's `text` lists; none without one, or from one that isn't JSON.
fn ids_in(text: Option<&str>) -> Vec<String> {
    let document = text.and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok());
    document
        .as_ref()
        .and_then(|d| d["tasks"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|t| t.get("id").and_then(serde_json::Value::as_str))
        .map(String::from)
        .collect()
}

/// `atm db merge-driver` (git runs it, on three files, outside any opened project): merge the versions of a task file
/// task by task, or of a review's `comments.md` or `review.md` (by `path`, the file git merges; none from a driver
/// registered before reviews, which merged only task files), writing the result over `ours`; git run in `here` (where
/// git runs the driver) as `runtime` runs it. Returns the conflicts (this branch's version was kept for each).
///
/// # Errors
/// A version that isn't task data (or a review header), or a result that can't be written.
pub fn merge_versions(
    base: &Path,
    ours: &Path,
    theirs: &Path,
    path: Option<&str>,
    here: &Path,
    runtime: &dyn ProjectRuntime,
) -> Result<Vec<String>> {
    merge_versions_on(base, ours, theirs, path, || {
        tasks_on_base_branch(ours, collection_files(path), here, runtime.git().clone())
    })
}

/// [`merge_versions`], the task UUIDs on the base branch from `on_base` (asked only for a task file).
fn merge_versions_on(
    base: &Path,
    ours: &Path,
    theirs: &Path,
    path: Option<&str>,
    on_base: impl FnOnce() -> Vec<String>,
) -> Result<Vec<String>> {
    let name = path.map(|p| p.rsplit('/').next().unwrap_or(p));
    if !matches!(name, Some("comments.md" | "review.md")) {
        return atm_db::merge_store_file(base, ours, theirs, on_base);
    }
    let read = |p: &Path| {
        std::fs::read_to_string(p)
            .map_err(|e| atm_common::Error::failed(format!("{}: {e}", p.shown())))
    };
    // The base is empty when both branches added the file
    let (b, o, t) = (
        std::fs::read_to_string(base).unwrap_or_default(),
        read(ours)?,
        read(theirs)?,
    );
    let (text, conflicts) = if name == Some("comments.md") {
        atm_review::merge::merge_comments(&b, &o, &t)?
    } else {
        (atm_review::merge::merge_review(&b, &o, &t)?, Vec::new())
    };
    atm_common::home::write_text_atomic(ours, &text)
        .map_err(|e| atm_common::Error::failed(format!("{}: {e}", ours.shown())))?;
    Ok(conflicts)
}

#[cfg(test)]
mod tests;
