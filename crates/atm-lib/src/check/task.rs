//! The checks of one task: its ID and required fields, the project's vocabularies, its lists, sprint and release, its
//! dependencies and labels, and (asked for) the files a finished task lists.

use std::collections::HashSet;
use std::path::Path;

use atm_common::components::suggest_components;
use atm_common::ids::valid_task_id;
use atm_common::py::{py_repr, py_str, repr_str};
use atm_common::rules::ForeignDependency;
use atm_common::{ForeignReference, Kind, Vocabulary, valid_label};
use serde_json::Value;

use super::is_list_of_strings;
use super::resolution::check_resolution;

/// The checks of `task` (well formed: an object with a string ID), `known` the IDs of the project's tasks in both
/// files, `foreign` how another project's task it depends on is found. With `files` and a `root`, a finished task's
/// files missing under it are warned about.
#[allow(clippy::too_many_lines)] // reason: one check after another, as the Python atm has them
#[expect(
    clippy::too_many_arguments,
    reason = "what the task is checked against, then where its problems go"
)]
pub(super) fn check_task(
    vocab: &Vocabulary,
    task: &serde_json::Map<String, Value>,
    known: &HashSet<String>,
    foreign: &dyn Fn(&ForeignReference) -> Option<ForeignDependency>,
    root: Option<&Path>,
    files: bool,
    errors: &mut Vec<String>,
    warnings: &mut Vec<String>,
) {
    let task_id = py_str(&task["id"]);
    if !valid_task_id(&task_id) {
        errors.push(format!(
            "{}: an ID is letters, digits, '.', '_' and '-', at most 64, not starting with '-'",
            repr_str(&task_id)
        ));
    }
    for key in ["name", "type", "status"] {
        if !task.get(key).is_some_and(Value::is_string) {
            errors.push(format!("{task_id}: needs a {} (a string)", repr_str(key)));
        }
    }
    if let Some(status) = task.get("status").filter(|s| s.is_string())
        && vocab.kind_of(Some(status)).is_none()
    {
        errors.push(format!(
            "{task_id}: the status {} is not one of the project's statuses",
            py_repr(status)
        ));
    }
    if let Some(type_) = task.get("type").and_then(Value::as_str)
        && !vocab.types.iter().any(|t| t.id == type_)
    {
        warnings.push(format!(
            "{task_id}: the type {} is not one of the project's types",
            repr_str(type_)
        ));
    }
    if let Some(priority) = task.get("priority")
        && !vocab.priorities.iter().any(|p| priority == p.id.as_str())
    {
        warnings.push(format!(
            "{task_id}: the priority {} is not one of the project's priorities",
            py_repr(priority)
        ));
    }
    for key in [
        "dependencies",
        "files",
        "labels",
        "requirements",
        "use_cases",
    ] {
        if task.get(key).is_some_and(|v| !is_list_of_strings(v)) {
            errors.push(format!(
                "{task_id}: {} must be a list of strings",
                repr_str(key)
            ));
        }
    }
    if let Some(sprint) = task.get("sprint")
        && sprint
            .as_str()
            .and_then(|name| vocab.find_sprint(name))
            .is_none()
    {
        errors.push(format!(
            "{task_id}: the sprint {} is not one of meta.sprints",
            py_repr(sprint)
        ));
    }
    if let Some(release) = task.get("release")
        && release
            .as_str()
            .and_then(|id| vocab.find_release(id))
            .is_none()
    {
        errors.push(format!(
            "{task_id}: the release {} is not one of meta.releases",
            py_repr(release)
        ));
    }
    if let Some(history) = task.get("sprint_history") {
        let ok = history.as_array().is_some_and(|entries| {
            entries
                .iter()
                .all(|e| e.get("sprint").is_some_and(Value::is_string) && e.is_object())
        });
        if !ok {
            errors.push(format!(
                "{task_id}: \"sprint_history\" must be a list of {{\"sprint\", \"from\", \"to\"}}"
            ));
        }
    }
    let list = |key: &str| -> Vec<Value> {
        task.get(key)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let stored_files = list("files");
    let task_files: Vec<&str> = stored_files.iter().filter_map(Value::as_str).collect();
    if !vocab.components.is_empty()
        && !task_files.is_empty()
        && suggest_components(vocab, &task_files).is_empty()
    {
        warnings.push(format!(
            "{task_id}: its files match no component (meta.components' paths)"
        ));
    }
    check_resolution(vocab, task, known, errors);
    for dep in list("dependencies") {
        let Some(dep) = dep.as_str() else {
            continue;
        };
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
    for label in list("labels") {
        if let Some(label) = label.as_str()
            && !valid_label(label)
        {
            errors.push(format!(
                "{task_id}: the label {} isn't lowercase letters, digits, - and _",
                repr_str(label)
            ));
        }
    }
    // Tasks list the files they will create, so only a finished task's missing files are worth a word
    if files
        && vocab.kind_of(task.get("status")) == Some(Kind::Done)
        && let Some(root) = root
    {
        for f in list("files") {
            if let Some(f) = f.as_str()
                && !root.join(f).exists()
            {
                warnings.push(format!("{task_id}: the file {f} doesn't exist"));
            }
        }
    }
}

#[cfg(test)]
mod tests;
