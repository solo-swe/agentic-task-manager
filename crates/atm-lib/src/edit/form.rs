//! The details' Edit mode (docs/inbox-as-tasks-design.md §5, ATM-1171): what it sends is each field's new value, whole,
//! where `atm task edit` takes what to add and what to remove. The form is made into that edit against the task as
//! stored, in the same change, so a list keeps what someone else changed in a field the form didn't send.

use atm_common::{
    Error, Label, PriorityId, ProjectPath, Result, Task, TaskId, TaskReference, TypeId,
};
use serde::Deserialize;

use super::{TaskEdit, TaskEditReport, edit_with};
use crate::project::Project;

/// What the Edit mode sends: a field not sent stays as it is; a list sent is the whole list. Read by the REST route and
/// the app's command with only these fields.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditForm {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default, rename = "type")]
    pub type_: Option<String>,
    #[serde(default)]
    pub priority: Option<String>,
    #[serde(default)]
    pub labels: Option<Vec<String>>,
    /// Tasks by key or ID, another project's by its key
    #[serde(default)]
    pub dependencies: Option<Vec<String>>,
    /// As `dependencies`
    #[serde(default)]
    pub related: Option<Vec<String>>,
    /// Paths from the project's root
    #[serde(default)]
    pub files: Option<Vec<String>>,
}

/// The form's values, checked: each list as its IDs or references.
struct CheckedForm {
    name: Option<String>,
    description: Option<String>,
    type_: Option<TypeId>,
    priority: Option<PriorityId>,
    labels: Option<Vec<Label>>,
    dependencies: Option<Vec<TaskReference>>,
    related: Option<Vec<TaskReference>>,
    files: Option<Vec<ProjectPath>>,
}

/// What to add to `now` and what to remove from it to make it `wanted`.
fn difference<T: PartialEq + Clone>(now: &[T], wanted: &[T]) -> (Vec<T>, Vec<T>) {
    let add = wanted
        .iter()
        .filter(|w| !now.contains(w))
        .cloned()
        .collect();
    let remove = now
        .iter()
        .filter(|n| !wanted.contains(n))
        .cloned()
        .collect();
    (add, remove)
}

/// Each of `values` as `parse` reads it.
fn each<T>(
    values: Option<&Vec<String>>,
    parse: impl Fn(&str) -> Result<T>,
) -> Result<Option<Vec<T>>> {
    values
        .map(|list| list.iter().map(|v| parse(v.trim())).collect())
        .transpose()
}

impl CheckedForm {
    /// The edit that makes `task` what the form says: a value it already has changes nothing, so a field the
    /// collection hasn't (a type in the inbox) is refused only when the form changes it.
    fn edit_of(&self, task: &Task) -> TaskEdit {
        let mut edit = TaskEdit {
            name: self
                .name
                .clone()
                .filter(|n| Some(n.as_str()) != task.name()),
            description: self
                .description
                .clone()
                .filter(|d| Some(d.as_str()) != task.description()),
            type_: self.type_.clone().filter(|t| Some(t) != task.task_type()),
            priority: self.priority.clone().filter(|p| Some(p) != task.priority()),
            ..TaskEdit::default()
        };
        if let Some(labels) = &self.labels {
            let now: Vec<Label> = task.labels().cloned().collect();
            (edit.add_labels, edit.remove_labels) = difference(&now, labels);
        }
        if let Some(dependencies) = &self.dependencies {
            let now: Vec<TaskReference> = task.dependencies().cloned().collect();
            (edit.add_dependencies, edit.remove_dependencies) = difference(&now, dependencies);
        }
        if let Some(related) = &self.related {
            let now: Vec<TaskReference> = task.related().cloned().collect();
            (edit.add_related, edit.remove_related) = difference(&now, related);
        }
        if let Some(files) = &self.files {
            (edit.add_files, edit.remove_files) = difference(&task.files(), files);
        }
        edit
    }
}

/// A task edited as the Edit mode's `form` says, as the project's actor: by the collection's policy (who edits, and
/// while it is open where it says so) and the rules of `atm task edit`. Returns what changed.
///
/// # Errors
/// A blank name, a value that isn't one (a type, a priority, a label, a path), a task it names that doesn't exist or
/// a cycle, an unknown task, what the policy refuses, a store error: nothing is written then.
pub fn edit_by_form(
    project: &mut Project,
    task_id: &TaskId,
    form: &EditForm,
) -> Result<TaskEditReport> {
    if form.name.as_ref().is_some_and(|n| n.trim().is_empty()) {
        return Err(Error::Invalid("a task's name says something".into()));
    }
    let checked = CheckedForm {
        name: form.name.clone(),
        description: form.description.clone(),
        type_: form.type_.as_deref().map(TypeId::parse).transpose()?,
        priority: form
            .priority
            .as_deref()
            .map(PriorityId::parse)
            .transpose()?,
        labels: each(form.labels.as_ref(), Label::parse)?,
        dependencies: form
            .dependencies
            .as_ref()
            .map(|d| project.resolve_dependencies(d))
            .transpose()?,
        related: form
            .related
            .as_ref()
            .map(|r| project.resolve_dependencies(r))
            .transpose()?,
        files: each(form.files.as_ref(), ProjectPath::parse)?,
    };
    edit_with(project, task_id, |task| Ok(checked.edit_of(task)))
}

#[cfg(test)]
mod tests;
