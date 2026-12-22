//! Where a project's working copy is, as its version control says, whatever store holds its tasks: the project's root
//! for a folder in it, and the main worktree a linked worktree belongs to. A worktree is a way of working on the
//! project's code, never a project: each holds its own copy of the project's root.

use std::path::{Path, PathBuf};

use atm_common::TASK_DIR;
use atm_fs::git::Git;

/// Whether `folder` is a project's root: it holds the task folder.
fn holds_task_folder(folder: &Path) -> bool {
    folder.join(TASK_DIR).is_dir()
}

/// The project's root for `folder`: git's top level; in a submodule without a task folder of its own, the project it
/// is a submodule of (the nearest superproject with one, ATM-583: an agent working in a submodule works on the
/// project's tasks); outside git, the nearest folder with a task folder, else `folder` itself. On Windows its real,
/// long form (atm-common's `pathtext::real`), as the working folder is, so that paths under one compare with paths
/// under the other.
#[must_use]
pub fn project_root(folder: &Path, git: &Git) -> PathBuf {
    if let Some(top) = git.where_in("--show-toplevel", folder) {
        let top = atm_common::pathtext::real(Path::new(&top));
        return superproject_with_tasks(&top, git).unwrap_or(top);
    }
    folder
        .ancestors()
        .find(|d| holds_task_folder(d))
        .unwrap_or(folder)
        .to_path_buf()
}

/// For a repository's top level `top` with no task folder that is a submodule: the nearest superproject's top level
/// that has one; none otherwise.
fn superproject_with_tasks(top: &Path, git: &Git) -> Option<PathBuf> {
    let mut current = top.to_path_buf();
    // A bound on the nesting, against a loop git would never make
    for _ in 0..8 {
        if holds_task_folder(&current) {
            return (current != top).then_some(current);
        }
        let outer = git
            .where_in("--show-superproject-working-tree", &current)
            .filter(|s| !s.is_empty())?;
        current = atm_common::pathtext::real(Path::new(&outer));
    }
    None
}

/// The main worktree's folder for a project root: itself, unless it is a linked git worktree (a project met in any of
/// its worktrees is listed once, by its main one).
#[must_use]
pub fn main_worktree(root: &Path, git: &Git) -> PathBuf {
    if let Some(common) = git.where_in("--git-common-dir", root) {
        let normal =
            atm_common::pathtext::normalize(&atm_common::home::absolute(&root.join(common)));
        if normal.file_name().is_some_and(|n| n == ".git") {
            return normal
                .parent()
                .map_or_else(|| root.to_path_buf(), Path::to_path_buf);
        }
    }
    root.to_path_buf()
}

#[cfg(test)]
mod tests;

/// A project's root in a repository with a submodule, for real
#[cfg(test)]
mod integration_tests;
