//! `atm project status`: the overview (the Python atm's `lib/query.py` `status_report`): the active sprint, the counts,
//! what is in progress, in review, blocked or waiting, the next task by the loop's rule, the files' sizes and hints.

use atm_common::PathText;
use atm_common::archive::{archive_hint, open_in_closed_sprints};
use atm_common::coordination::WaitingEntry;
use atm_common::py::dumps;
use atm_common::rules::unfinished_dependencies;
use atm_common::{Claim, Kind, Result, Task, Vocabulary};

use crate::loop_rules::{Selection, next_task};
use crate::project::Project;
use crate::query::{Filters, Scope};
use crate::summary::NamedTask;

mod view;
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

use atm_common::task_id as id_of;

fn name_of(task: &Task) -> String {
    task.name().unwrap_or_default().to_string()
}

fn id(task: &Task) -> Option<String> {
    task.id().map(String::from)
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
        id: given(Some(active.id())),
        goal: given(active.goal()),
        due: given(active.due()),
        release: given(active.release()),
        start: given(active.started_at()),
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
#[allow(clippy::too_many_lines)] // reason: one block per part of the report, as the Python atm's status_report has them
pub fn status_report(project: &Project, scope: &Filters) -> Result<StatusReport> {
    let store = project.store();
    let vocab = store.vocabulary()?;
    let record = store.record()?;
    let all = store.list_tasks()?;
    let claims = store.read_coordination();
    let (file_bytes, archive_bytes) = store.sizes();
    let archived = |id: &str| crate::query::archived_task(store, id);
    let runtime = crate::AtmRuntime::of_project(project);
    let foreign = |other: &atm_common::ForeignReference| crate::foreign::status(&runtime, other);
    let in_scope = Scope::new(vocab, scope)?;
    let tasks: Vec<&Task> = all
        .iter()
        .copied()
        .filter(|t| in_scope.keeps(vocab, t))
        .collect();
    let kind = |t: &Task| t.kind(vocab);
    // A field a task doesn't have counts under `None`, as the Python atm's `str(None)` named it
    let or_none = |text: Option<&str>| vec![text.unwrap_or("None").to_string()];

    // The vocabulary's statuses first, in its order, then the others as they come
    let found = counts(&tasks, |t| or_none(t.status()));
    let mut by_status = Tally::default();
    for s in &vocab.statuses {
        if let Some(n) = found.get(&s.id) {
            by_status.0.push((s.id.clone(), n));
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
            let claim = id_of(t).and_then(|id| claims.claim(id));
            let by = claim
                .as_ref()
                .and_then(Claim::agent)
                .filter(|a| !a.is_empty())
                .or_else(|| t.worker());
            WorkInProgress {
                id: id(t),
                name: name_of(t),
                by: by.map(String::from),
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
            waiting_on: t.waiting_on().map(String::from),
            questions: t.questions().map(String::from).collect(),
        })
        .collect();
    let mut in_review: Vec<TaskInReview> = tasks
        .iter()
        .filter(|t| kind(t) == Some(Kind::Review))
        .map(|t| TaskInReview {
            id: id(t),
            name: name_of(t),
            elsewhere: None,
            since: t.review_requested_at().map(String::from),
        })
        .collect();

    // Blocked or in review in another worktree (T-204): this worktree's copy doesn't say so until the branches merge
    let listed: Vec<Option<String>> = blocked
        .iter()
        .map(|b| b.id.clone())
        .chain(in_review.iter().map(|r| r.id.clone()))
        .collect();
    let here = store.working_copy().map(PathText::shown);
    for (_, r) in claims.waiting_entries() {
        // An entry that isn't an object says nothing of a task
        if r == WaitingEntry::default() {
            continue;
        }
        let task = r.task().map(String::from);
        if r.worktree() == here.as_deref() || listed.contains(&task) {
            continue;
        }
        let name = r
            .task()
            .and_then(|id| tasks.iter().rev().find(|t| id_of(t) == Some(id)))
            .map(|t| name_of(t))
            .unwrap_or_default();
        let elsewhere = Some(OtherCopy {
            branch: r.branch().map(String::from),
        });
        if r.status().and_then(|s| vocab.kind_of_name(s)) == Some(Kind::Review) {
            in_review.push(TaskInReview {
                id: task,
                name,
                elsewhere,
                since: r.at().map(String::from),
            });
        } else {
            blocked.push(BlockedTask {
                id: task,
                name,
                elsewhere,
                waiting_on: r.waiting_on().map(String::from),
                questions: r.questions().map(String::from).collect(),
            });
        }
    }

    // Live claims only, as `atm loop next` reads them (ATM-667)
    let now = project.now();
    let live = claims.live(now);
    let (next, reason) = next_task(
        vocab,
        record,
        &all,
        &live,
        here.as_deref(),
        &Selection::default(),
        None,
        false,
        &archived,
        &foreign,
        now,
    )?;
    // The largest first, by their size as one line of JSON, then by ID (both from the largest down)
    let mut largest: Vec<(usize, String, Option<String>)> = tasks
        .iter()
        .map(|t| {
            let size = dumps(&t.to_value()).chars().count();
            (size, t.id().unwrap_or("None").to_string(), id(t))
        })
        .collect();
    largest.sort_by(|a, b| (b.0, &b.1).cmp(&(a.0, &a.1)));

    let sprint_of = |t: &Task| vec![vocab.sprint_id_of(t).unwrap_or("backlog").to_string()];
    let report = ProjectStatus {
        sprint: active_sprint(vocab, &all),
        tasks: tasks.len(),
        by_status,
        by_sprint: counts(&tasks, sprint_of),
        by_type: counts(&tasks, |t| or_none(t.task_type())),
        by_label: counts(&tasks, |t| t.labels().map(String::from).collect()),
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
        suggest: archive_hint(record, vocab, file_bytes, project.now())
            .map(|archive| Suggestion { archive }),
    };
    Ok(StatusReport {
        report,
        has_sprints: !vocab.sprints.is_empty(),
    })
}

#[cfg(test)]
mod tests;
