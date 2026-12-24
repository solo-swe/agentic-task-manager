//! One task as the page's details show it (ATM-1222): its view, read by any reference people use (a key, an alias,
//! its UUID), from the working tasks or the archive. Its view carries the tasks of this project it links
//! (`derived.linked`, ATM-1239), so the page reads no other task to show them.

use atm_common::Result;

use crate::project::Project;
use crate::query::{Filters, TaskView, task_views};

/// The view of the task `reference` names.
///
/// # Errors
/// A reference that names no task of the project (`NotFound`, saying why); task data that can't be read.
pub fn task_detail(project: &Project, reference: &str) -> Result<TaskView> {
    let id = project.resolve_task(reference)?;
    let archived = project.store().get_task(&id)?.is_none();
    let filters = Filters {
        only: vec![id],
        archived,
        ..Filters::default()
    };
    task_views(project, &filters)?
        .pop()
        .ok_or_else(|| crate::lookup::no_task(reference, false))
}

#[cfg(test)]
mod tests;
