use atm_common::keys::{self, MatchKind};
use atm_common::{Result, TASK_DIR, Task, TaskHandle, TaskId};
use atm_review::ReviewStore;
use atm_review::code_review::ReviewModel;

use crate::project::Project;

/// The task (its ID) the review `review` means by `key`, found in `reviews` (the store of the working copy it was found
/// in; none to resolve the key as every command does).
///
/// # Errors
/// The project has no task by that key, or its tasks can't be read.
pub fn task_of(
    project: &Project,
    reviews: Option<&dyn ReviewStore>,
    review: &ReviewModel,
    key: &TaskHandle,
) -> Result<TaskId> {
    let key = &key.to_string();
    let id = project.resolve_task(key)?;
    let Some(reviews) = reviews else {
        return Ok(id);
    };
    let record = project.store().record()?;
    let archive = project.store().list_archived()?;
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
    Ok(match holder_then(project, reviews, review, key) {
        Some(then) if then == id || moved.contains(&then) => then,
        _ => id,
    })
}

fn holder_then(
    project: &Project,
    reviews: &dyn ReviewStore,
    review: &ReviewModel,
    key: &str,
) -> Option<TaskId> {
    let vcs = project.vcs()?;
    let mut commits: Vec<atm_vcs::Rev> = Vec::new();
    if let ReviewModel::Code(code) = review
        && code.submodule.is_none()
        && let Some(point) = code
            .rounds()
            .first()
            .and_then(|r| r.content.version.history_point())
    {
        commits.push(point.rev());
    }
    if let Some(added) = reviews.added_in(review.identity()) {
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

#[cfg(test)]
mod integration_tests;
