use atm_common::{Error, Result, Task, TaskId};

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

pub(crate) fn archived_among(project: &crate::Project, ids: &[TaskId]) -> Result<Vec<TaskId>> {
    let data = project.data();
    let mut archived = Vec::new();
    for id in ids {
        if data.archived_task(id)?.is_some() {
            archived.push(id.clone());
        }
    }
    Ok(archived)
}

pub(crate) fn position_in(
    record: &atm_common::ProjectRecord,
    task_id: &TaskId,
    archived: &[TaskId],
) -> Result<usize> {
    record
        .tasks()
        .iter()
        .position(|t| has_id(t, task_id))
        .ok_or_else(|| no_task(task_id, archived.contains(task_id)))
}

#[cfg(test)]
mod tests;
