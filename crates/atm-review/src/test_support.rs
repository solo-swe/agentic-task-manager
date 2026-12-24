use std::path::Path;
use std::sync::Arc;

use atm_fs::git::scripted::ScriptedGit;
use atm_fs::git::{Git, GitCommands};

use crate::code_review::{CodeReview, Increment, Markdown, ReviewIdentity};
use crate::folder::FileStore;
use crate::model::{Actor, Review, ReviewHeader, ReviewRef, Status};
use crate::records::{baseline_at, new_code_review, review_data};
use crate::store::ReviewStore;

pub(crate) fn outside_git() -> Git {
    Git::of(Arc::new(ScriptedGit::new()) as Arc<dyn GitCommands>)
}

pub(crate) fn fixed_clock() -> Arc<dyn atm_common::Clock> {
    Arc::new(atm_common::FixedClock::at_iso("2026-05-01T08:00:00Z"))
}

pub(crate) fn served(
    store: &(impl ReviewStore + ?Sized),
    reference: &ReviewRef,
) -> atm_common::Result<Review> {
    Ok(crate::wire::review(&store.review(reference)?))
}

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

pub(crate) fn file_store(task_dir: &Path) -> FileStore {
    FileStore::open(task_dir)
        .unwrap()
        .with_clock(fixed_clock())
        .with_git(outside_git())
}
