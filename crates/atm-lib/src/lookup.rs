//! Finding a task in a change (ATM-681): its position among the working tasks, or the error every command gives for
//! one that isn't there, saying when it is archived; and one change run over the tasks of both files.

use atm_common::{Error, Result, Task, TaskId};
use atm_db::working::ChangeData;

/// The error for a task that isn't among the working tasks, as it was named (its ID, or the reference given);
/// `archived`, when the archive has it.
pub(crate) fn no_task(task_id: impl std::fmt::Display, archived: bool) -> Error {
    let hint = if archived {
        " (it is archived: atm db unarchive brings it back)"
    } else {
        ""
    };
    Error::NotFound(format!("no task {task_id}{hint}"))
}

fn has_id(task: &Task, task_id: &TaskId) -> bool {
    task.id() == Some(task_id)
}

/// The position of the task with this ID among the change's working tasks.
///
/// # Errors
/// [`no_task`] when it isn't there (saying when the archive has it); an archive that can't be read.
pub(crate) fn task_at(work: &mut ChangeData, task_id: &TaskId) -> Result<usize> {
    if let Some(at) = work.record.tasks().iter().position(|t| has_id(t, task_id)) {
        return Ok(at);
    }
    let archived = work.archive()?.tasks().iter().any(|t| has_id(t, task_id));
    Err(no_task(task_id, archived))
}

/// `change` run over the working tasks, then the archived ones (a rename: every task naming something follows it).
/// Returns what it counted in each, working first.
///
/// # Errors
/// An archive that can't be read.
pub(crate) fn in_both(
    work: &mut ChangeData,
    mut change: impl FnMut(&mut [Task]) -> usize,
) -> Result<(usize, usize)> {
    let working = change(work.record.tasks_mut());
    let archived = change(work.archive()?.tasks_mut());
    Ok((working, archived))
}

#[cfg(test)]
mod tests;
