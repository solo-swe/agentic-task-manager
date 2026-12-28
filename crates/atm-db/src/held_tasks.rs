use atm_common::search::SearchText;
use atm_common::{Task, TaskId};

pub fn matching(tasks: &[Task], text: &SearchText) -> Vec<TaskId> {
    tasks
        .iter()
        .filter(|t| text.finds(t))
        .filter_map(|t| t.id().cloned())
        .collect()
}
