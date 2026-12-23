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

/// The task UUIDs on the project's base branch for git's merge of the store file `path` (the store's to read from its
/// files), `origin/<base>` asked of `git` in `here`, where git runs the merge driver (the working copy's top); none
/// when git has no such branch here.
fn tasks_on_base_branch(ours: &Path, path: Option<&str>, here: &Path, git: Git) -> Vec<String> {
    let vcs = atm_vcs::GitVcs::with_git(here, git);
    atm_db::tasks_on_base_branch(
        ours,
        path,
        || vcs.default_base(),
        |branch, file| vcs.file_on_remote_branch(branch, file),
    )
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
        tasks_on_base_branch(ours, path, here, runtime.git().clone())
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
