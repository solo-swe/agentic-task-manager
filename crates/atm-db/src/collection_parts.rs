//! A store that keeps each collection's items apart (jsongit's files, sidedb's settings and statuses per collection)
//! still holds one record of every item (ADR-020): these put the inbox's part into it, each item saying it is the
//! inbox's, and take each collection's part out again as the store keeps it. A part is its record as stored, its
//! tasks those of the part: whatever else the record holds (its layout, what atm doesn't know) is kept.

use atm_common::{Collection, ProjectRecord};

/// `inbox`'s items, marked as the inbox's, after `tasks`'s own, in one record with the tasks' settings.
#[must_use]
pub fn merged(tasks: ProjectRecord, inbox: &ProjectRecord) -> ProjectRecord {
    let mut record = tasks;
    record.tasks_mut().extend(inbox.tasks().iter().map(|item| {
        let mut item = item.clone();
        item.set_collection(Collection::Inbox);
        item
    }));
    record
}

/// `record`'s inbox items, each as the inbox's own part keeps it (its settings say their collection), in `inbox`.
#[must_use]
pub fn inbox_part(record: &ProjectRecord, inbox: &ProjectRecord) -> ProjectRecord {
    let items = record
        .tasks()
        .iter()
        .filter(|task| task.collection() == Collection::Inbox)
        .map(|item| {
            let mut item = item.clone();
            item.set_collection(Collection::Tasks);
            item
        })
        .collect();
    inbox.with_tasks(items)
}

/// `record`'s tasks alone.
#[must_use]
pub fn tasks_part(record: &ProjectRecord) -> ProjectRecord {
    let tasks = record
        .tasks()
        .iter()
        .filter(|task| task.collection() == Collection::Tasks)
        .cloned()
        .collect();
    record.with_tasks(tasks)
}

#[cfg(test)]
mod tests;
