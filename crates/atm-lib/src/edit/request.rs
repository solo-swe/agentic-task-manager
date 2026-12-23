//! A task's edit as the dashboard's Edit mode sends it (ATM-1171): what `atm task edit` takes (a field's new value, and
//! what to add to a list and what to remove from it), as text, read by the REST route and the app's command with only
//! these fields. The page works the lists out against the task it showed, so an edit never takes away what someone else
//! added meanwhile.

use atm_common::{Label, PriorityId, ProjectPath, Result, TaskId, TaskReference, TypeId};
use serde::Deserialize;

use super::{TaskEdit, TaskEditReport, edit_existing_task};
use crate::project::Project;

/// What the Edit mode sends: a field not sent stays as it is.
#[derive(Debug, Clone, Default, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(deny_unknown_fields)]
pub struct TaskEditRequest {
    #[serde(default)]
    #[cfg_attr(feature = "specta", specta(optional))]
    pub name: Option<String>,
    #[serde(default)]
    #[cfg_attr(feature = "specta", specta(optional))]
    pub description: Option<String>,
    #[serde(default, rename = "type")]
    #[cfg_attr(feature = "specta", specta(optional))]
    pub type_: Option<String>,
    #[serde(default)]
    #[cfg_attr(feature = "specta", specta(optional))]
    pub priority: Option<String>,
    #[serde(default)]
    #[cfg_attr(feature = "specta", specta(optional))]
    pub add_labels: Vec<String>,
    #[serde(default)]
    #[cfg_attr(feature = "specta", specta(optional))]
    pub remove_labels: Vec<String>,
    /// Tasks by key or ID, another project's by its key
    #[serde(default)]
    #[cfg_attr(feature = "specta", specta(optional))]
    pub add_dependencies: Vec<String>,
    #[serde(default)]
    #[cfg_attr(feature = "specta", specta(optional))]
    pub remove_dependencies: Vec<String>,
    /// As the dependencies
    #[serde(default)]
    #[cfg_attr(feature = "specta", specta(optional))]
    pub add_related: Vec<String>,
    #[serde(default)]
    #[cfg_attr(feature = "specta", specta(optional))]
    pub remove_related: Vec<String>,
    /// Paths from the project's root
    #[serde(default)]
    #[cfg_attr(feature = "specta", specta(optional))]
    pub add_files: Vec<String>,
    #[serde(default)]
    #[cfg_attr(feature = "specta", specta(optional))]
    pub remove_files: Vec<String>,
}

/// Each of `given` as `parse` reads it.
fn each<T>(given: &[String], parse: fn(&str) -> Result<T>) -> Result<Vec<T>> {
    given.iter().map(|g| parse(g.trim())).collect()
}

impl TaskEditRequest {
    /// The edit it asks for in `project`, as `atm task edit` reads its options: each value parsed, the tasks it adds
    /// found (another project's by its key); a task it takes away that names none is taken away as written.
    ///
    /// # Errors
    /// A blank name, a value that isn't one (a type, a priority, a label, a path), a task to add that doesn't exist.
    pub fn edit(&self, project: &Project) -> Result<TaskEdit> {
        if self.name.as_ref().is_some_and(|n| n.trim().is_empty()) {
            return Err(atm_common::Error::Invalid(
                "a task's name says something".into(),
            ));
        }
        let taken_away = |refs: &[String]| -> Vec<TaskReference> {
            refs.iter()
                .filter_map(|r| {
                    project
                        .resolve_task(r)
                        .map(TaskReference::Task)
                        .or_else(|_| TaskReference::parse(r))
                        .ok()
                })
                .collect()
        };
        Ok(TaskEdit {
            name: self.name.clone(),
            description: self.description.clone(),
            type_: self.type_.as_deref().map(TypeId::parse).transpose()?,
            priority: self
                .priority
                .as_deref()
                .map(PriorityId::parse)
                .transpose()?,
            add_labels: each(&self.add_labels, Label::parse)?,
            remove_labels: each(&self.remove_labels, Label::parse)?,
            add_dependencies: project.resolve_dependencies(&self.add_dependencies)?,
            remove_dependencies: taken_away(&self.remove_dependencies),
            add_related: project.resolve_dependencies(&self.add_related)?,
            remove_related: taken_away(&self.remove_related),
            add_files: each(&self.add_files, ProjectPath::parse)?,
            remove_files: each(&self.remove_files, ProjectPath::parse)?,
            ..TaskEdit::default()
        })
    }
}

/// Task `task_id` edited as `request` asks, as the project's actor: [`edit_existing_task`], its rules and the
/// collection's policy.
///
/// # Errors
/// What [`TaskEditRequest::edit`] and [`edit_existing_task`] refuse: nothing is written then.
pub fn edit_by_request(
    project: &mut Project,
    task_id: &TaskId,
    request: &TaskEditRequest,
) -> Result<TaskEditReport> {
    let edit = request.edit(project)?;
    edit_existing_task(project, task_id, &edit)
}

#[cfg(test)]
mod tests;
