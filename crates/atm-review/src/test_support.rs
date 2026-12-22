//! What the unit tests share: git answering nothing, as outside a repository, and a review folder store on it
//! (ATM-987: a unit test starts no process).

use std::path::Path;
use std::sync::Arc;

use atm_fs::git::scripted::ScriptedGit;
use atm_fs::git::{Git, GitCommands};

use crate::code_review::ReviewIdentity;
use crate::folder::FileStore;
use crate::model::{Review, ReviewHeader, ReviewRef};
use crate::store::ReviewStore;

/// A git that answers nothing: every folder outside a repository.
pub(crate) fn outside_git() -> Git {
    Git::of(Arc::new(ScriptedGit::new()) as Arc<dyn GitCommands>)
}

/// The unit tests' clock, at a time of their own.
pub(crate) fn fixed_clock() -> Arc<dyn atm_common::Clock> {
    Arc::new(atm_common::FixedClock::at_iso("2026-05-01T08:00:00Z"))
}

/// The review `reference` names in `store`, in the shapes atm serves (a commit round with no files: atm-lib derives
/// them from git).
pub(crate) fn served(
    store: &(impl ReviewStore + ?Sized),
    reference: &ReviewRef,
) -> atm_common::Result<Review> {
    Ok(crate::wire::review(&store.review(reference)?))
}

/// Who the review a store answered a write with is: its ID, number and reference (the writes answer in atm's shapes
/// until they take the model's).
pub(crate) fn identity_of(header: &ReviewHeader) -> ReviewIdentity {
    ReviewIdentity {
        id: header.id.clone(),
        number: header.number,
        reference: header.reference.clone(),
    }
}

/// The review folder store of the task folder `task_dir`, on the unit tests' clock, outside git: it counts in its own
/// folder.
pub(crate) fn file_store(task_dir: &Path) -> FileStore {
    FileStore::open(task_dir)
        .unwrap()
        .with_clock(fixed_clock())
        .with_git(outside_git())
}
