use std::collections::HashSet;
use std::path::Path;

use atm_common::components::suggest_components;
use atm_common::quote::quoted;
use atm_common::rules::ForeignDependency;
use atm_common::{ForeignReference, Kind, Task, TaskId, TaskReference, Vocabulary};

use super::resolution::check_resolution;

#[expect(
    clippy::too_many_arguments,
    reason = "what the task is checked against, then where its problems go"
)]
pub(super) fn check_task(
    vocab: &Vocabulary,
    (task_id, task): (&TaskId, &Task),
    known: &HashSet<&TaskId>,
    foreign: &dyn Fn(&ForeignReference) -> Option<ForeignDependency>,
    root: Option<&Path>,
    files: bool,
    errors: &mut Vec<String>,
    warnings: &mut Vec<String>,
) {
    if let Some(status) = task.status()
        && vocab.kind_of_status(status).is_none()
    {
        errors.push(format!(
            "{task_id}: the status {} is not one of the project's statuses",
            quoted(status.as_str())
        ));
    }
    if let Some(type_) = task.task_type()
        && !vocab.types.iter().any(|t| t.id == *type_)
    {
        warnings.push(format!(
            "{task_id}: the type {} is not one of the project's types",
            quoted(type_.as_str())
        ));
    }
    if let Some(priority) = task.priority()
        && !vocab.priorities.iter().any(|p| p.id == *priority)
    {
        warnings.push(format!(
            "{task_id}: the priority {} is not one of the project's priorities",
            quoted(priority.as_str())
        ));
    }
    if let Some(sprint) = task.sprint()
        && vocab.find_sprint(sprint).is_none()
    {
        errors.push(format!(
            "{task_id}: the sprint {} is not one of meta.sprints",
            quoted(sprint.as_str())
        ));
    }
    if let Some(release) = task.release()
        && vocab.find_release(release).is_none()
    {
        errors.push(format!(
            "{task_id}: the release {} is not one of meta.releases",
            quoted(release.as_str())
        ));
    }
    if task.sprint_history().any(|stay| stay.sprint().is_none()) {
        errors.push(format!(
            "{task_id}: \"sprint_history\" must be a list of {{\"sprint\", \"from\", \"to\"}}"
        ));
    }
    if !vocab.components.is_empty()
        && task.listed_files().next().is_some()
        && suggest_components(vocab, task.listed_files()).is_empty()
    {
        warnings.push(format!(
            "{task_id}: its files match no component (meta.components' paths)"
        ));
    }
    check_resolution(vocab, task_id, task, known, errors);
    for dep in task.dependencies() {
        match dep {
            TaskReference::Foreign(other) => {
                if foreign(other).is_none() {
                    warnings.push(format!(
                        "{task_id}: depends on {dep}, another project's task that can't be found (its project not \
                         registered, or the task gone); it counts as not done"
                    ));
                }
            }
            TaskReference::Task(id) => {
                if !known.contains(id) {
                    errors.push(format!("{task_id}: depends on {dep}, which doesn't exist"));
                }
            }
        }
    }
    if files
        && task.kind(vocab) == Some(Kind::Done)
        && let Some(root) = root
    {
        for f in task.listed_files() {
            if !root.join(f.as_str()).exists() {
                warnings.push(format!("{task_id}: the file {f} doesn't exist"));
            }
        }
    }
}

#[cfg(test)]
mod tests;
