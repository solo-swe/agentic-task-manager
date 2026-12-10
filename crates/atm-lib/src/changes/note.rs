//! `atm task note`: a note on a task, whatever its status.

use atm_common::task::{NoteKind, NoteText};
use atm_common::{Result, Task, task_id as id_of};
use atm_db::working::ChangeData;

use super::{archived_tasks, snapshot};
use crate::project::Project;

/// A note on a task, whatever its status (DM-4), at most 500 characters, as the project's actor. Returns the task.
///
/// # Errors
/// An unknown task (it says when the task is archived), a note too long, a store error.
pub fn add_task_note(project: &mut Project, task_id: &str, text: &str) -> Result<Task> {
    let actor = project.actor().cloned();
    let stamp = project.now();
    project.change(|work: &mut ChangeData| {
        let (tasks, at) = snapshot(&work.record, task_id);
        let Some(at) = at else {
            let archived = archived_tasks(work)?
                .iter()
                .any(|t| id_of(t) == Some(task_id));
            return Err(crate::lookup::no_task(task_id, archived));
        };
        let text = NoteText::try_from(text)?;
        let mut task = tasks[at].clone();
        task.add_note(NoteKind::Note, &text, actor.as_ref(), stamp);
        task.touch(actor.as_ref(), stamp);
        work.tasks()[at] = task.clone();
        Ok(task)
    })
}

#[cfg(test)]
mod tests;
