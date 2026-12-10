//! The checks of one task, read typed: its ID and required fields, the project's vocabularies, its sprint and
//! release, its dependencies and labels, and (asked for) the files a finished task lists. What they say is about what
//! the task means; a field atm can't read is the typed report's ([`super::malformed`]).

use std::collections::HashSet;
use std::path::Path;

use atm_common::components::suggest_components;
use atm_common::ids::valid_task_id;
use atm_common::py::repr_str;
use atm_common::rules::ForeignDependency;
use atm_common::{ForeignReference, Kind, MalformedField, Task, Vocabulary, valid_label};

use super::resolution::check_resolution;

/// The fields a task needs: one it lacks is an error, and so is one atm can't read. Its ID first, which the document's
/// check asks for.
pub(super) const REQUIRED: [&str; 4] = ["id", "name", "type", "status"];

/// The checks of `task` (its ID `task_id`, its fields atm can't read `malformed`), `known` the IDs of the project's
/// tasks in both files, `foreign` how another project's task it depends on is found. With `files` and a `root`, a
/// finished task's files missing under it are warned about.
#[expect(
    clippy::too_many_arguments,
    reason = "what the task is checked against, then where its problems go"
)]
pub(super) fn check_task(
    vocab: &Vocabulary,
    (task_id, task, malformed): (&str, &Task, &[MalformedField]),
    known: &HashSet<String>,
    foreign: &dyn Fn(&ForeignReference) -> Option<ForeignDependency>,
    root: Option<&Path>,
    files: bool,
    errors: &mut Vec<String>,
    warnings: &mut Vec<String>,
) {
    if !valid_task_id(task_id) {
        errors.push(format!(
            "{}: an ID is letters, digits, '.', '_' and '-', at most 64, not starting with '-'",
            repr_str(task_id)
        ));
    }
    let given = [task.name(), task.task_type(), task.status()];
    for (key, value) in REQUIRED.into_iter().skip(1).zip(given) {
        // One atm can't read is named by the typed report
        if value.is_none() && !malformed.iter().any(|field| field.name() == key) {
            errors.push(format!("{task_id}: needs a {} (a string)", repr_str(key)));
        }
    }
    if let Some(status) = task.status()
        && vocab.kind_of_name(status).is_none()
    {
        errors.push(format!(
            "{task_id}: the status {} is not one of the project's statuses",
            repr_str(status)
        ));
    }
    if let Some(type_) = task.task_type()
        && !vocab.types.iter().any(|t| t.id == type_)
    {
        warnings.push(format!(
            "{task_id}: the type {} is not one of the project's types",
            repr_str(type_)
        ));
    }
    if let Some(priority) = task.priority()
        && !vocab.priorities.iter().any(|p| p.id == priority)
    {
        warnings.push(format!(
            "{task_id}: the priority {} is not one of the project's priorities",
            repr_str(priority)
        ));
    }
    if let Some(sprint) = task.sprint()
        && vocab.find_sprint(sprint.as_str()).is_none()
    {
        errors.push(format!(
            "{task_id}: the sprint {} is not one of meta.sprints",
            repr_str(sprint.as_str())
        ));
    }
    if let Some(release) = task.release()
        && vocab.find_release(release.as_str()).is_none()
    {
        errors.push(format!(
            "{task_id}: the release {} is not one of meta.releases",
            repr_str(release.as_str())
        ));
    }
    // Each stay in a sprint names its sprint
    if task.sprint_history().any(|stay| stay.sprint().is_none()) {
        errors.push(format!(
            "{task_id}: \"sprint_history\" must be a list of {{\"sprint\", \"from\", \"to\"}}"
        ));
    }
    let task_files: Vec<&str> = task.files().collect();
    if !vocab.components.is_empty()
        && !task_files.is_empty()
        && suggest_components(vocab, &task_files).is_empty()
    {
        warnings.push(format!(
            "{task_id}: its files match no component (meta.components' paths)"
        ));
    }
    check_resolution(vocab, task_id, task, known, errors);
    for dep in task.dependencies() {
        if let Some(other) = ForeignReference::parse(dep) {
            // Another project's task (ADR-007 §7): found among the registered projects, or reported
            if foreign(&other).is_none() {
                warnings.push(format!(
                    "{task_id}: depends on {dep}, another project's task that can't be found (its project not \
                     registered, or the task gone); it counts as not done"
                ));
            }
        } else if !known.contains(dep) {
            errors.push(format!("{task_id}: depends on {dep}, which doesn't exist"));
        }
    }
    for label in task.labels() {
        if !valid_label(label) {
            errors.push(format!(
                "{task_id}: the label {} isn't lowercase letters, digits, - and _",
                repr_str(label)
            ));
        }
    }
    // Tasks list the files they will create, so only a finished task's missing files are worth a word
    if files
        && task.kind(vocab) == Some(Kind::Done)
        && let Some(root) = root
    {
        for f in task_files {
            if !root.join(f).exists() {
                warnings.push(format!("{task_id}: the file {f} doesn't exist"));
            }
        }
    }
}

#[cfg(test)]
mod tests;
