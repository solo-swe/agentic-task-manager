use atm_common::{CoordinationRecord, ProjectRecord, Result, Source, Task, TaskId, TaskReference};
use atm_db::ArchiveSupport;

use crate::project::Project;

fn task_of(reference: &TaskReference) -> Option<&TaskId> {
    match reference {
        TaskReference::Task(id) => Some(id),
        TaskReference::Foreign(_) => None,
    }
}

fn referenced(task: &Task) -> impl Iterator<Item = &TaskId> {
    task.dependencies()
        .chain(task.related())
        .chain(task.duplicate_of())
        .filter_map(task_of)
        .chain(task.sources().filter_map(|s| match s {
            Source::Task(r) => task_of(r),
            Source::Item(_) => None,
        }))
}

fn add(tasks: &mut Vec<Task>, more: Vec<Task>) {
    for task in more {
        if !tasks.iter().any(|t| t.id() == task.id()) {
            tasks.push(task);
        }
    }
}

fn missing(tasks: &[Task], ids: impl IntoIterator<Item = TaskId>) -> Vec<TaskId> {
    let mut wanted: Vec<TaskId> = Vec::new();
    for id in ids {
        if !tasks.iter().any(|t| t.id() == Some(&id)) && !wanted.contains(&id) {
            wanted.push(id);
        }
    }
    wanted
}

pub(crate) fn tasks_named(
    project: &Project,
    named: &[TaskId],
    local: &CoordinationRecord,
) -> Result<(ProjectRecord, Vec<Task>)> {
    let data = project.data();
    if matches!(data.store().capabilities().archive, ArchiveSupport::Kept) {
        return project.every_task_and_the_archive();
    }
    let mut ids: Vec<TaskId> = named.to_vec();
    ids.extend(local.claimed());
    ids.extend(local.waiting_entries().into_iter().map(|(id, _)| id));
    ids.extend(local.resolutions().into_iter().map(|(id, _)| id));
    let ids = missing(&[], ids);
    let mut tasks = data.tasks_with_ids(&ids)?;
    add(&mut tasks, data.tasks_naming(named)?);
    let wanted = missing(
        &tasks,
        tasks
            .iter()
            .flat_map(referenced)
            .cloned()
            .collect::<Vec<_>>(),
    );
    add(&mut tasks, data.tasks_with_ids(&wanted)?);
    let mut archived = Vec::new();
    for id in missing(&tasks, wanted) {
        if let Some(task) = data.archived_task(&id)? {
            archived.push(task);
        }
    }
    for id in named {
        if !tasks.iter().any(|t| t.id() == Some(id))
            && let Some(task) = data.archived_task(id)?
        {
            archived.push(task);
        }
    }
    Ok((project.settings_with(tasks)?, archived))
}

#[cfg(test)]
mod tests;
