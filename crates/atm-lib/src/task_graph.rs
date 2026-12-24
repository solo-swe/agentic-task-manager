//! A project's tasks as the dependency graph draws them (ATM-1224): each task's node, what the graph and its filters
//! read of its view and nothing more (no description, notes, conversation or history), the archive's apart. A graph
//! is of every task, but not of their whole records.

use atm_common::{
    Actor, ComponentId, Kind, Label, PriorityId, ReleaseId, Result, SprintId, StatusId, TaskId,
    TaskKey, TaskReference, TypeId,
};
use serde::Serialize;

use crate::project::Project;
use crate::query::{Filters, TaskView, task_views};

/// The working tasks' nodes and the archive's (none where the store keeps no archive).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, specta::Type)]
pub struct TaskGraph {
    pub working: Vec<GraphNode>,
    pub archived: Vec<GraphNode>,
}

/// One task in the graph: its node's text, its edges (the tasks of this project it depends on), and the values the
/// page's filters and search read, as its view says them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct GraphNode {
    pub id: TaskId,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = TaskKey)]
    pub key: Option<TaskKey>,
    pub name: String,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    #[specta(type = TypeId)]
    pub type_id: Option<TypeId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = StatusId)]
    pub status: Option<StatusId>,
    /// Its status's kind; none for a status the project doesn't define.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Kind)]
    pub kind: Option<Kind>,
    /// Its effective priority.
    pub priority: PriorityId,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = SprintId)]
    pub sprint: Option<SprintId>,
    /// Its own release, else its sprint's.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = ReleaseId)]
    pub release: Option<ReleaseId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = String)]
    pub stage: Option<String>,
    pub labels: Vec<Label>,
    pub components: Vec<ComponentId>,
    /// Who worked on it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Actor)]
    pub agent: Option<Actor>,
    /// The tasks of this project it depends on; another project's aren't drawn.
    pub dependencies: Vec<TaskId>,
}

/// The graph of `project`'s tasks, the working tasks' and the archive's.
///
/// # Errors
/// Task data that can't be read.
pub fn task_graph(project: &Project) -> Result<TaskGraph> {
    let working = task_views(project, &Filters::default())?;
    let archived = task_views(
        project,
        &Filters {
            archived: true,
            ..Filters::default()
        },
    )?;
    Ok(TaskGraph {
        working: working.iter().filter_map(node_of).collect(),
        archived: archived.iter().filter_map(node_of).collect(),
    })
}

/// A view's node; none for a task without an ID, which no edge can name.
#[must_use]
pub fn node_of(view: &TaskView) -> Option<GraphNode> {
    let (task, derived) = (&view.task, &view.derived);
    Some(GraphNode {
        id: task.id()?.clone(),
        key: task.key().cloned(),
        name: task.name().unwrap_or_default().to_owned(),
        type_id: task.task_type().cloned(),
        status: task.status().cloned(),
        kind: derived.kind,
        priority: derived.priority.clone(),
        sprint: derived.sprint.clone(),
        release: derived.effective_release.clone(),
        stage: derived.stage.map(str::to_owned),
        labels: task.labels().cloned().collect(),
        components: task.components().cloned().collect(),
        agent: task.worked_by().cloned(),
        dependencies: task
            .dependencies()
            .filter_map(|d| match d {
                TaskReference::Task(id) => Some(id.clone()),
                TaskReference::Foreign(_) => None,
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests;
