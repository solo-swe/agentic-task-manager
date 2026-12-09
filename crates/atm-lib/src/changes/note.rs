//! `atm task note`: a note on a task, whatever its status.

use atm_common::{Result, Task, task_id as id_of};
use atm_db::working::ChangeData;
use serde_json::Value;

use super::{archived_tasks, snapshot};
use crate::project::Project;

/// A note on a task, whatever its status (DM-4), at most 500 characters, as the project's actor. Returns the task.
///
/// # Errors
/// An unknown task (it says when the task is archived), a note too long, a store error.
pub fn add_task_note(project: &mut Project, task_id: &str, text: &str) -> Result<Task> {
    let actor = project.actor().map(String::from);
    let stamp = project.now_iso();
    project.change(|work: &mut ChangeData| {
        let (tasks, at) = snapshot(&work.document, task_id);
        let Some(at) = at else {
            let archived = archived_tasks(work)?
                .iter()
                .any(|t| id_of(t) == Some(task_id));
            return Err(crate::lookup::no_task(task_id, archived));
        };
        let mut task = tasks[at].clone();
        atm_common::edits::add_note(&mut task, "note", text, actor.as_deref(), &stamp, true)?;
        atm_common::edits::touch(&mut task, actor.as_deref(), &stamp);
        work.tasks()[at] = Value::Object(task.clone());
        Ok(task)
    })
}

#[cfg(test)]
mod tests;
