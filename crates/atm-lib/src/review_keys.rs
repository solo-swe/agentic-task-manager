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
    let holders = match project.store().capabilities().archive {
        atm_db::ArchiveSupport::Kept => alias_holders_in_record(project, key)?,
        atm_db::ArchiveSupport::NotNeeded(_) => alias_holders_by_query(project, key)?,
    };
    let moved: Vec<TaskId> = holders.into_iter().filter(|other| *other != id).collect();
    if moved.is_empty() {
        return Ok(id);
    }
    Ok(match holder_then(project, reviews, review, key) {
        Some(then) if then == id || moved.contains(&then) => then,
        _ => id,
    })
}

fn named_by_key(found: Result<keys::TaskMatch<'_>>) -> bool {
    matches!(
        found.map(|f| f.via),
        Ok(MatchKind::Key | MatchKind::EarlierPrefix)
    )
}

fn ids_of<'a>(tasks: impl IntoIterator<Item = &'a Task>) -> Vec<TaskId> {
    tasks.into_iter().filter_map(Task::id).cloned().collect()
}

fn alias_holders_in_record(project: &Project, key: &str) -> Result<Vec<TaskId>> {
    let data = project.data();
    let settings = data.settings(&project.settings()?);
    let tasks = data.tasks(&atm_db::Query::new())?;
    let archive = data.archived_tasks()?;
    if !named_by_key(keys::resolve(&settings, &tasks, &archive, key)) {
        return Ok(Vec::new());
    }
    Ok(ids_of(keys::alias_holders(&tasks, &archive, key)))
}

fn alias_holders_by_query(project: &Project, key: &str) -> Result<Vec<TaskId>> {
    let data = project.data();
    let Some(number) = keys::key_number(key) else {
        return Ok(Vec::new());
    };
    let settings = data.settings(&project.settings()?);
    let held = data.tasks_numbered(number)?;
    if !named_by_key(keys::resolve(&settings, &held, &[] as &[Task], key)) {
        return Ok(Vec::new());
    }
    let Ok(alias) = atm_common::TaskAlias::parse(keys::without_draft_mark(key)) else {
        return Ok(Vec::new());
    };
    Ok(ids_of(
        &data.tasks_holding(&atm_db::HeldValue::Alias(alias))?,
    ))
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
        let found = keys::resolve::<Task, Task>(record.info(), record.tasks(), &[], key).ok()?;
        found.task.id().cloned()
    })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod integration_tests;
