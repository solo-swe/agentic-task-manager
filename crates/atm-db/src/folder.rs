//! Where a project is on disk, whatever store holds its tasks: its root (git's top level, or the nearest folder with a
//! task folder), its main worktree, and the checks that keep atm inside it (I6). The task folder holds more than one
//! store's files (the tasks, the reviews, the inbox), so finding it is no store's own.

use std::fs;
use std::path::{Path, PathBuf};

use atm_common::inbox::{INBOX_ARCHIVE_FILE, INBOX_FILE};
use atm_common::{ARCHIVE_FILE, Error, PathText, Result, TASK_DIR, TASKS_FILE};

use crate::git::Git;

/// The files atm reads and writes in the task folder; a repository can commit any of them as a symlink.
const FOLDER_FILES: [&str; 6] = [
    TASKS_FILE,
    ARCHIVE_FILE,
    INBOX_FILE,
    INBOX_ARCHIVE_FILE,
    ".gitignore",
    ".gitattributes",
];

/// A project's folder: its root, its task folder checked (I6), and the git its working copy runs.
#[derive(Debug, Clone)]
pub struct ProjectFolder {
    root: PathBuf,
    git: Git,
}

impl ProjectFolder {
    /// The project at or above `cwd`, its working copy running `git`.
    ///
    /// # Errors
    /// When its task folder fails [`check_task_folder`].
    pub fn find(cwd: &Path, git: &Git) -> Result<Self> {
        let root = project_root(cwd, git);
        check_task_folder(&root, &root.join(TASK_DIR))?;
        Ok(Self {
            root,
            git: git.clone(),
        })
    }

    /// The folder at `root`, already found and checked (the JSON store's paths hold it).
    pub(crate) fn at(root: PathBuf, git: Git) -> Self {
        Self { root, git }
    }

    /// The project's root: git's top level, else the folder with the task folder.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The git its working copy runs: the machine's, or a test's script.
    #[must_use]
    pub fn git(&self) -> &Git {
        &self.git
    }

    /// Its main worktree's folder: its root, unless that is a linked git worktree.
    #[must_use]
    pub fn main_worktree(&self) -> PathBuf {
        main_worktree(&self.root, &self.git)
    }
}

fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

/// Refuse a task folder atm would read or write outside the project through (docs/security-review.md F7): a cloned
/// repository can commit `.agentic-task-manager` or its files as symlinks to anything the user can write.
///
/// # Errors
/// When the task folder or one of its files is a symlink, or the folder leads outside the project.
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
    for name in FOLDER_FILES {
        let file = task_dir.join(name);
        if is_symlink(&file) {
            return Err(Error::failed(format!(
                "{} is a symlink; atm reads and writes only regular files there",
                file.shown()
            )));
        }
    }
    Ok(())
}

/// Whether `folder` holds a project's tasks: a task folder, or an older atm's `docs/tasks.json`.
fn has_tasks(folder: &Path) -> bool {
    folder.join(TASK_DIR).is_dir() || folder.join("docs").join(TASKS_FILE).is_file()
}

/// The project's root for `cwd`: git's top level; in a submodule without a task folder of its own, the project it
/// is a submodule of (the nearest superproject with one, ATM-583: an agent working in a submodule works on the
/// project's tasks); outside git, the nearest folder with a task folder or `docs/tasks.json`, else `cwd` itself. On
/// Windows its real, long form (atm-common's `pathtext::real`), as the working folder is, so that paths under one
/// compare with paths under the other.
#[must_use]
pub fn project_root(cwd: &Path, git: &Git) -> PathBuf {
    if let Some(top) = git.where_in("--show-toplevel", cwd) {
        let top = atm_common::pathtext::real(Path::new(&top));
        return superproject_with_tasks(&top, git).unwrap_or(top);
    }
    let mut d = cwd;
    loop {
        if has_tasks(d) {
            return d.to_path_buf();
        }
        match d.parent() {
            Some(parent) => d = parent,
            None => return cwd.to_path_buf(),
        }
    }
}

/// For a repository's top level `top` with no task folder that is a submodule: the nearest superproject's top level
/// that has one (or `docs/tasks.json`); none otherwise.
fn superproject_with_tasks(top: &Path, git: &Git) -> Option<PathBuf> {
    let mut current = top.to_path_buf();
    // A bound on the nesting, against a loop git would never make
    for _ in 0..8 {
        if has_tasks(&current) {
            return (current != top).then_some(current);
        }
        let outer = git
            .where_in("--show-superproject-working-tree", &current)
            .filter(|s| !s.is_empty())?;
        current = atm_common::pathtext::real(Path::new(&outer));
    }
    None
}

/// The main worktree's folder for a project root: itself, unless it is a linked git worktree (the registry lists a
/// repository once, by its main worktree).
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
