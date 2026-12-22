//! Which task each key a review stores means (ATM-630). A review names its tasks by the keys they had when it was
//! written. When a merge moves a task's number (ADR-009 §3), the old key is that task's alias, and another task holds
//! it now, the one that kept it. That key is ambiguous: it names the task holding it now (ADR-007 §5), but the review
//! may be about the one that moved. The review's own commit tells them apart. `tasks.json` at the commit its first
//! round's history is at (a commit's own, or the one a stored change was taken on: a working copy's or picked commits'
//! base), or else at the commit that added its `review.md`, says which task held that number then. Nothing is
//! rewritten, and a key that isn't ambiguous costs no git read.

use atm_common::keys::{self, MatchKind};
use atm_common::{Result, TASK_DIR, Task, TaskHandle, TaskId};
use atm_review::code_review::ReviewModel;
use atm_review::{ReviewHeader, ReviewRef, ReviewStore};

use crate::project::Project;

/// The task (its ID) the review `header` means by `key`, read from `reviews` (the store of the working copy it was found
/// in; none to resolve the key as every command does).
///
/// # Errors
/// The project has no task by that key, or its tasks can't be read.
pub fn task_of(
    project: &Project,
    reviews: Option<&dyn ReviewStore>,
    header: &ReviewHeader,
    key: &TaskHandle,
) -> Result<TaskId> {
    let key = &key.to_string();
    let id = project.resolve_task(key)?;
    let Some(reviews) = reviews else {
        return Ok(id);
    };
    let record = project.store().record()?;
    // Read where it is, never copied (ATM-708)
    let archive = project.store().list_archived()?;
    // Only a key some task holds now can be ambiguous: an alias or a UUID names one task
    if !matches!(
        keys::resolve(record, &archive, key).map(|f| f.via),
        Ok(MatchKind::Key | MatchKind::EarlierPrefix)
    ) {
        return Ok(id);
    }
    let moved: Vec<TaskId> = keys::alias_holders(record, &archive, key)
        .iter()
        .filter_map(|t| t.id())
        .filter(|other| **other != id)
        .cloned()
        .collect();
    if moved.is_empty() {
        return Ok(id);
    }
    Ok(match holder_then(project, reviews, header, key) {
        Some(then) if then == id || moved.contains(&then) => then,
        _ => id,
    })
}

/// The task (its ID) that held `key` when the review was made: in `tasks.json` where its first round's history is, then at
/// the commit that added the review; none when neither can be read (a commit gone after a squash, a review
/// never committed, no git). Read with the project's version control: a worktree's commits are the clone's.
fn holder_then(
    project: &Project,
    reviews: &dyn ReviewStore,
    header: &ReviewHeader,
    key: &str,
) -> Option<TaskId> {
    let vcs = project.vcs()?;
    let mut commits: Vec<atm_vcs::Rev> = Vec::new();
    // A submodule's round is of the submodule's commits, which have no tasks.json of the project's. A round's commit
    // is what its file says, and anyone who can change the review wrote it: the store reads it as an object ID, never
    // text git could take for an option or a revision expression
    if let Ok(ReviewModel::Code(review)) = reviews.review(&ReviewRef(header.id.0.clone()))
        && review.submodule.is_none()
        && let Some(point) = review
            .rounds()
            .first()
            .and_then(|r| r.version.history_point())
    {
        commits.push(point.rev());
    }
    if let Some(added) = reviews.added_in(header) {
        commits.push(atm_vcs::Rev::of(&added));
    }
    let tasks = format!("{TASK_DIR}/tasks.json");
    commits.iter().find_map(|commit| {
        let (_, blob) = vcs.blob_in(commit, &tasks)?;
        let blob = atm_vcs::Rev::of(&blob);
        let record: atm_common::ProjectRecord =
            serde_json::from_slice(&vcs.blob_bytes(&blob).ok()?).ok()?;
        let found = keys::resolve::<Task>(&record, &[], key).ok()?;
        found.task.id().cloned()
    })
}

#[cfg(test)]
mod tests;

/// Which task a review's key names, read from a project's files and git history, for real
#[cfg(test)]
mod integration_tests;
