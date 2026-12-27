use atm_common::{Actor, Result};
use serde::Serialize;

use crate::project::Project;
use crate::query::{Filters, TaskView, task_views};
use crate::task_digest::{DigestEntry, TaskDigest};
use crate::task_graph::{GraphNode, digest_node, in_number_order, node_of};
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
    if crate::tally::digest_covers(project, &Filters::default())? {
        return agent_work_of(project, &TaskDigest::read(project)?);
    }
    agent_work_read(project)
}

/// The same, from `digest`: the tasks' work and nodes as the digest holds them, in number order (ATM-1364).
///
/// # Errors
/// The vocabulary can't be read.
pub(crate) fn agent_work_of(project: &Project, digest: &TaskDigest) -> Result<AgentWork> {
    let vocab = &project.data().vocabulary()?;
    let now = project.now();
    let mut working: Vec<&DigestEntry> = digest.tasks().filter(|t| !t.archived).collect();
    let mut archived: Vec<&DigestEntry> = digest.tasks().filter(|t| t.archived).collect();
    working.sort_by(|a, b| in_number_order(a, b));
    archived.sort_by(|a, b| in_number_order(a, b));
    let node = |entry: &&DigestEntry| {
        Some(WorkNode {
            work: entry.work_now(vocab, now)?,
            node: digest_node(vocab, entry)?,
            completed_by: entry.task.completed_by().cloned(),
        })
    };
    Ok(AgentWork {
        working: working.iter().filter_map(node).collect(),
        archived: archived.iter().filter_map(node).collect(),
    })
}

fn agent_work_read(project: &Project) -> Result<AgentWork> {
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

fn work_node_of(view: &TaskView) -> Option<WorkNode> {
    Some(WorkNode {
        work: view.derived.work.clone()?,
        node: node_of(view)?,
        completed_by: view.task.completed_by().cloned(),
    })
}

#[cfg(test)]
mod tests;
