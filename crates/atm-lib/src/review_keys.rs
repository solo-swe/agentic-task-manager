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
    let holders = match alias_holders_by_query(project, key) {
        Some(holders) => holders?,
        None => alias_holders_in_record(project, key)?,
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
    let record = project.store().record()?;
    let archive = project.store().list_archived()?;
    if !named_by_key(keys::resolve(record, &archive, key)) {
        return Ok(Vec::new());
    }
    Ok(ids_of(keys::alias_holders(record, &archive, key)))
}

fn alias_holders_by_query(project: &Project, key: &str) -> Option<Result<Vec<TaskId>>> {
    let store = project.store();
    let settings = match store.settings_record()? {
        Ok(settings) => settings,
        Err(e) => return Some(Err(e)),
    };
    let Some(number) = keys::key_number(key) else {
        return Some(Ok(Vec::new()));
    };
    let numbered = match store.tasks_numbered(number)? {
        Ok(tasks) => tasks,
        Err(e) => return Some(Err(e)),
    };
    let held = settings.with_tasks(numbered);
    if !named_by_key(keys::resolve(&held, &[] as &[Task], key)) {
        return Some(Ok(Vec::new()));
    }
    let Ok(alias) = atm_common::TaskAlias::parse(keys::without_draft_mark(key)) else {
        return Some(Ok(Vec::new()));
    };
    let holders = store.tasks_holding(&atm_db::HeldValue::Alias(alias))?;
    Some(holders.map(|tasks| ids_of(&tasks)))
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
