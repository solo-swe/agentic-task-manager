//! The checks of one task with an ID, read typed: the project's vocabularies, its sprint and release, its
//! dependencies, and (asked for) the files a finished task lists. What they say is about what the task means; a
//! required field missing or empty is [`super::required`]'s, a field atm can't read (an ID with characters an ID can't
//! have, a label that isn't one) the typed report's ([`super::malformed`]).

use std::collections::HashSet;
use std::path::Path;

use atm_common::components::suggest_components;
use atm_common::quote::quoted;
use atm_common::rules::ForeignDependency;
use atm_common::{ForeignReference, Kind, Task, TaskId, TaskReference, Vocabulary};

use super::resolution::check_resolution;

/// The checks of `task` (its ID `task_id`), `known` the IDs of the project's tasks in both files, `foreign` how
/// another project's task it depends on is found. With `files` and a `root`, a finished task's files missing under it
/// are warned about.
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
    // Each stay in a sprint names its sprint
    if task.sprint_history().any(|stay| stay.sprint().is_none()) {
        errors.push(format!(
            "{task_id}: \"sprint_history\" must be a list of {{\"sprint\", \"from\", \"to\"}}"
        ));
    }
    // Of the files listed on it, as the message says: a path its text only mentions may be anywhere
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
            // Another project's task (ADR-007 §7): found among the registered projects, or reported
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
    // Tasks list the files they will create, so only a finished task's missing files are worth a word
    if files
        && task.kind(vocab) == Some(Kind::Done)
        && let Some(root) = root
    {
        // The listed ones: a path its text mentions may name a file the task removed or only wrote about
        for f in task.listed_files() {
            if !root.join(f.as_str()).exists() {
                warnings.push(format!("{task_id}: the file {f} doesn't exist"));
            }
        }
    }
}

#[cfg(test)]
mod tests;
