//! How a review names its tasks: by the key each had, found now by whatever key it has (ATM-630).

use atm_common::{TaskHandle, TaskId};

use super::{
    FileStore, Project, Result, ReviewFilter, ReviewHeader, ReviewLocation, ReviewStore, TASK_DIR,
    list_everywhere, review_keys,
};

/// How the review `header` (in `reviews`, when known) names the task it means by `key`, by its key now
/// ([`review_keys::task_of`]); a key the project doesn't have is kept.
#[must_use]
pub fn key_now(
    project: &Project,
    reviews: Option<&dyn ReviewStore>,
    header: &ReviewHeader,
    key: &TaskHandle,
) -> TaskHandle {
    review_keys::task_of(project, reviews, header, key)
        .map_or_else(|_| key.clone(), |id| key_of_id(project, &id))
}

/// The task a filter names (`--task`, `?task=`: a key with or without its `~`, an older ID, the UUID), as reviews name
/// it: its key (ATM-594). One the project doesn't have is kept as given, without a leading `~` (it fits no review);
/// none for text that can't name a task at all, which fits no review either.
#[must_use]
pub fn task_reference(project: &Project, reference: &str) -> Option<TaskHandle> {
    project.resolve_task(reference).map_or_else(
        |_| TaskHandle::parse(atm_common::keys::without_draft_mark(reference)).ok(),
        |id| Some(key_of_id(project, &id)),
    )
}

/// Whether a review names the task `wanted` (its key now, as [`task_reference`] gives it), by whatever key the review
/// was written with (ATM-630): a task whose number moved at a merge (ADR-009) is named by the key it had, its alias
/// now, and an older review by `~KEY` or an earlier prefix's key. Each is resolved as every command resolves one,
/// except an old key another task holds now: the review in `reviews` says which it meant ([`key_now`]).
#[must_use]
pub fn names_task(
    project: &Project,
    reviews: Option<&dyn ReviewStore>,
    header: &ReviewHeader,
    wanted: &TaskHandle,
) -> bool {
    header
        .tasks
        .iter()
        .any(|key| key_now(project, reviews, header, key) == *wanted)
}

/// The reviews among `headers` (in `reviews`) that name the task `wanted` (a key now), whatever key they were written
/// with
pub(super) fn naming(
    project: &Project,
    reviews: &dyn ReviewStore,
    headers: Vec<ReviewHeader>,
    wanted: Option<&TaskHandle>,
) -> Vec<ReviewHeader> {
    match wanted {
        None => headers,
        Some(key) => headers
            .into_iter()
            .filter(|h| names_task(project, Some(reviews), h, key))
            .collect(),
    }
}

/// The reviews of every working copy of the project at `root` (`list_everywhere`) that `filter` keeps, its task (a key
/// now, as [`task_reference`] gives it) found by whatever key each review was written with (ATM-630), not as written.
///
/// # Errors
/// The reviews can't be read.
pub fn list_naming(
    project: &Project,
    root: &std::path::Path,
    filter: &ReviewFilter,
) -> Result<Vec<ReviewLocation>> {
    let wanted = filter.task.clone();
    let every = ReviewFilter {
        task: None,
        ..filter.clone()
    };
    Ok(list_everywhere(root, &every)?
        .into_iter()
        .filter(|f| {
            wanted.as_ref().is_none_or(|key| {
                // Read from the working copy it was found in: a review in another worktree is that copy's
                let reviews = FileStore::open(&f.working_copy.join(TASK_DIR)).ok();
                names_task(
                    project,
                    reviews.as_ref().map(|r| r as &dyn ReviewStore),
                    &f.header,
                    key,
                )
            })
        })
        .collect())
}

/// How a review names the task `id`: its key, never with the `~` people read (ATM-594), else its ID.
pub(crate) fn key_of_id(project: &Project, id: &TaskId) -> TaskHandle {
    project
        .store()
        .get_task(id)
        .ok()
        .flatten()
        .and_then(|t| handle_of(project, t))
        .unwrap_or_else(|| TaskHandle::Id(id.clone()))
}

/// How a review names `task`: its key, else its ID; none for a task with neither.
pub(crate) fn handle_of(project: &Project, task: &atm_common::Task) -> Option<TaskHandle> {
    let key = project
        .store()
        .record()
        .ok()
        .and_then(|record| atm_common::keys::key_of(record, task));
    key.map(TaskHandle::Key)
        .or_else(|| task.id().cloned().map(TaskHandle::Id))
}
