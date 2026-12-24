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
