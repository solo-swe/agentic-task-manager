//! What the unit tests share: git answering nothing, as outside a repository, and a review folder store on it
//! (ATM-987: a unit test starts no process).

use std::path::Path;
use std::sync::Arc;

use atm_fs::git::scripted::ScriptedGit;
use atm_fs::git::{Git, GitCommands};

use crate::code_review::{CodeReview, Increment, Markdown, ReviewIdentity};
use crate::folder::FileStore;
use crate::model::{Actor, Review, ReviewHeader, ReviewRef, Status};
use crate::records::{baseline_at, new_code_review, review_data};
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

/// The change round `round` of `review` stored (a round from before rounds were commits); `NotFound` for a live
/// review, no such round, or one at a commit, which stores none.
pub(crate) fn stored_change(
    review: &crate::code_review::ReviewModel,
    round: u32,
) -> atm_common::Result<crate::model::Patch> {
    let crate::code_review::ReviewModel::Code(code) = review else {
        return Err(atm_common::Error::NotFound(
            "a live review has no rounds".into(),
        ));
    };
    crate::code_review::RoundNumber::new(round)
        .and_then(|n| code.round(n).ok())
        .and_then(crate::code_review::Round::stored_change)
        .cloned()
        .ok_or_else(|| atm_common::Error::NotFound(format!("no stored change for round {round}")))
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

fn commit_id(sha: &str) -> crate::code_review::CommitId {
    crate::code_review::CommitId::new(atm_common::ObjectId::parse(sha).expect("a full SHA"))
}

/// A round of the change `patch` stored, on the commit `base` (a full SHA; none: files reviewed whole), by `by`.
pub(crate) fn stored_round(base: Option<&str>, patch: &str, by: &Actor) -> Increment {
    Increment {
        version: Box::new(crate::code_review::DiffCodeVersion {
            base: base.map(commit_id),
            patch: crate::model::Patch(patch.into()),
        }),
        submodule: None,
        note: Markdown::new(""),
        by: by.clone(),
    }
}

/// A commit round at `commit` (a full SHA), by `by`.
pub(crate) fn commit_round(commit: &str, by: &Actor) -> Increment {
    Increment {
        version: Box::new(crate::code_review::CommitCodeVersion {
            commit: commit_id(commit),
        }),
        submodule: None,
        note: Markdown::new(""),
        by: by.clone(),
    }
}

/// A new review titled `title`, in `status`, of `tasks`, by `author`, its work starting at the commit `baseline` (a
/// full SHA; none: files reviewed whole).
pub(crate) fn opened(
    title: &str,
    status: Status,
    tasks: &[&str],
    author: Option<&Actor>,
    baseline: Option<&str>,
) -> CodeReview {
    let baseline = baseline.map(|b| atm_common::ObjectId::parse(b).expect("a full SHA"));
    new_code_review(
        review_data(title, "", status, author.cloned(), Vec::new()),
        tasks
            .iter()
            .map(|t| atm_common::TaskHandle::parse(t).expect("a task's key"))
            .collect(),
        baseline_at(baseline.as_ref()),
    )
}

/// The review folder store of the task folder `task_dir`, on the unit tests' clock, outside git: it counts in its own
/// folder.
pub(crate) fn file_store(task_dir: &Path) -> FileStore {
    FileStore::open(task_dir)
        .unwrap()
        .with_clock(fixed_clock())
        .with_git(outside_git())
}
