use atm_common::{Collection, Result, TaskId};

use crate::project::Project;
use crate::query::{Filters, TaskView, page_of};
use crate::worktrees::{ShownCopy, shown_copies};

/// The view of the task `reference` names.
///
/// # Errors
/// A reference that names no task of the project (`NotFound`, saying why); task data that can't be read.
pub fn task_detail(project: &Project, reference: &str) -> Result<TaskView> {
    let id = project.resolve_task(reference)?;
    let archived = project.data().task(&id)?.is_none();
    let copies = if archived {
        Vec::new()
    } else {
        copy_of(project, &id)
    };
    let filters = Filters {
        only: vec![id],
        archived,
        ..Filters::default()
    };
    page_of(project, &filters, &copies)?
        .tasks
        .pop()
        .ok_or_else(|| crate::lookup::no_task(reference, false))
}

fn copy_of(project: &Project, id: &TaskId) -> Vec<ShownCopy> {
    if project.collection() != Collection::Tasks {
        return Vec::new();
    }
    shown_copies(project)
        .into_iter()
        .filter(|c| c.view.id() == Some(id))
        .collect()
}

#[cfg(test)]
mod tests;
