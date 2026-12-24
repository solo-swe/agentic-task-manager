//! One task as the page's details show it (ATM-1222): its view, read by any reference people use (a key, an alias,
//! its UUID), from the working tasks or the archive, with what the details show of each task of this project it
//! links, so the page reads no other task to show them.

use atm_common::{Kind, Result, StatusId, Task, TaskId, TaskKey, TaskReference};
use serde::Serialize;

use crate::project::Project;
use crate::query::{Filters, TaskView, task_views};

/// `{task, linked}`.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct TaskDetail {
    pub task: TaskView,
    /// The tasks of this project it links (its dependencies, the tasks depending on it, those related to it either
    /// way, the one it duplicates and those duplicating it), each once, in that order; one in neither the working
    /// tasks nor the archive is left out.
    pub linked: Vec<LinkedTask>,
}

/// What the details show of a task another links to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct LinkedTask {
    pub id: TaskId,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = TaskKey)]
    pub key: Option<TaskKey>,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = StatusId)]
    pub status: Option<StatusId>,
    /// Its status's kind; none for a status the project doesn't define.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Kind)]
    pub kind: Option<Kind>,
    pub archived: bool,
}

/// The task `reference` names, with the tasks it links.
///
/// # Errors
/// A reference that names no task of the project (`NotFound`, saying why); task data that can't be read.
pub fn task_detail(project: &Project, reference: &str) -> Result<TaskDetail> {
    let id = project.resolve_task(reference)?;
    let store = project.store();
    let archived = store.get_task(&id)?.is_none();
    let filters = Filters {
        only: vec![id],
        archived,
        ..Filters::default()
    };
    let task = task_views(project, &filters)?
        .pop()
        .ok_or_else(|| crate::lookup::no_task(reference, false))?;
    let vocab = store.vocabulary()?;
    let record = store.record()?;
    let working = store.list_tasks()?;
    let archive = store.list_archived()?;
    let mut linked: Vec<LinkedTask> = Vec::new();
    for other in linked_ids(&task) {
        if linked.iter().any(|l| l.id == other) || task.id() == Some(&other) {
            continue;
        }
        let found = among(&working, &other)
            .map(|t| (t, false))
            .or_else(|| among(&archive, &other).map(|t| (t, true)));
        if let Some((t, archived)) = found {
            linked.push(LinkedTask {
                id: other,
                key: atm_common::keys::key_of(record, t),
                name: t.name().unwrap_or_default().to_owned(),
                status: t.status().cloned(),
                kind: t.kind(vocab),
                archived,
            });
        }
    }
    Ok(TaskDetail { task, linked })
}

/// The task of `tasks` with ID `id`.
fn among<'t>(tasks: &[&'t Task], id: &TaskId) -> Option<&'t Task> {
    tasks.iter().copied().find(|t| t.id() == Some(id))
}

/// The IDs of this project's tasks `view` links, in the order [`TaskDetail::linked`] lists them, repeats kept.
fn linked_ids(view: &TaskView) -> Vec<TaskId> {
    let own = |r: &TaskReference| match r {
        TaskReference::Task(id) => Some(id.clone()),
        TaskReference::Foreign(_) => None,
    };
    let t = &view.task;
    let d = &view.derived;
    t.dependencies()
        .filter_map(own)
        .chain(d.required_by.iter().cloned())
        .chain(t.related().filter_map(own))
        .chain(d.related_by.iter().cloned())
        .chain(t.duplicate_of().and_then(own))
        .chain(d.duplicated_by.iter().cloned())
        .collect()
}

#[cfg(test)]
mod tests;
