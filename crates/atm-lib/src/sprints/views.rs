//! The sprints as the dashboard shows them (ATM-720, docs/dashboard-derived-state.md group E): each sprint in the
//! project's order with its figures by one rule each, and the backlog as `atm sprint list` counts it. Served with the
//! tasks, so the scope bar, the overview card and the CLI say the same.

use std::collections::HashMap;

use atm_common::{Instant, Kind, Result, Sprint, SprintId, SprintState, Task, TaskId, Vocabulary};
use serde::Serialize;

use super::in_backlog;
use crate::project::Project;

/// The task's sprint history entry for `sprint` (the last one, if it was there more than once): its `from`.
fn entered(task: &Task, sprint: &str) -> Option<Instant> {
    history(task)
        .rev()
        .find(|(name, _)| name.eq_ignore_ascii_case(sprint))
        .map(|(_, from)| from)
}

/// The task's sprint history as (sprint, from), oldest first; entries without either left out.
fn history(task: &Task) -> impl DoubleEndedIterator<Item = (String, Instant)> + '_ {
    task.sprint_history()
        .collect::<Vec<_>>()
        .into_iter()
        .filter_map(|e| Some((e.sprint()?.to_string(), e.from()?)))
}

/// Pulled into the sprint after it started: its entry for the sprint begins after the sprint's start (SR-4.5).
fn added_mid_sprint(task: &Task, sprint: &Sprint) -> bool {
    let Some(start) = sprint.started_at() else {
        return false;
    };
    entered(task, sprint.id().as_str()).is_some_and(|from| from > start)
}

/// How many sprints the task was carried through before `sprint`: the other sprints it was in before it entered this
/// one (SR-4.5); 0 when it started here.
fn carried_through(task: &Task, sprint: &str) -> usize {
    let Some(from) = entered(task, sprint) else {
        return 0;
    };
    let mut earlier: Vec<String> = history(task)
        .filter(|(name, at)| *at < from && !name.eq_ignore_ascii_case(sprint))
        .map(|(name, _)| name.to_lowercase())
        .collect();
    earlier.sort();
    earlier.dedup();
    earlier.len()
}

/// Done of a sprint's tasks but the skipped. The one percent rule (ATM-720): a sprint with none left to count is
/// 100 %, in the sprint views and the summary alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
pub struct SprintProgress {
    pub done: usize,
    /// Its tasks but the skipped.
    pub total: usize,
    pub percent: i64,
}

impl SprintProgress {
    /// The progress of a sprint whose tasks have these kinds (`None`: a status of no kind, counted in the total).
    pub(crate) fn of(own: &[Option<Kind>]) -> Self {
        let count = |kind: Kind| own.iter().filter(|k| **k == Some(kind)).count();
        let done = count(Kind::Done);
        let total = own.len() - count(Kind::Skipped);
        Self {
            done,
            total,
            percent: if total > 0 {
                crate::summary::percent(done, total)
            } else {
                100
            },
        }
    }
}

/// How long an open sprint has to its due date: none for a closed one or one without a due date. Each field is left
/// out where it is served when it has no value.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, specta::Type)]
pub struct SprintDeadline {
    /// Days to the due date, by the project's day; negative once it is overdue.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = i64)]
    pub days_left: Option<i64>,
    /// The due date's last local second.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Instant)]
    pub due_end: Option<Instant>,
}

impl SprintDeadline {
    /// The sprint's deadline at `now`.
    pub(crate) fn of(sprint: &Sprint, now: Instant) -> Self {
        match sprint
            .due()
            .filter(|_| sprint.state() != SprintState::Closed)
        {
            Some(due) => Self {
                days_left: now.days_until(due),
                due_end: Instant::end_of_day(due),
            },
            None => Self::default(),
        }
    }
}

/// A sprint as atm serves and prints it: its entry as the task file has it, then its state when the file leaves it to
/// the default (planned).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SprintDetails {
    #[serde(flatten)]
    sprint: Sprint,
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<SprintState>,
}

const _: () = {
    /// As the page reads it: a state always, the stored one or the default.
    #[derive(Serialize, specta::Type)]
    #[serde(rename = "SprintDetails")]
    struct ServedSprintDetails {
        #[serde(flatten)]
        sprint: Sprint,
        state: SprintState,
    }

    impl specta::Type for SprintDetails {
        fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
            <ServedSprintDetails as specta::Type>::definition(types)
        }
    }
};

impl SprintDetails {
    /// What atm serves of `sprint`.
    #[must_use]
    pub fn of(sprint: Sprint) -> Self {
        let state = (!sprint.stores_state()).then(|| sprint.state());
        Self { sprint, state }
    }

    /// The sprint served.
    #[must_use]
    pub fn sprint(&self) -> &Sprint {
        &self.sprint
    }
}

/// A sprint as the dashboard shows it: its stored fields, its progress, how many of its tasks were pulled in after it
/// started (`added`), were in another sprint before (`carried`) or wait for the end-of-sprint review
/// (`review_pending`), and its deadline.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct SprintView {
    #[serde(flatten)]
    pub sprint: SprintDetails,
    #[serde(flatten)]
    pub progress: SprintProgress,
    pub added: usize,
    pub carried: usize,
    pub review_pending: usize,
    #[serde(flatten)]
    pub deadline: SprintDeadline,
}

fn sprint_view(vocab: &Vocabulary, sprint: &Sprint, tasks: &[&Task], now: Instant) -> SprintView {
    let id = sprint.id().as_str();
    let own: Vec<&&Task> = tasks
        .iter()
        .filter(|t| vocab.sprint_id_of(t) == Some(sprint.id()))
        .collect();
    let kinds: Vec<Option<Kind>> = own.iter().map(|t| t.kind(vocab)).collect();
    let count = |f: &dyn Fn(&Task) -> bool| own.iter().filter(|t| f(t)).count();
    SprintView {
        sprint: SprintDetails::of(sprint.clone()),
        progress: SprintProgress::of(&kinds),
        added: count(&|t| added_mid_sprint(t, sprint)),
        carried: count(&|t| carried_through(t, id) > 0),
        review_pending: count(&Task::awaits_sprint_review),
        deadline: SprintDeadline::of(sprint, now),
    }
}

/// The sprints and tasks the views count, given to `f` as (vocabulary, working tasks, archived tasks): the project's
/// own; for a project not migrated to sprints yet (phases, no `meta.sprints`), those `atm db migrate` would make of
/// its phases (SR-8.1, the migration's rule, on a copy), so it shows the sprints it will have.
fn with_planned<T>(
    project: &Project,
    f: impl FnOnce(&Vocabulary, &[&Task], &[&Task], bool) -> T,
) -> Result<T> {
    let store = project.store();
    let vocab = store.vocabulary()?;
    let working = store.list_tasks()?;
    let archived = store.list_archived()?;
    let phased = vocab.sprints.is_empty()
        && (store.record()?.has_phases() || working.iter().chain(&archived).any(|t| t.has_phase()));
    if !phased {
        return Ok(f(vocab, &working, &archived, false));
    }
    let (migrated, archived) =
        atm_db::planned_from_phases(store.record()?, &archived, vocab, project.now());
    let (planned, _, _) = Vocabulary::tolerant(migrated.info());
    let working: Vec<Task> = migrated.tasks().to_vec();
    let (working, archived): (Vec<&Task>, Vec<&Task>) =
        (working.iter().collect(), archived.iter().collect());
    Ok(f(&planned, &working, &archived, true))
}

/// The project's vocabulary with the sprints the views count: its own, or for an unmigrated project those its phases
/// would make (as [`with_planned`]), so the stats (ATM-722) see the same sprints as the sprint views.
///
/// # Errors
/// A task file that can't be read.
pub(crate) fn planned_vocabulary(project: &Project) -> Result<Vocabulary> {
    with_planned(project, |vocab, _, _, _| vocab.clone())
}

/// The project's sprints for the dashboard: each in its order (closed ones too) with its figures over the working
/// tasks and the archive, how many unfinished tasks are in no sprint, and whether the sprints are an unmigrated
/// project's phases (which can't be changed until `atm db migrate`).
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct SprintViews {
    pub sprints: Vec<SprintView>,
    pub backlog: usize,
    pub from_phases: bool,
}

/// The project's sprints for the dashboard.
///
/// # Errors
/// A task file that can't be read.
pub fn sprint_views(project: &Project) -> Result<SprintViews> {
    let now = project.now();
    with_planned(project, |vocab, working, archived, from_phases| {
        let all: Vec<&Task> = working.iter().chain(archived).copied().collect();
        SprintViews {
            sprints: vocab
                .sprints
                .iter()
                .map(|s| sprint_view(vocab, s, &all, now))
                .collect(),
            backlog: working
                .iter()
                .filter(|t| in_backlog(vocab, t, false))
                .count(),
            from_phases,
        }
    })
}

/// A task's place in the sprints, as the views count them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskSprint {
    /// Its sprint's name as the project writes it (matched in any case); for an unmigrated project, its phase's sprint.
    pub sprint: SprintId,
    /// How many sprints it was carried through before this one.
    pub carried: usize,
    /// Its sprint is closed (ATM-719: an unfinished task left there, which the loop never takes).
    pub closed: bool,
}

/// Each task's sprint, by task ID (working and archived tasks). A task in no sprint, or one the project doesn't define,
/// isn't listed.
///
/// # Errors
/// A task file that can't be read.
pub fn task_sprints(project: &Project) -> Result<HashMap<TaskId, TaskSprint>> {
    with_planned(project, |vocab, working, archived, _| {
        working
            .iter()
            .chain(archived)
            .filter_map(|t| Some((t.id()?.clone(), task_sprint(vocab, t)?)))
            .collect()
    })
}

/// Task `t`'s place in `vocab`'s sprints: none for a task in no sprint, or one `vocab` doesn't define. A migrated
/// project's, read from the task alone (ATM-1255); [`task_sprints`] works out an unmigrated one's from its phases.
pub(crate) fn task_sprint(vocab: &Vocabulary, t: &Task) -> Option<TaskSprint> {
    let found = vocab.sprint_of(t)?;
    let sprint = found.id().clone();
    Some(TaskSprint {
        carried: carried_through(t, sprint.as_str()),
        closed: found.state() == SprintState::Closed,
        sprint,
    })
}

#[cfg(test)]
mod tests;
