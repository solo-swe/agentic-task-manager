//! A project's agent work as the Agents tab draws it (ATM-1231): each task that holds work, its graph node (what the
//! page's filters and search read of its view, [`crate::task_graph`]) with its work by atm's one rule (ATM-721) and who
//! finished it, the archive's apart. Not the tasks' whole records.

use atm_common::{Actor, Result};
use serde::Serialize;

use crate::project::Project;
use crate::query::{Filters, TaskView, task_views};
use crate::task_graph::{GraphNode, node_of};
use crate::work::Work;

/// The working tasks' work and the archive's (none where the store keeps no archive).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, specta::Type)]
pub struct AgentWork {
    pub working: Vec<WorkNode>,
    pub archived: Vec<WorkNode>,
}

/// A task that holds work: its node, its work, and who finished it (a reviewer's approval shows on its bar).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct WorkNode {
    #[serde(flatten)]
    pub node: GraphNode,
    pub work: Work,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Actor)]
    pub completed_by: Option<Actor>,
}

/// The work of `project`'s tasks, the working tasks' and the archive's.
///
/// # Errors
/// Task data that can't be read.
pub fn agent_work(project: &Project) -> Result<AgentWork> {
    let working = task_views(project, &Filters::default())?;
    let archived = task_views(
        project,
        &Filters {
            archived: true,
            ..Filters::default()
        },
    )?;
    Ok(AgentWork {
        working: working.iter().filter_map(work_node_of).collect(),
        archived: archived.iter().filter_map(work_node_of).collect(),
    })
}

/// A view's work node; none for a task without work or an ID.
fn work_node_of(view: &TaskView) -> Option<WorkNode> {
    Some(WorkNode {
        work: view.derived.work.clone()?,
        node: node_of(view)?,
        completed_by: view.task.completed_by().cloned(),
    })
}

#[cfg(test)]
mod tests;
