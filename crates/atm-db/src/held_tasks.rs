use std::collections::HashSet;

use atm_common::search::SearchText;
use atm_common::{Collection, Task, TaskId};

use crate::interface::{HeldValue, names_task};

fn kept<'a>(tasks: &'a [Task], keep: impl Fn(&Task) -> bool + 'a) -> Vec<Task> {
    tasks.iter().filter(|t| keep(t)).cloned().collect()
}

pub fn matching(tasks: &[Task], text: &SearchText) -> Vec<TaskId> {
    tasks
        .iter()
        .filter(|t| text.finds(t))
        .filter_map(|t| t.id().cloned())
        .collect()
}

pub fn with_ids(tasks: &[Task], ids: &[TaskId]) -> Vec<Task> {
    let ids: HashSet<&TaskId> = ids.iter().collect();
    kept(tasks, move |t| t.id().is_some_and(|id| ids.contains(id)))
}

pub fn naming(tasks: &[Task], ids: &[TaskId]) -> Vec<Task> {
    kept(tasks, |t| ids.iter().any(|id| names_task(t, id)))
}

pub fn numbered(tasks: &[Task], number: u64) -> Vec<Task> {
    kept(tasks, |t| t.number() == Some(number))
}

pub fn holding(tasks: &[Task], value: &HeldValue) -> Vec<Task> {
    kept(tasks, |t| value.held_by(t))
}

pub fn highest_numbered(tasks: &[Task]) -> Vec<Task> {
    [Collection::Tasks, Collection::Inbox]
        .into_iter()
        .filter_map(|collection| {
            tasks
                .iter()
                .filter(|t| t.number().is_some() && t.collection() == collection)
                .max_by_key(|t| t.number())
                .cloned()
        })
        .collect()
}
