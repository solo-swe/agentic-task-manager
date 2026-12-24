use atm_common::quote::quoted;
use atm_common::{Component, Label, Result, Task, TaskId};
use atm_db::working::ChangeData;

use super::invalid;

/// What a label's move and an assignment did: the tasks that had the label, and those given it by their files. A task
/// without an ID is counted by neither list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ComponentMove {
    /// The tasks that had the label, now the component.
    pub from_label: Vec<TaskId>,
    /// The tasks given the component by their files.
    pub by_files: Vec<TaskId>,
}

fn move_one(
    task: &mut Task,
    component: &Component,
    label: Option<&Label>,
    assign: bool,
) -> (bool, bool) {
    let moved = label.filter(|l| task.labels().any(|x| x == *l));
    let held = task.components().any(|c| component.id() == c);
    let matched = assign && !held && task.files().iter().any(|f| component.holds(f));
    if moved.is_none() && !matched {
        return (false, false);
    }
    if let Some(label) = moved {
        task.remove_label(label);
    }
    task.add_component(component.id());
    (moved.is_some(), true)
}

fn has_label(tasks: &[Task], label: &Label) -> bool {
    tasks.iter().any(|t| t.labels().any(|l| l == label))
}

pub(super) fn move_and_assign(
    work: &mut ChangeData,
    component: &Component,
    label: Option<&Label>,
    assign: bool,
) -> Result<ComponentMove> {
    if let Some(label) = label {
        let defined = work.record.defines_label(label);
        let used =
            has_label(work.record.tasks(), label) || has_label(work.archive()?.tasks(), label);
        if !defined && !used {
            return Err(invalid(format!(
                "no task has the label {}",
                quoted(label.as_str())
            )));
        }
    }
    let mut result = ComponentMove::default();
    crate::lookup::in_both(work, |tasks| {
        let mut n = 0;
        for task in tasks {
            if let (moved, true) = move_one(task, component, label, assign) {
                if let Some(id) = task.id().cloned() {
                    if moved {
                        result.from_label.push(id);
                    } else {
                        result.by_files.push(id);
                    }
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
