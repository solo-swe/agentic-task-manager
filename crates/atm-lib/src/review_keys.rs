//! Which task each key a review stores means (ATM-630). A review names its tasks by the keys they had when it was
//! written. When a merge moves a task's number (ADR-009 §3), the old key is that task's alias, and another task holds
//! it now, the one that kept it. That key is ambiguous: it names the task holding it now (ADR-007 §5), but the review
//! may be about the one that moved. The review's own commit tells them apart. `tasks.json` at the commit its first
//! round was made at (a range's head, a working round's base), or else at the commit that added its `review.md`, says
//! which task held that number then. Nothing is rewritten, and a key that isn't ambiguous costs no git read.

use atm_common::keys::{self, MatchKind};
use atm_common::{Result, TASK_DIR, Task};
use atm_review::{ReviewHeader, ReviewStore, RoundKind};
use atm_vcs::Vcs;
use serde_json::Value;

use crate::project::Project;

/// The task (its ID) the review `header` means by `key`, read from `reviews` (the store of the working copy it was
/// found in; none to resolve the key as every command does).
///
/// # Errors
/// The project has no task by that key, or its tasks can't be read.
pub fn task_of(
    project: &Project,
    reviews: Option<&dyn ReviewStore>,
    header: &ReviewHeader,
    key: &str,
) -> Result<String> {
    let id = project.resolve_task(key)?;
    let Some(reviews) = reviews else {
        return Ok(id);
    };
    let document = project.store().document()?;
    // Read where it is, never copied (ATM-708)
    let archive = project.store().list_archived()?;
    // Only a key some task holds now can be ambiguous: an alias or a UUID names one task
    if !matches!(
        keys::resolve(document, &archive, key).map(|f| f.via),
        Ok(MatchKind::Key | MatchKind::EarlierPrefix)
    ) {
        return Ok(id);
    }
    let moved: Vec<String> = keys::alias_holders(document, &archive, key)
        .iter()
        .filter_map(|t| t.get("id").and_then(Value::as_str))
        .filter(|other| *other != id)
        .map(str::to_string)
        .collect();
    if moved.is_empty() {
        return Ok(id);
    }
    Ok(match holder_then(project, reviews, header, key) {
        Some(then) if then == id || moved.contains(&then) => then,
        _ => id,
    })
}

/// The task (its ID) that held `key` when the review was made: in `tasks.json` at its first round's commit, then at
/// the commit that added its `review.md`; none when neither can be read (a commit gone after a squash, a review
/// never committed, no git). Read with the git of the working copy `reviews` keeps them in (another worktree's own
/// history, for a review found there), else the project's version control.
fn holder_then(
    project: &Project,
    reviews: &dyn ReviewStore,
    header: &ReviewHeader,
    key: &str,
) -> Option<String> {
    let vcs = match reviews.working_copy() {
        Some(working_copy) => Vcs::git(&working_copy),
        None => project.vcs()?,
    };
    let mut commits = Vec::new();
    // A submodule's round is of the submodule's commits, which have no tasks.json of the project's
    if let Some(round) = reviews
        .first_round(header)
        .filter(|r| r.submodule.is_none())
    {
        match round.kind {
            RoundKind::Range { head, .. } | RoundKind::Commits { head, .. } => commits.push(head),
            RoundKind::Working { base } => commits.push(base),
            RoundKind::Files => {}
        }
    }
    if let Some(review_md) = reviews.file_of(header)
        && let Some(added) = vcs.first_commit_adding(&review_md)
    {
        commits.push(added);
    }
    let tasks = format!("{TASK_DIR}/tasks.json");
    // A round's commit is what its file says, and anyone who can change the review wrote it: only a full SHA is read,
    // never text git could take for an option or a revision expression
    commits.iter().find_map(|commit| {
        let commit = atm_vcs::Rev::object_id(commit).ok()?;
        let (_, blob) = vcs.blob_in(&commit, &tasks)?;
        let blob = atm_vcs::Rev::object_id(&blob).ok()?;
        let stored: Value = serde_json::from_slice(&vcs.blob_bytes(&blob).ok()?).ok()?;
        let document = atm_common::ProjectRecord::from_value(stored)?;
        let found = keys::resolve::<Task>(&document, &[], key).ok()?;
        found.task.get("id")?.as_str().map(str::to_string)
    })
}

#[cfg(test)]
mod tests;

/// Which task a review's key names, read from a project's files and git history, for real
#[cfg(test)]
mod integration_tests;
