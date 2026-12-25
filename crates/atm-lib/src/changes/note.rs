use atm_common::task::{NoteKind, NoteText};
use atm_common::{Result, Task, TaskId};

use crate::project::Project;

/// A note on a task, whatever its status (DM-4), at most 20,000 characters, as the project's actor. Returns the task.
///
/// # Errors
/// An unknown task (it says when the task is archived), a note too long, a store error.
pub fn add_task_note(project: &mut Project, task_id: &TaskId, text: &str) -> Result<Task> {
    let actor = project.actor().cloned();
    let stamp = project.now();
    let changed = project.change_task(task_id, |task| {
        let text = NoteText::try_from(text)?;
        task.add_note(NoteKind::Note, &text, actor.as_ref(), stamp);
        task.touch(actor.as_ref(), stamp);
        Ok(task.clone())
    })?;
    match changed {
        Some(task) => Ok(task),
        None => Err(not_working(project, task_id)),
    }
}

pub(crate) fn not_working(project: &Project, task_id: &TaskId) -> atm_common::Error {
    let archived = project
        .store()
        .get_archived_task(task_id)
        .is_ok_and(|found| found.is_some());
    crate::lookup::no_task(task_id, archived)
}

#[cfg(test)]
mod tests;
