//! A component taking over a label, and given to the tasks its globs match (T-324): on every task of both files, in
//! the change that defines or edits it.

use atm_common::py::repr_str;
use atm_common::task::ListField;
use atm_common::{Component, Result, Task};
use atm_db::working::ChangeData;

use super::invalid;

/// What a label's move and an assignment did: the tasks that had the label, and those given it by their files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ComponentMove {
    /// The tasks that had the label, now the component.
    pub from_label: Vec<String>,
    /// The tasks given the component by their files.
    pub by_files: Vec<String>,
}

/// One task of either file: the label (if given) becomes the component, and with `assign` a task whose files the
/// component's globs match gets it too. Returns whether the label moved and whether the task changed.
fn move_one(
    task: &mut Task,
    component: &Component,
    label: Option<&str>,
    assign: bool,
) -> (bool, bool) {
    let moved = label.filter(|l| task.labels().any(|x| x == *l));
    let held = task.components().any(|c| component.id() == c);
    let matched = assign && !held && task.files().any(|f| component.holds(f));
    if moved.is_none() && !matched {
        return (false, false);
    }
    if let Some(label) = moved {
        task.remove_from(ListField::Labels, label);
    }
    task.add_to(ListField::Components, component.id().as_str());
    (moved.is_some(), true)
}

/// Whether a task of `tasks` has `label`.
fn has_label(tasks: &[Task], label: &str) -> bool {
    tasks.iter().any(|t| t.labels().any(|l| l == label))
}

/// On every task of both files: `label` (if given) becomes the component, and with `assign` a task whose files its
/// globs match gets it too; `label` leaves `meta.labels`. A label no task has and `meta.labels` doesn't define (most
/// likely a typo) is refused before anything changes.
pub(super) fn move_and_assign(
    work: &mut ChangeData,
    component: &Component,
    label: Option<&str>,
    assign: bool,
) -> Result<ComponentMove> {
    let label = label.filter(|l| !l.is_empty());
    if let Some(label) = label {
        let defined = work.record.defines_label(label);
        let used =
            has_label(work.record.tasks(), label) || has_label(work.archive()?.tasks(), label);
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
        for task in tasks {
            if let (moved, true) = move_one(task, component, label, assign) {
                let id = task.id().unwrap_or_default().to_string();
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
    if let Some(label) = label {
        work.record.drop_label(label);
    }
    Ok(result)
}

#[cfg(test)]
mod tests;
