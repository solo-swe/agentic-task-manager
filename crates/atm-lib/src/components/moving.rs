//! A component taking over a label, and given to the tasks its globs match (T-324): on every task of both files, in
//! the change that defines or edits it.

use atm_common::Result;
use atm_common::components::matches;
use atm_common::py::{py_str, repr_str};
use atm_db::working::ChangeData;
use serde_json::{Map, Value};

use super::invalid;

/// What a label's move and an assignment did: the tasks that had the label, and those given it by their files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ComponentMove {
    /// The tasks that had the label, now the component.
    pub from_label: Vec<String>,
    /// The tasks given the component by their files.
    pub by_files: Vec<String>,
}

/// A `meta.labels` entry's ID: the entry itself when it is a text, else its `id`.
fn label_entry(entry: &Value) -> Option<&str> {
    entry
        .as_str()
        .or_else(|| entry.get("id").and_then(Value::as_str))
}

/// The text `meta.labels` gives a label (e.g. "Dashboard" for dashboard).
pub(super) fn label_text(meta: &Value, label: &str) -> Option<String> {
    meta.get("labels")
        .and_then(Value::as_array)?
        .iter()
        .find(|e| label_entry(e) == Some(label))?
        .get("label")
        .and_then(Value::as_str)
        .map(String::from)
}

fn list(task: &Map<String, Value>, key: &str) -> Vec<Value> {
    task.get(key)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// One task of either file: the label (if given) becomes the component, and with `assign` a task whose files the
/// component's globs match gets it too. Returns whether the label moved and whether the task changed.
fn move_one(
    task: &mut Map<String, Value>,
    component: &Map<String, Value>,
    label: Option<&str>,
    assign: bool,
) -> (bool, bool) {
    let id = component.get("id").cloned().unwrap_or(Value::Null);
    let labels = list(task, "labels");
    let moved = label.is_some_and(|l| labels.iter().any(|x| x == l));
    let mut current = list(task, "components");
    let matched = assign
        && !current.contains(&id)
        && list(task, "files")
            .iter()
            .filter_map(Value::as_str)
            .any(|f| matches(component, f));
    if !(moved || matched) {
        return (false, false);
    }
    if moved {
        let kept: Vec<Value> = labels.into_iter().filter(|x| x.as_str() != label).collect();
        if kept.is_empty() {
            task.shift_remove("labels");
        } else {
            task.insert("labels".into(), Value::Array(kept));
        }
    }
    if !current.contains(&id) {
        current.push(id);
        task.insert("components".into(), Value::Array(current));
    }
    (moved, true)
}

/// Whether a task of `tasks` has `label`.
fn has_label(tasks: Option<&Vec<Value>>, label: &str) -> bool {
    tasks.into_iter().flatten().any(|t| {
        t.get("labels")
            .and_then(Value::as_array)
            .is_some_and(|l| l.iter().any(|x| x == label))
    })
}

/// On every task of both files: `label` (if given) becomes the component, and with `assign` a task whose files its
/// globs match gets it too; `label` leaves `meta.labels`. A label no task has and `meta.labels` doesn't define (most
/// likely a typo) is refused before anything changes.
pub(super) fn move_and_assign(
    work: &mut ChangeData,
    component: &Map<String, Value>,
    label: Option<&str>,
    assign: bool,
) -> Result<ComponentMove> {
    let label = label.filter(|l| !l.is_empty());
    if let Some(label) = label {
        let defined = work.document["meta"]
            .get("labels")
            .and_then(Value::as_array)
            .is_some_and(|list| list.iter().any(|e| label_entry(e) == Some(label)));
        let used = has_label(work.document["tasks"].as_array(), label)
            || has_label(work.archive()?["tasks"].as_array(), label);
        if !defined && !used {
            return Err(invalid(format!(
                "no task has the label {}",
                repr_str(label)
            )));
        }
    }
    let mut result = ComponentMove::default();
    crate::lookup::in_both(work, |tasks| {
        let mut n = 0;
        for task in tasks.into_iter().flatten().filter_map(Value::as_object_mut) {
            if let (moved, true) = move_one(task, component, label, assign) {
                let id = task.get("id").map(py_str).unwrap_or_default();
                if moved {
                    result.from_label.push(id);
                } else {
                    result.by_files.push(id);
                }
                n += 1;
            }
        }
        n
    })?;
    if let Some(label) = label
        && let Some(meta) = work.document.get_mut("meta").and_then(Value::as_object_mut)
        && let Some(entries) = meta.get_mut("labels").and_then(Value::as_array_mut)
    {
        entries.retain(|e| label_entry(e) != Some(label));
        if entries.is_empty() {
            meta.shift_remove("labels");
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests;
