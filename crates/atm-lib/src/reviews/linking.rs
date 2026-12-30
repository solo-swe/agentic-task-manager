use super::{
    Actor, Error, Kind, Project, Result, ReviewHeader, ReviewModel, ReviewRef, ReviewStore, Status,
    StatusCommand, Task, Vocabulary, change_task_status, review_keys, store,
};
use atm_common::task::{CodeReviewLink, NoteText};
use atm_common::{ReviewState, TaskHandle, TaskId};

pub(crate) fn kind_of(
    project: &Project,
    id: &TaskId,
) -> Result<Option<(Kind, Option<ReviewState>)>> {
    let vocab = project.data().vocabulary().unwrap_or_default();
    Ok(project
        .read_task(id)?
        .map(|task: Task| (task.kind(&vocab).unwrap_or(Kind::Todo), task.review_state())))
}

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

pub(super) fn agent_of_tasks(project: &Project, ids: &[TaskId]) -> Option<Actor> {
    ids.iter().find_map(|id| {
        let task = project.data().task(id).ok().flatten()?;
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
    crate::changes::decide_named(project, ids, |work| {
        for task in work.tasks().iter_mut() {
            if !task.id().is_some_and(|id| ids.contains(id)) {
                continue;
            }
            task.link_code_review(&entry, add);
        }
        Ok(())
    })
}

pub(super) fn resolve(project: &Project, keys: &[TaskHandle]) -> Result<Vec<TaskId>> {
    keys.iter()
        .map(|k| project.resolve_task(&k.to_string()))
        .collect()
}

/// The tasks of `keys` that exist, one no longer in the project left out when `review` names it, so that the review
/// can drop it (ATM-1442).
pub(super) fn resolve_named(
    project: &Project,
    review: &ReviewModel,
    keys: &[TaskHandle],
) -> Result<Vec<TaskId>> {
    keys.iter()
        .filter(|k| !(review.covers().contains(k) && matches!(existing(project, k), Ok(None))))
        .map(|k| project.resolve_task(&k.to_string()))
        .collect()
}

fn existing(project: &Project, key: &TaskHandle) -> Result<Option<TaskId>> {
    let id = match project.resolve_task(&key.to_string()) {
        Ok(id) => id,
        Err(Error::NotFound(_)) => return Ok(None),
        Err(e) => return Err(e),
    };
    let data = project.data();
    let kept = data.task(&id)?.is_some() || data.archived_task(&id)?.is_some();
    Ok(kept.then_some(id))
}

/// The tasks `review` names that are no longer in the project (ATM-1442), for `atm review show` to say so.
#[must_use]
pub fn gone_tasks(project: &Project, review: &ReviewModel) -> Vec<TaskHandle> {
    review
        .covers()
        .iter()
        .filter(|k| matches!(existing(project, k), Ok(None)))
        .cloned()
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

pub(crate) fn asked_into_review(kind: Kind, review_state: Option<ReviewState>) -> bool {
    kind == Kind::Active
        || (kind == Kind::Review && review_state == Some(ReviewState::ChangesRequested))
}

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Opening {
    Review,
    TakeBack,
    Link,
}

pub(super) fn waiting_review(project: &Project, task: &Task) -> Result<Option<ReviewRef>> {
    let reviews = store(project)?;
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

pub(crate) fn openings(project: &Project, ids: &[TaskId]) -> Result<Vec<Opening>> {
    let me = project.actor();
    let now = project.now();
    let claims = crate::query::list_claims(project);
    let data = project.data();
    let vocab: &Vocabulary = &data.vocabulary()?;
    if !ids.is_empty() {
        vocab
            .collection
            .require(atm_common::collection::Feature::Reviews)?;
    }
    let mut planned = Vec::with_capacity(ids.len());
    for id in ids {
        let Some(task) = data.task(id)? else {
            return Err(Error::NotFound(format!("no task {id}")));
        };
        let task = &task;
        let key = project.task_key(task);
        let claim = claims.iter().find(|c| c.task() == Some(id));
        let held_by = claim.and_then(|c| c.holder(now));
        let own_lapsed = claim.is_some_and(|c| held_by.is_none() && c.agent() == me);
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
