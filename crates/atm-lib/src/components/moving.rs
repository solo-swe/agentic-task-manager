use atm_common::quote::quoted;
use atm_common::{Component, Label, ProjectRecord, Result, Task, TaskId};

use super::invalid;
use crate::project::Project;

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

pub(super) fn read_for(
    project: &Project,
    from_label: Option<&Label>,
    assign: bool,
) -> Result<(ProjectRecord, Vec<Task>)> {
    match (assign, from_label) {
        (true, _) => project.every_task_and_the_archive(),
        (false, Some(label)) => {
            project.tasks_holding_in_both(&atm_db::HeldValue::Label(label.clone()))
        }
        (false, None) => Ok((project.settings_with(Vec::new())?, Vec::new())),
    }
}

pub(super) fn move_and_assign(
    record: &mut ProjectRecord,
    archived: &mut [Task],
    component: &Component,
    label: Option<&Label>,
    assign: bool,
) -> Result<ComponentMove> {
    if let Some(label) = label {
        let defined = record.defines_label(label);
        let used = has_label(record.tasks(), label) || has_label(archived, label);
        if !defined && !used {
            return Err(invalid(format!(
                "no task has the label {}",
                quoted(label.as_str())
            )));
        }
    }
    let mut result = ComponentMove::default();
    for task in record
        .tasks_mut()
        .iter_mut()
        .chain(archived.iter_mut())
        .filter(|task| task.id().is_some())
    {
        if let (moved, true) = move_one(task, component, label, assign)
            && let Some(id) = task.id().cloned()
        {
            if moved {
                result.from_label.push(id);
            } else {
                result.by_files.push(id);
            }
        }
    }
    if let Some(label) = label {
        record.drop_label(label);
    }
    Ok(result)
}

#[cfg(test)]
mod tests;
