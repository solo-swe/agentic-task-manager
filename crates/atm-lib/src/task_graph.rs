use atm_common::{
    Actor, ComponentId, Kind, Label, PriorityId, ReleaseId, Result, SprintId, StatusId, TaskId,
    TaskKey, TaskReference, TypeId, Vocabulary,
};
use serde::Serialize;

use crate::project::Project;
use crate::query::{Filters, TaskView, task_views};
use crate::task_digest::{DigestEntry, TaskDigest};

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
    if crate::tally::digest_covers(project, &Filters::default())? {
        return task_graph_of(project, &TaskDigest::read(project)?);
    }
    task_graph_read(project)
}

fn task_graph_read(project: &Project) -> Result<TaskGraph> {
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

pub(crate) fn task_graph_of(project: &Project, digest: &TaskDigest) -> Result<TaskGraph> {
    let vocab = &project.data().vocabulary()?;
    let mut working: Vec<&DigestEntry> = digest.tasks().filter(|t| !t.archived).collect();
    let mut archived: Vec<&DigestEntry> = digest.tasks().filter(|t| t.archived).collect();
    working.sort_by(|a, b| in_number_order(a, b));
    archived.sort_by(|a, b| in_number_order(a, b));
    Ok(TaskGraph {
        working: working
            .iter()
            .filter_map(|t| digest_node(vocab, t))
            .collect(),
        archived: archived
            .iter()
            .filter_map(|t| digest_node(vocab, t))
            .collect(),
    })
}

pub(crate) fn in_number_order(a: &DigestEntry, b: &DigestEntry) -> std::cmp::Ordering {
    let unnumbered_last =
        |entry: &DigestEntry| (entry.task.number().is_none(), entry.task.number());
    unnumbered_last(a)
        .cmp(&unnumbered_last(b))
        .then_with(|| atm_common::rules::natural_cmp(shown_id(a), shown_id(b)))
}

fn shown_id(entry: &DigestEntry) -> &str {
    entry.task.id().map_or("", TaskId::as_str)
}

pub(crate) fn digest_node(vocab: &Vocabulary, entry: &DigestEntry) -> Option<GraphNode> {
    let task = &entry.task;
    Some(GraphNode {
        id: task.id()?.clone(),
        key: entry.key.clone(),
        name: task.name().unwrap_or_default().to_owned(),
        type_id: task.task_type().cloned(),
        status: task.status().cloned(),
        kind: entry.kind,
        priority: vocab.priority_of(task),
        sprint: crate::sprints::task_sprint(vocab, task).map(|p| p.sprint),
        release: entry.release.clone(),
        stage: crate::query::task_stage(vocab, task).map(str::to_owned),
        labels: task.labels().cloned().collect(),
        components: task.components().cloned().collect(),
        agent: task.worked_by().cloned(),
        dependencies: own_dependencies(task),
    })
}

fn own_dependencies(task: &atm_common::Task) -> Vec<TaskId> {
    task.dependencies()
        .filter_map(|d| match d {
            TaskReference::Task(id) => Some(id.clone()),
            TaskReference::Foreign(_) => None,
        })
        .collect()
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
        dependencies: own_dependencies(task),
    })
}

#[cfg(test)]
mod tests;
