//! Where the JSON store's files are, in the project's task folder ([`crate::folder`]): the task file, the archive and
//! the inbox, and where an older atm left them.

use std::path::{Path, PathBuf};

use atm_common::inbox::{INBOX_ARCHIVE_FILE, INBOX_FILE};
use atm_common::{ARCHIVE_FILE, Collection, Error, PathText, Result, TASK_DIR, TASKS_FILE};

use crate::folder::{check_task_folder, is_symlink};
use crate::git::Git;

/// Where a project's task files are, and the git its working copy runs (to find its claims store, stage what changed,
/// set up the merge driver).
#[derive(Debug, Clone)]
pub struct Paths {
    /// The project's root, as its configuration says (or a worktree's copy of it).
    pub root: PathBuf,
    /// The task folder, `<root>/.agentic-task-manager`.
    pub dir: PathBuf,
    /// The collection's task file: `<dir>/tasks.json`, or `<dir>/inbox.json` for the inbox (ADR-019).
    pub tasks: PathBuf,
    /// The git the working copy runs: the machine's, or a test's script.
    pub git: Git,
    /// The collection whose files these are.
    pub collection: Collection,
}

/// A collection's task file and its archive, in the task folder: the inbox's keep the names they had (ADR-019).
fn files_of(collection: Collection) -> (&'static str, &'static str) {
    match collection {
        Collection::Tasks => (TASKS_FILE, ARCHIVE_FILE),
        Collection::Inbox => (INBOX_FILE, INBOX_ARCHIVE_FILE),
    }
}

impl Paths {
    /// The same project's files of `collection`.
    #[must_use]
    pub fn of_collection(&self, collection: Collection) -> Self {
        Self {
            tasks: self.dir.join(files_of(collection).0),
            collection,
            ..self.clone()
        }
    }

    /// The collection's archive: `<dir>/tasks-archive.json`, or `<dir>/inbox-archive.json`.
    #[must_use]
    pub fn archive(&self) -> PathBuf {
        self.dir.join(files_of(self.collection).1)
    }

    /// The inbox, `<dir>/inbox.json` (ATM-759).
    #[must_use]
    pub fn inbox(&self) -> PathBuf {
        self.dir.join(INBOX_FILE)
    }
}

/// Where task files were kept before `.agentic-task-manager/`, in the order they are looked for.
const LEGACY_DIRS: [&str; 2] = ["docs", "."];
/// The dashboard file an older atm put beside the task file.
pub const DASHBOARD_FILE: &str = "tasks-dashboard.html";

/// A task file left where an older atm kept it, with the dashboard copy beside it if there is one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacyTaskFile {
    /// The old `tasks.json`.
    pub tasks: PathBuf,
    /// The old `tasks-dashboard.html` beside it.
    pub dashboard: Option<PathBuf>,
}

/// The task file left in a legacy location of the project at `root` (`docs/`, then the root itself), if any.
#[must_use]
pub fn legacy_files(root: &Path) -> Option<LegacyTaskFile> {
    LEGACY_DIRS.iter().find_map(|d| {
        let folder = if *d == "." {
            root.to_path_buf()
        } else {
            root.join(d)
        };
        let tasks = folder.join(TASKS_FILE);
        tasks.is_file().then(|| {
            let dashboard = folder.join(DASHBOARD_FILE);
            LegacyTaskFile {
                tasks,
                dashboard: dashboard.is_file().then_some(dashboard),
            }
        })
    })
}

/// The files the store reads and writes in the task folder; a repository can commit any of them as a symlink.
const STORE_FILES: [&str; 6] = [
    TASKS_FILE,
    ARCHIVE_FILE,
    INBOX_FILE,
    INBOX_ARCHIVE_FILE,
    ".gitignore",
    ".gitattributes",
];

/// Where the task files of the project at `root` are, its working copy running `git`, after the task folder's checks
/// and the store's own: none of its files a symlink (docs/security-review.md F7, I6).
///
/// # Errors
/// When the task folder fails [`check_task_folder`], or one of the store's files there is a symlink.
pub fn paths_at(root: &Path, git: &Git) -> Result<Paths> {
    let dir = root.join(TASK_DIR);
    check_task_folder(root, &dir)?;
    for name in STORE_FILES {
        let file = dir.join(name);
        if is_symlink(&file) {
            return Err(Error::failed(format!(
                "{} is a symlink; atm reads and writes only regular files there",
                file.shown()
            )));
        }
    }
    let tasks = dir.join(TASKS_FILE);
    Ok(Paths {
        root: root.to_path_buf(),
        dir,
        tasks,
        git: git.clone(),
        collection: Collection::Tasks,
    })
}

#[cfg(test)]
mod tests;
