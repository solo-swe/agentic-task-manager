//! How a finished task was resolved (SR-2.8): its resolution, the task it duplicates, and the tasks it is related to.

use std::collections::HashSet;

use atm_common::py::repr_str;
use atm_common::{Kind, Task, TaskId, TaskReference, TaskResolution, Vocabulary};

/// A task's resolution, `duplicate_of` and `related` (`task_id` its ID): a resolution only on a done or skipped task;
/// `duplicate_of` only with the duplicate resolution, naming another task that exists (`known`, in either file);
/// `related` other tasks that exist. A field atm can't read (a resolution that isn't one) is the typed report's.
pub(super) fn check_resolution(
    vocab: &Vocabulary,
    task_id: &TaskId,
    task: &Task,
    known: &HashSet<&TaskId>,
    errors: &mut Vec<String>,
) {
    let resolution = task.resolution();
    if let Some(resolution) = resolution
        && !matches!(task.kind(vocab), Some(Kind::Done | Kind::Skipped))
    {
        errors.push(format!(
            "{task_id}: has a resolution ({resolution}) but isn't done or skipped"
        ));
    }
    let is_other = |other: &TaskReference| {
        other
            .task()
            .is_some_and(|id| id != task_id && known.contains(id))
    };
    if let Some(other) = task.duplicate_of() {
        if resolution != Some(TaskResolution::Duplicate) {
            errors.push(format!(
                "{task_id}: duplicate_of needs the resolution duplicate"
            ));
        }
        if !is_other(other) {
            errors.push(format!(
                "{task_id}: duplicate_of {} isn't another task",
                repr_str(&other.to_string())
            ));
        }
    }
    for other in task.related() {
        if !is_other(other) {
            errors.push(format!(
                "{task_id}: related to {other}, which isn't another task"
            ));
        }
    }
}

#[cfg(test)]
mod tests;
