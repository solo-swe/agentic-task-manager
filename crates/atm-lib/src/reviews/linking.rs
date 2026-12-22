//! A review's tasks: linked to it, and what opening a review does to each (ATM-631).

use super::{
    Actor, Error, Kind, Project, Result, ReviewHeader, ReviewModel, ReviewRef, ReviewStore, Status,
    StatusCommand, Task, Value, Vocabulary, change_task_status, review_keys, store,
};
use atm_common::task::{CodeReviewLink, NoteText};
use atm_common::{ReviewState, TaskHandle, TaskId};

pub(super) fn id_of(task: &Value) -> Option<&str> {
    task.get("id").and_then(Value::as_str)
}

/// A task's kind and review state now, none when it is gone.
pub(crate) fn kind_of(
    project: &Project,
    id: &TaskId,
) -> Result<Option<(Kind, Option<ReviewState>)>> {
    let vocab: &Vocabulary = project.store().vocabulary()?;
    Ok(project
        .store()
        .get_task(id)?
        .map(|task: &Task| (task.kind(vocab).unwrap_or(Kind::Todo), task.review_state())))
}

/// Add (or, with `add` false, remove) the link to `header`'s review on the tasks `ids`.
/// The agent holding a claim in this working copy (a live review's author, §3.5), if one does.
pub(super) fn agent_at_work(project: &Project) -> Option<Actor> {
    let root = project.root()?;
    let here = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    crate::query::list_claims(project)
        .into_iter()
        .find_map(|claim| {
            let worktree = std::path::Path::new(claim.worktree()?.as_str());
            let there = std::fs::canonicalize(worktree).unwrap_or_else(|_| worktree.into());
            let agent = claim.agent()?.clone();
            (there == here && agent.is_agent()).then_some(agent)
        })
}

/// The agent that worked the first of these tasks (who started it), if an agent did.
pub(super) fn agent_of_tasks(project: &Project, ids: &[TaskId]) -> Option<Actor> {
    ids.iter().find_map(|id| {
        let task = project.store().get_task(id).ok().flatten()?;
        let agent = task.started_by()?.clone();
        agent.is_agent().then_some(agent)
    })
}

pub(super) fn link(
    project: &mut Project,
    header: &ReviewHeader,
    ids: &[TaskId],
    add: bool,
) -> Result<()> {
    if ids.is_empty() {
        return Ok(());
    }
    let entry = CodeReviewLink::new(&header.id, &header.reference);
    project.change(|work| {
        for task in work.tasks().iter_mut() {
            if !task.id().is_some_and(|id| ids.contains(id)) {
                continue;
            }
            task.link_code_review(&entry, add);
        }
        Ok(())
    })
}

/// The task IDs of `keys` (keys, old IDs or UUIDs, as a review names its tasks).
pub(super) fn resolve(project: &Project, keys: &[TaskHandle]) -> Result<Vec<TaskId>> {
    keys.iter()
        .map(|k| project.resolve_task(&k.to_string()))
        .collect()
}

/// A task as a person names it for a review (`--task`, the page's task list): its key, with or without the `~` an
/// older atm printed before a provisional key, an older ID or the UUID. Resolved when the review is changed.
///
/// # Errors
/// `Invalid`: text that can't name a task.
pub fn task_handle(reference: &str) -> Result<TaskHandle> {
    TaskHandle::parse(atm_common::keys::without_draft_mark(reference))
}

/// Each of the tasks a person named, as [`task_handle`] reads it.
///
/// # Errors
/// `Invalid`: the first that can't name a task.
pub fn task_handles(references: &[String]) -> Result<Vec<TaskHandle>> {
    references.iter().map(|t| task_handle(t)).collect()
}

/// The task IDs a review in `reviews` names: each key as the review meant it (ATM-630, [`review_keys::task_of`]), so
/// a decision reaches the task it was about even when a merge gave its old number to another.
pub(crate) fn named(
    project: &Project,
    reviews: &dyn ReviewStore,
    review: &ReviewModel,
) -> Result<Vec<TaskId>> {
    review
        .covers()
        .iter()
        .map(|key| review_keys::task_of(project, Some(reviews), review, key))
        .collect()
}

/// Whether a task in `kind` with `review_state` goes in review when a review asks for it: in progress, or in review
/// sent back (its review asked again, ATM-713: never a review waiting beside a task still marked sent back).
pub(crate) fn asked_into_review(kind: Kind, review_state: Option<ReviewState>) -> bool {
    kind == Kind::Active
        || (kind == Kind::Review && review_state == Some(ReviewState::ChangesRequested))
}

/// Put the tasks among `ids` that [`asked_into_review`] in review, with the review's link in their note (§3.8).
pub(super) fn ask_review(
    project: &mut Project,
    ids: &[TaskId],
    header: &ReviewHeader,
    what: &str,
) -> Result<()> {
    for id in ids {
        if kind_of(project, id)?.is_some_and(|(kind, state)| asked_into_review(kind, state)) {
            let note = NoteText::try_from(format!("{}: {what}", header.reference))?;
            let review = StatusCommand::Review { note: Some(note) };
            change_task_status(project, &review, id, None)?;
        }
    }
    Ok(())
}

/// What opening a review that waits on its reviewers does to one of its tasks (ATM-631).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Opening {
    /// In progress, held by the author or by no one: into review.
    Review,
    /// The author's own claim lapsed (the task back in to do, or about to be): started again, then into review.
    TakeBack,
    /// Already in review, with no other review waiting on it: linked, as it is.
    Link,
}

/// The open review, other than a draft or a live one, that already carries `task`'s review, if one does.
pub(super) fn waiting_review(project: &Project, task: &Task) -> Result<Option<ReviewRef>> {
    let reviews = store(project)?;
    // A review it names that can't be read carries nothing
    let waiting = |reference: &&ReviewRef| {
        reviews.review(reference).is_ok_and(|found| {
            matches!(
                found.data().status,
                Status::Waiting | Status::ChangesRequested
            )
        })
    };
    Ok(task
        .code_reviews()
        .filter_map(CodeReviewLink::reference)
        .find(waiting)
        .cloned())
}

/// What opening a review waiting on its reviewers does to each of `ids`, decided before anything is written, so the
/// review is never kept beside a task that didn't follow it (ATM-631). A task another agent holds goes into review
/// all the same, taken over (ATM-1161).
///
/// # Errors
/// A task blocked, done or skipped, one in to do that the author didn't start, or one
/// another review already waits on: each says what to do instead.
pub(crate) fn openings(project: &Project, ids: &[TaskId]) -> Result<Vec<Opening>> {
    let me = project.actor();
    let now = project.now();
    let claims = crate::query::list_claims(project);
    let vocab: &Vocabulary = project.store().vocabulary()?;
    // A review names tasks of a collection that has reviews (ADR-019): never an inbox item
    if !ids.is_empty() {
        vocab
            .collection
            .require(atm_common::collection::Feature::Reviews)?;
    }
    let mut planned = Vec::with_capacity(ids.len());
    for id in ids {
        let Some(task) = project.store().get_task(id)? else {
            return Err(Error::NotFound(format!("no task {id}")));
        };
        let key = project.task_key(task);
        let claim = claims.iter().find(|c| c.task() == Some(id));
        // Another's claim informs, never refuses (ATM-1161): its review takes the task over, as a status change does
        let held_by = claim.and_then(|c| c.holder(now));
        // The author's own claim, run out but not yet dropped: the task is about to go back to to do
        let own_lapsed = claim.is_some_and(|c| held_by.is_none() && c.agent() == me);
        // Its lapse cleared `started_by`: the lapse's note says whose it was (ATM-712)
        let started_by_me = me.is_some_and(|me| crate::lifecycle::lapsed_for(task, me));
        let kind = task.kind(vocab).unwrap_or(Kind::Todo);
        planned.push(match kind {
            Kind::Active if own_lapsed => Opening::TakeBack,
            Kind::Active => Opening::Review,
            Kind::Todo if started_by_me && me.is_some() => Opening::TakeBack,
            Kind::Todo => {
                return Err(Error::failed(format!(
                    "can't open a review of {key}: it is to do, and you didn't start it. Start it first \
                     (atm task state {key} in_progress), then open its review"
                )));
            }
            Kind::Review => match waiting_review(project, task)? {
                Some(other) => {
                    return Err(Error::failed(format!(
                        "can't open a review of {key}: {other} already waits on it. Add a round to it instead \
                         (atm review round {other})"
                    )));
                }
                None => Opening::Link,
            },
            Kind::Blocked => {
                return Err(Error::failed(format!(
                    "can't open a review of {key}: it is blocked. Its question is answered first \
                     (atm task state {key} todo --answer '…'), then it is started again"
                )));
            }
            Kind::Done | Kind::Skipped => {
                return Err(Error::failed(format!(
                    "can't open a review of {key}: it is {}. Reopen it (atm task state {key} todo) to review new \
                     work on it",
                    if kind == Kind::Done { "done" } else { "skipped" }
                )));
            }
        });
    }
    Ok(planned)
}

#[cfg(test)]
mod tests;
