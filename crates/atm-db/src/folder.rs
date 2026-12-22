//! The task folder at a project's root, whatever store holds its tasks: the check that keeps atm inside the project
//! (I6). Where the root is, and which worktree it is in, is the project's version control's to say (atm-vcs); which
//! files a store keeps in the folder, and their checks, are that store's.

use std::fs;
use std::path::Path;

use atm_common::{Error, PathText, Result};

/// Whether `path` is a symlink.
pub(crate) fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

/// Refuse a task folder atm would read or write outside the project through (docs/security-review.md F7): a cloned
/// repository can commit `.agentic-task-manager` as a symlink to anything the user can write.
///
/// # Errors
/// When the task folder is a symlink, or leads outside the project.
pub fn check_task_folder(root: &Path, task_dir: &Path) -> Result<()> {
    if is_symlink(task_dir) {
        return Err(Error::failed(format!(
            "{} is a symlink; atm works only on a real folder inside the project",
            task_dir.shown()
        )));
    }
    if !task_dir.is_dir() {
        return Ok(());
    }
    let real_root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let real_dir = fs::canonicalize(task_dir).unwrap_or_else(|_| task_dir.to_path_buf());
    if !real_dir.starts_with(&real_root) {
        return Err(Error::failed(format!(
            "{} leads outside the project ({})",
            task_dir.shown(),
            real_dir.shown()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
