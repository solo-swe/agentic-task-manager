//! What the unit tests share: git answering nothing, as outside a repository, and a review folder store on it
//! (ATM-987: a unit test starts no process).

use std::path::Path;
use std::sync::Arc;

use atm_fs::git::scripted::ScriptedGit;
use atm_fs::git::{Git, GitCommands};

use crate::folder::FileStore;

/// A git that answers nothing: every folder outside a repository.
pub(crate) fn outside_git() -> Git {
    Git::of(Arc::new(ScriptedGit::new()) as Arc<dyn GitCommands>)
}

/// The review folder store of the task folder `task_dir`, outside git: it counts in its own folder.
pub(crate) fn file_store(task_dir: &Path) -> FileStore {
    FileStore::open(task_dir).unwrap().with_git(outside_git())
}
