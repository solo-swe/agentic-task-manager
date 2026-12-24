//! `atm project status`: the overview: the active sprint, the counts,
//! what is in progress, in review, blocked or waiting, the next task by the loop's rule, the files' sizes and hints.

use atm_common::archive::{archive_hint, open_in_closed_sprints};
use atm_common::coordination::WaitingEntry;
use atm_common::rules::unfinished_dependencies;
use atm_common::{
    ByteCount, Claim, Kind, Result, SprintId, StatusId, Task, TaskId, TypeId, Vocabulary,
    WorktreePath,
};

use crate::loop_rules::{Selection, next_task};
use crate::project::Project;
use crate::query::{FilterGroups, Filters};
use crate::summary::NamedTask;

mod glance;
mod view;
pub use glance::{BlockWait, Glance, Progress, ReviewWait, SprintGlance, glance};
pub use view::{
    BlockedTask, DependentTask, OtherCopy, ProjectStatus, SprintStatus, Suggestion, Tally,
    TaskInReview, TaskSize, WorkInProgress,
};

/// What `project status` reports: `report` is what `--json` prints; `has_sprints` says whether the project has any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusReport {
    /// The status as `--json` prints it; the text output is made from it.
    pub report: ProjectStatus,
    /// Whether the project has sprints (the text then says so, and counts by sprint).
    pub has_sprints: bool,
}

fn name_of(task: &Task) -> String {
    task.name().unwrap_or_default().to_string()
}

fn id(task: &Task) -> Option<TaskId> {
    task.id().cloned()
}

/// Counts of each value a task has for `key`, in the order they come.
fn counts(tasks: &[&Task], key: impl Fn(&Task) -> Vec<String>) -> Tally {
    let mut found = Tally::default();
    for t in tasks {
        for value in key(t) {
            found.add(value);
        }
    }
    found
}

fn active_sprint(vocab: &Vocabulary, tasks: &[&Task]) -> Option<SprintStatus> {
    let active = vocab.active_sprint()?;
    let in_active: Vec<&&Task> = tasks
        .iter()
        .filter(|t| vocab.sprint_id_of(t) == Some(active.id()))
        .collect();
    let given = |value: Option<&str>| value.filter(|v| !v.is_empty()).map(String::from);
    let kind = |t: &Task| t.kind(vocab);
    Some(SprintStatus {
        id: Some(active.id().clone()),
        goal: given(active.goal()),
        due: active.due().map(ToString::to_string),
        release: active.release().cloned(),
        start: active.started_at(),
        done: in_active
            .iter()
            .filter(|t| kind(t) == Some(Kind::Done))
            .count(),
        tasks: in_active
            .iter()
            .filter(|t| kind(t) != Some(Kind::Skipped))
            .count(),
        review_pending: in_active
            .iter()
            .filter(|t| t.awaits_sprint_review())
            .map(|t| id(t))
            .collect(),
    })
}

/// `atm project status`: the overview of the tasks in the scope (`Filters` with sprint, backlog, release, component).
///
/// # Errors
/// An unknown sprint or release in the scope (exit code 2); task data that can't be read.
#[allow(clippy::too_many_lines)] // reason: one block per part of the report
pub fn status_report(project: &Project, scope: &Filters) -> Result<StatusReport> {
    let store = project.store();
    let vocab = store.vocabulary()?;
    let record = store.record()?;
    let all = store.list_tasks()?;
    let claims = project.local_record().read();
    let atm_db::StoredSize {
        working: file_bytes,
        archive: archive_bytes,
    } = store.stored_size();
    let archived = |id: &TaskId| crate::query::archived_task(store, id);
    let runtime = project.runtime();
    let foreign = |other: &atm_common::ForeignReference| crate::foreign::status(runtime, other);
    let in_scope = FilterGroups::new(project, scope)?;
    let tasks: Vec<&Task> = all
        .iter()
        .copied()
        .filter(|t| in_scope.keep_all(vocab, t))
        .collect();
    let kind = |t: &Task| t.kind(vocab);
    // A field a task doesn't have counts under `None`
    let or_none = |text: Option<&str>| vec![text.unwrap_or("None").to_string()];

    // The vocabulary's statuses first, in its order, then the others as they come
    let found = counts(&tasks, |t| or_none(t.status().map(StatusId::as_str)));
    let mut by_status = Tally::default();
    for s in &vocab.statuses {
        if let Some(n) = found.get(s.id.as_str()) {
            by_status.0.push((s.id.to_string(), n));
        }
    }
    for (s, n) in &found.0 {
        if by_status.get(s).is_none() {
            by_status.0.push((s.clone(), *n));
        }
    }

    let in_progress: Vec<WorkInProgress> = tasks
        .iter()
        .filter(|t| kind(t) == Some(Kind::Active))
        .map(|t| {
            let claim = t.id().and_then(|id| claims.claim(id));
            let by = claim
                .as_ref()
                .and_then(Claim::agent)
                .filter(|a| **a != "")
                .cloned()
                .or_else(|| t.worked_by().cloned());
            WorkInProgress {
                id: id(t),
                name: name_of(t),
                by,
            }
        })
        .collect();
    let mut waiting = Vec::new();
    for t in tasks.iter().filter(|t| kind(t) == Some(Kind::Todo)) {
        let on = unfinished_dependencies(vocab, &all, t, &archived, &foreign)?;
        if !on.is_empty() {
            waiting.push(DependentTask {
                id: id(t),
                name: name_of(t),
                on: on.into_iter().map(|(d, _)| d).collect(),
            });
        }
    }
    let mut blocked: Vec<BlockedTask> = tasks
        .iter()
        .filter(|t| kind(t) == Some(Kind::Blocked))
        .map(|t| BlockedTask {
            id: id(t),
            name: name_of(t),
            elsewhere: None,
            waiting_on: t.waiting_on(),
            questions: t.questions().cloned().collect(),
        })
        .collect();
    let mut in_review: Vec<TaskInReview> = tasks
        .iter()
        .filter(|t| kind(t) == Some(Kind::Review))
        .map(|t| TaskInReview {
            id: id(t),
            name: name_of(t),
            elsewhere: None,
            since: t.review_requested_at(),
            review: t
                .code_reviews()
                .filter_map(|link| link.reference().cloned())
                .last(),
        })
        .collect();

    // Blocked or in review in another worktree (T-204): this worktree's copy doesn't say so until the branches merge
    let listed: Vec<Option<TaskId>> = blocked
        .iter()
        .map(|b| b.id.clone())
        .chain(in_review.iter().map(|r| r.id.clone()))
        .collect();
    let here = store
        .working_copy()
        .and_then(|folder| WorktreePath::of(folder).ok());
    for (_, r) in claims.waiting_entries() {
        // An entry that isn't an object says nothing of a task
        if r == WaitingEntry::default() {
            continue;
        }
        let task = r.task().cloned();
        if r.worktree() == here.as_ref() || listed.contains(&task) {
            continue;
        }
        let name = task
            .as_ref()
            .and_then(|id| tasks.iter().rev().find(|t| t.id() == Some(id)))
            .map(|t| name_of(t))
            .unwrap_or_default();
        let elsewhere = Some(OtherCopy {
            branch: r.branch().cloned(),
        });
        if r.status().and_then(|s| vocab.kind_of_status(s)) == Some(Kind::Review) {
            in_review.push(TaskInReview {
                id: task,
                name,
                elsewhere,
                since: r.at(),
                review: None,
            });
        } else {
            blocked.push(BlockedTask {
                id: task,
                name,
                elsewhere,
                waiting_on: r.waiting_on(),
                questions: r.questions().cloned().collect(),
            });
        }
    }

    // Live claims only, as `atm loop next` reads them (ATM-667)
    let now = project.now();
    let live = claims.live(now);
    let found = next_task(
        vocab,
        record,
        &all,
        &live,
        here.as_ref(),
        &Selection::default(),
        None,
        false,
        &archived,
        &foreign,
        now,
    );
    let (next, reason) = found?;
    // The largest first, by their size as one line of JSON, then by ID (both from the largest down)
    let mut largest: Vec<(ByteCount, String, Option<TaskId>)> = tasks
        .iter()
        .map(|t| {
            let size = serde_json::to_string(t)
                .map_or_else(|_| ByteCount::default(), |text| ByteCount::of_text(&text));
            (size, t.id().map_or("", TaskId::as_str).to_string(), id(t))
        })
        .collect();
    largest.sort_by(|a, b| (b.0, &b.1).cmp(&(a.0, &a.1)));

    let sprint_of = |t: &Task| {
        vec![
            vocab
                .sprint_id_of(t)
                .map_or("backlog", SprintId::as_str)
                .to_string(),
        ]
    };
    let report = ProjectStatus {
        sprint: active_sprint(vocab, &all),
        tasks: tasks.len(),
        by_status,
        by_sprint: counts(&tasks, sprint_of),
        by_type: counts(&tasks, |t| or_none(t.task_type().map(TypeId::as_str))),
        by_label: counts(&tasks, |t| t.labels().map(ToString::to_string).collect()),
        in_progress,
        in_review,
        blocked,
        waiting_on_dependencies: waiting,
        next: next.map(|t| NamedTask {
            id: id(t),
            name: name_of(t),
            key: None,
        }),
        next_reason: reason,
        file_bytes,
        largest_tasks: largest
            .into_iter()
            .take(3)
            .map(|(bytes, _, id)| TaskSize { id, bytes })
            .collect(),
        archived: store.list_archived()?.len(),
        archive_bytes,
        // Whatever the scope: the loop's default selection never takes them
        open_in_closed_sprints: open_in_closed_sprints(vocab, record),
        // Never for a project that needs no archive (ATM-1083)
        suggest: crate::archive::keeps_an_archive(project)
            .ok()
            .and_then(|()| archive_hint(record, vocab, file_bytes, project.now()))
            .map(|archive| Suggestion { archive }),
    };
    Ok(StatusReport {
        report,
        has_sprints: !vocab.sprints.is_empty(),
    })
}

#[cfg(test)]
mod tests;
