//! What the page's header, scope bar and filters count and offer (ATM-1221), worked out here rather than from every
//! task loaded into the page: the tasks in each sprint and the backlog, by kind, and the values each filter can choose.
//! The working tasks and the archive's are tallied apart, as the page shows the archive only when asked.

use std::collections::{BTreeMap, BTreeSet};

use atm_common::task_page::ListCount;
use atm_common::{
    Actor, ComponentId, Instant, Kind, Label, PriorityId, ReleaseId, Result, SprintId, StatusId,
    TypeId,
};
use serde::Serialize;

use crate::project::Project;
use crate::query::{Filters, TaskView, task_views};

/// The working tasks' tally and the archive's (an empty one where the store keeps no archive).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, specta::Type)]
pub struct TaskTallies {
    pub working: TaskTally,
    pub archived: TaskTally,
}

/// One list's tasks counted: in all, by sprint, and the values its filters offer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, specta::Type)]
pub struct TaskTally {
    pub tasks: ListCount,
    /// Each sprint holding some of its tasks, in the sprints' name order; the backlog's (no sprint) last.
    pub sprints: Vec<SprintTally>,
    pub values: FilterValues,
    /// When its first task was created (ATM-1225: where the timeline's All starts); none without a creation time.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Instant)]
    pub first_created: Option<Instant>,
    /// How many problems a tolerant read found in its tasks (T-377), for the status bar.
    pub problems: ListCount,
}

/// A sprint's tasks in one list (`sprint` none: the backlog's).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, specta::Type)]
pub struct SprintTally {
    pub sprint: Option<SprintId>,
    pub tasks: ListCount,
    /// Those still open in a sprint that closed (the scope bar's leftovers, T-323).
    pub open_in_closed: ListCount,
    pub kinds: KindCounts,
}

/// Tasks by the kind of their status; one whose status has no kind counts as to do, as the page counts it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, specta::Type)]
pub struct KindCounts {
    pub todo: ListCount,
    pub active: ListCount,
    pub review: ListCount,
    pub blocked: ListCount,
    pub done: ListCount,
    pub skipped: ListCount,
}

impl KindCounts {
    fn add(&mut self, kind: Option<Kind>) {
        let count = match kind.unwrap_or(Kind::Todo) {
            Kind::Todo => &mut self.todo,
            Kind::Active => &mut self.active,
            Kind::Review => &mut self.review,
            Kind::Blocked => &mut self.blocked,
            Kind::Done => &mut self.done,
            Kind::Skipped => &mut self.skipped,
        };
        *count = ListCount::new(count.get() + 1);
    }
}

/// The values a list's tasks have in each filter group, each once, sorted by name (the page orders them by the
/// vocabulary): each task's effective release and priority, its stage and who worked on it, as its view says them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, specta::Type)]
pub struct FilterValues {
    pub release: Vec<ReleaseId>,
    pub component: Vec<ComponentId>,
    #[serde(rename = "type")]
    pub type_id: Vec<TypeId>,
    pub status: Vec<StatusId>,
    pub priority: Vec<PriorityId>,
    pub label: Vec<Label>,
    pub agent: Vec<Actor>,
    pub stage: Vec<String>,
}

/// The project's tasks tallied, the working ones and the archive's.
///
/// # Errors
/// Task data that can't be read.
pub fn task_tallies(project: &Project) -> Result<TaskTallies> {
    let working = task_views(project, &Filters::default())?;
    let archived = task_views(
        project,
        &Filters {
            archived: true,
            ..Filters::default()
        },
    )?;
    Ok(TaskTallies {
        working: tally(&working),
        archived: tally(&archived),
    })
}

/// One list's views tallied.
#[must_use]
pub fn tally(views: &[TaskView]) -> TaskTally {
    let mut sprints: BTreeMap<Option<SprintId>, SprintTally> = BTreeMap::new();
    let mut release = BTreeSet::new();
    let mut component = BTreeSet::new();
    let mut type_id = BTreeSet::new();
    let mut status = BTreeSet::new();
    let mut priority = BTreeSet::new();
    let mut label = BTreeSet::new();
    let mut agent = BTreeSet::new();
    let mut stage = BTreeSet::new();
    for view in views {
        let (task, derived) = (&view.task, &view.derived);
        let sprint = sprints
            .entry(derived.sprint.clone())
            .or_insert_with(|| SprintTally {
                sprint: derived.sprint.clone(),
                ..SprintTally::default()
            });
        sprint.tasks = ListCount::new(sprint.tasks.get() + 1);
        if derived.in_closed_sprint {
            sprint.open_in_closed = ListCount::new(sprint.open_in_closed.get() + 1);
        }
        sprint.kinds.add(derived.kind);
        release.extend(derived.effective_release.clone());
        component.extend(task.components().cloned());
        type_id.extend(task.task_type().cloned());
        status.extend(task.status().cloned());
        priority.insert(derived.priority.clone());
        label.extend(task.labels().cloned());
        agent.extend(task.worked_by().cloned());
        stage.extend(derived.stage.map(str::to_string));
    }
    // The backlog (no sprint) sorts first in the map; it is listed last
    let mut sprints: Vec<SprintTally> = sprints.into_values().collect();
    if sprints.first().is_some_and(|s| s.sprint.is_none()) {
        sprints.rotate_left(1);
    }
    TaskTally {
        tasks: ListCount::of_len(views.len()),
        sprints,
        values: FilterValues {
            release: release.into_iter().collect(),
            component: component.into_iter().collect(),
            type_id: type_id.into_iter().collect(),
            status: status.into_iter().collect(),
            priority: priority.into_iter().collect(),
            label: label.into_iter().collect(),
            agent: agent.into_iter().collect(),
            stage: stage.into_iter().collect(),
        },
        first_created: views.iter().filter_map(|v| v.task.created_at()).min(),
        problems: ListCount::of_len(
            views
                .iter()
                .filter_map(|v| v.derived.problems.as_ref())
                .map(Vec::len)
                .sum(),
        ),
    }
}

#[cfg(test)]
mod tests;
