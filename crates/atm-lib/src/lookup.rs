use atm_common::{Error, Result, Task, TaskId};
use atm_db::working::ChangeData;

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

pub(crate) fn task_at(work: &mut ChangeData, task_id: &TaskId) -> Result<usize> {
    if let Some(at) = work.record.tasks().iter().position(|t| has_id(t, task_id)) {
        return Ok(at);
    }
    let archived = work.archive()?.tasks().iter().any(|t| has_id(t, task_id));
    Err(no_task(task_id, archived))
}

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
