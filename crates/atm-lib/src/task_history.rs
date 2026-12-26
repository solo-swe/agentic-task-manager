use atm_common::task::HistoryEntry;
use atm_common::{Actor, BlockedOn, Instant, Result, TaskResolution};
use serde::Serialize;

use crate::project::Project;
use crate::query::{Filters, TaskView, task_views};
use crate::task_digest::{DigestEntry, TaskDigest};
use crate::task_graph::{GraphNode, node_of};
use crate::work::Work;

/// The working tasks' history and the archive's (none where the store keeps no archive).
#[derive(Debug, Clone, Default, PartialEq, Serialize, specta::Type)]
pub struct TaskHistory {
    pub working: Vec<HistoryNode>,
    pub archived: Vec<HistoryNode>,
}

/// A task as the charts read it: its node, and what of its history they count. What it hasn't is left out.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct HistoryNode {
    #[serde(flatten)]
    pub node: GraphNode,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Instant)]
    pub created_at: Option<Instant>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Instant)]
    pub updated_at: Option<Instant>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Instant)]
    pub started_at: Option<Instant>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Instant)]
    pub review_requested_at: Option<Instant>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Instant)]
    pub blocked_at: Option<Instant>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Instant)]
    pub completed_at: Option<Instant>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Instant)]
    pub skipped_at: Option<Instant>,
    /// Who it waits on while blocked.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = BlockedOn)]
    pub waiting_on: Option<BlockedOn>,
    /// Done together with the user: its time includes waiting on them.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub with_user: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Actor)]
    pub completed_by: Option<Actor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = TaskResolution)]
    pub resolution: Option<TaskResolution>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Work)]
    pub work: Option<Work>,
    /// Whether agent work is left on it, as its view says (the burndown's forecast ends at what waits on people).
    pub agent_work: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reviews: Vec<HistoryEntry>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<HistoryEntry>,
}

/// The history of `project`'s tasks, the working tasks' and the archive's.
///
/// # Errors
/// Task data that can't be read.
pub fn task_history(project: &Project) -> Result<TaskHistory> {
    if crate::tally::digest_covers(project, &Filters::default())? {
        return task_history_of(project, &TaskDigest::read(project)?);
    }
    task_history_read(project)
}

fn task_history_read(project: &Project) -> Result<TaskHistory> {
    let working = task_views(project, &Filters::default())?;
    let archived = task_views(
        project,
        &Filters {
            archived: true,
            ..Filters::default()
        },
    )?;
    Ok(TaskHistory {
        working: working.iter().filter_map(history_node_of).collect(),
        archived: archived.iter().filter_map(history_node_of).collect(),
    })
}

pub(crate) fn task_history_of(project: &Project, digest: &TaskDigest) -> Result<TaskHistory> {
    let vocab = &project.data().vocabulary()?;
    let now = project.now();
    let answers = digest.waiting_answers(project, vocab);
    let node = |entry: &&DigestEntry| -> Option<HistoryNode> {
        let task = &entry.task;
        Some(HistoryNode {
            node: crate::task_graph::digest_node(vocab, entry)?,
            created_at: task.created_at(),
            updated_at: task.updated_at(),
            started_at: task.started_at(),
            review_requested_at: task.review_requested_at(),
            blocked_at: task.blocked_at(),
            completed_at: task.completed_at(),
            skipped_at: task.skipped_at(),
            waiting_on: task.waiting_on(),
            with_user: task.is_with_user(),
            completed_by: task.completed_by().cloned(),
            resolution: entry.resolution,
            work: entry.work_now(vocab, now),
            agent_work: entry
                .id()
                .and_then(|id| answers.get(id))
                .is_some_and(|a| a.agent_work),
            reviews: task.review_rounds().cloned().collect(),
            blocks: task.blocks().cloned().collect(),
        })
    };
    let mut working: Vec<&DigestEntry> = digest.tasks().filter(|t| !t.archived).collect();
    let mut archived: Vec<&DigestEntry> = digest.tasks().filter(|t| t.archived).collect();
    working.sort_by(|a, b| crate::task_graph::in_number_order(a, b));
    archived.sort_by(|a, b| crate::task_graph::in_number_order(a, b));
    Ok(TaskHistory {
        working: working.iter().filter_map(node).collect(),
        archived: archived.iter().filter_map(node).collect(),
    })
}

fn history_node_of(view: &TaskView) -> Option<HistoryNode> {
    let task = &view.task;
    Some(HistoryNode {
        node: node_of(view)?,
        created_at: task.created_at(),
        updated_at: task.updated_at(),
        started_at: task.started_at(),
        review_requested_at: task.review_requested_at(),
        blocked_at: task.blocked_at(),
        completed_at: task.completed_at(),
        skipped_at: task.skipped_at(),
        waiting_on: task.waiting_on(),
        with_user: task.is_with_user(),
        completed_by: task.completed_by().cloned(),
        resolution: view.derived.resolution,
        work: view.derived.work.clone(),
        agent_work: view.derived.agent_work,
        reviews: task.review_rounds().cloned().collect(),
        blocks: task.blocks().cloned().collect(),
    })
}

#[cfg(test)]
mod tests;
