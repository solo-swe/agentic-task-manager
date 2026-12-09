//! How a finished task was resolved (SR-2.8): its resolution, the task it duplicates, and the tasks it is related to.

use std::collections::HashSet;

use atm_common::py::{py_repr, py_str};
use atm_common::{Kind, Vocabulary};
use serde_json::Value;

use super::is_list_of_strings;

/// The resolutions a finished task can have.
const RESOLUTIONS: [&str; 4] = ["done", "wont_do", "duplicate", "obsolete"];

/// A task's resolution, `duplicate_of` and `related`: a resolution only on a done or skipped task, one of
/// [`RESOLUTIONS`]; `duplicate_of` only with the duplicate resolution, naming another task that exists (`known`, in
/// either file); `related` a list of other tasks that exist.
pub(super) fn check_resolution(
    vocab: &Vocabulary,
    task: &serde_json::Map<String, Value>,
    known: &HashSet<String>,
    errors: &mut Vec<String>,
) {
    let task_id = py_str(&task["id"]);
    let resolution = task.get("resolution");
    if let Some(resolution) = resolution {
        if !resolution
            .as_str()
            .is_some_and(|r| RESOLUTIONS.contains(&r))
        {
            errors.push(format!(
                "{task_id}: the resolution {} is not one of {}",
                py_repr(resolution),
                RESOLUTIONS.join(", ")
            ));
        } else if !matches!(
            vocab.kind_of(task.get("status")),
            Some(Kind::Done | Kind::Skipped)
        ) {
            errors.push(format!(
                "{task_id}: has a resolution ({}) but isn't done or skipped",
                py_str(resolution)
            ));
        }
    }
    let is_other = |v: &Value| {
        v.as_str()
            .is_some_and(|o| o != task_id && known.contains(o))
    };
    if let Some(other) = task.get("duplicate_of") {
        if resolution.is_none_or(|r| r != "duplicate") {
            errors.push(format!(
                "{task_id}: duplicate_of needs the resolution duplicate"
            ));
        }
        if !is_other(other) {
            errors.push(format!(
                "{task_id}: duplicate_of {} isn't another task",
                py_repr(other)
            ));
        }
    }
    match task.get("related") {
        None => {}
        Some(related) if !is_list_of_strings(related) => {
            errors.push(format!("{task_id}: 'related' must be a list of task IDs"));
        }
        Some(related) => {
            for other in related.as_array().into_iter().flatten() {
                if !is_other(other) {
                    errors.push(format!(
                        "{task_id}: related to {}, which isn't another task",
                        py_str(other)
                    ));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
