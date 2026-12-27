use std::collections::HashMap;
use std::sync::Arc;

use atm_common::{Instant, Kind, Result, Sprint, SprintId, SprintState, Task, TaskId, Vocabulary};
use serde::Serialize;

use super::in_backlog;
use crate::project::Project;
use crate::task_digest::{PhasePlan, TaskDigest};

fn entered(task: &Task, sprint: &str) -> Option<Instant> {
    history(task)
        .rev()
        .find(|(name, _)| name.eq_ignore_ascii_case(sprint))
        .map(|(_, from)| from)
}

fn history(task: &Task) -> impl DoubleEndedIterator<Item = (String, Instant)> + '_ {
    task.sprint_history()
        .collect::<Vec<_>>()
        .into_iter()
        .filter_map(|e| Some((e.sprint()?.to_string(), e.from()?)))
}

fn added_mid_sprint(task: &Task, sprint: &Sprint) -> bool {
    let Some(start) = sprint.started_at() else {
        return false;
    };
    entered(task, sprint.id().as_str()).is_some_and(|from| from > start)
}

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

fn sprint_view(vocab: &Vocabulary, sprint: &Sprint, own: &[&Task], now: Instant) -> SprintView {
    let id = sprint.id().as_str();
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

fn with_planned<T>(
    project: &Project,
    f: impl FnOnce(&Vocabulary, &[&Task], &[&Task], bool) -> T,
) -> Result<T> {
    let data = project.data();
    let vocab = &data.vocabulary()?;
    let held = data.tasks(&atm_db::Query::new())?;
    let held_archive = data.archived_tasks()?;
    let working: Vec<&Task> = held.iter().collect();
    let archived: Vec<&Task> = held_archive.iter().collect();
    let phased = vocab.sprints.is_empty()
        && (!data.legacy_phases()?.is_empty()
            || working.iter().chain(&archived).any(|t| t.has_phase()));
    if !phased {
        return Ok(f(vocab, &working, &archived, false));
    }
    let settings = data.record(Vec::new())?;
    let plan = || {
        let record = &settings.with_tasks(held.clone());
        let (migrated, archived) =
            atm_db::planned_from_phases(record, &archived, vocab, project.now());
        let (planned, _, _) = Vocabulary::tolerant(&migrated);
        PhasePlan {
            vocabulary: planned,
            record: migrated,
            archived,
        }
    };
    let plan = match project.root() {
        Some(root) => {
            project
                .runtime()
                .task_digests()
                .phase_plan(&root.to_string_lossy(), &data, plan)?
        }
        None => Arc::new(plan()),
    };
    let (working, archived): (Vec<&Task>, Vec<&Task>) = (
        plan.record.tasks().iter().collect(),
        plan.archived.iter().collect(),
    );
    Ok(f(&plan.vocabulary, &working, &archived, true))
}

pub(crate) fn planned_vocabulary(project: &Project) -> Result<Vocabulary> {
    let vocab = project.data().vocabulary()?;
    if !vocab.sprints.is_empty() {
        return Ok(vocab);
    }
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
    if !project.data().vocabulary()?.sprints.is_empty() {
        return sprint_views_of(project, &TaskDigest::read(project)?);
    }
    sprint_views_read(project)
}

fn sprint_views_read(project: &Project) -> Result<SprintViews> {
    let now = project.now();
    with_planned(project, |vocab, working, archived, from_phases| {
        views_of(vocab, working, archived, from_phases, now)
    })
}

pub(crate) fn sprint_views_of(project: &Project, digest: &TaskDigest) -> Result<SprintViews> {
    let vocab = &project.data().vocabulary()?;
    let mut by_sprint: HashMap<&SprintId, Vec<&Task>> = HashMap::new();
    for entry in digest.tasks() {
        if let Some(sprint) = &entry.sprint {
            by_sprint.entry(sprint).or_default().push(&entry.task);
        }
    }
    let backlog = digest
        .tasks()
        .filter(|t| !t.archived && in_backlog(vocab, &t.task, false))
        .count();
    Ok(views_grouped(
        vocab,
        &by_sprint,
        backlog,
        false,
        project.now(),
    ))
}

fn views_of(
    vocab: &Vocabulary,
    working: &[&Task],
    archived: &[&Task],
    from_phases: bool,
    now: Instant,
) -> SprintViews {
    let mut by_sprint: HashMap<&SprintId, Vec<&Task>> = HashMap::new();
    for task in working.iter().chain(archived) {
        if let Some(sprint) = vocab.sprint_id_of(task) {
            by_sprint.entry(sprint).or_default().push(task);
        }
    }
    let backlog = working
        .iter()
        .filter(|t| in_backlog(vocab, t, false))
        .count();
    views_grouped(vocab, &by_sprint, backlog, from_phases, now)
}

fn views_grouped(
    vocab: &Vocabulary,
    by_sprint: &HashMap<&SprintId, Vec<&Task>>,
    backlog: usize,
    from_phases: bool,
    now: Instant,
) -> SprintViews {
    SprintViews {
        sprints: vocab
            .sprints
            .iter()
            .map(|s| {
                let own = by_sprint.get(s.id()).map_or(&[][..], Vec::as_slice);
                sprint_view(vocab, s, own, now)
            })
            .collect(),
        backlog,
        from_phases,
    }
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
        sprints_of(vocab, working, archived)
    })
}

pub(crate) struct SprintPlan {
    pub(crate) vocabulary: Vocabulary,
    pub(crate) places: HashMap<TaskId, TaskSprint>,
}

pub(crate) fn planned_task_sprints(project: &Project) -> Result<SprintPlan> {
    with_planned(project, |vocab, working, archived, _| SprintPlan {
        vocabulary: vocab.clone(),
        places: sprints_of(vocab, working, archived),
    })
}

fn sprints_of(
    vocab: &Vocabulary,
    working: &[&Task],
    archived: &[&Task],
) -> HashMap<TaskId, TaskSprint> {
    working
        .iter()
        .chain(archived)
        .filter_map(|t| Some((t.id()?.clone(), task_sprint(vocab, t)?)))
        .collect()
}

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
