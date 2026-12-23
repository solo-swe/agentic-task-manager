use super::*;
use serde_json::json;

fn record(value: serde_json::Value) -> ProjectRecord {
    serde_json::from_value(value).unwrap()
}

/// The inbox's items join the tasks marked as its own, and each part comes out again as it was stored
#[test]
fn a_record_of_both_collections_splits_back_into_each_part_as_stored() {
    let tasks = record(json!({"meta": {"key": "ATM"}, "tasks": [{"id": "T-1"}]}));
    let inbox = record(
        json!({"meta": {"collection": "inbox", "next_number": 3}, "tasks": [{"id": "I-1"}]}),
    );
    let both = merged(tasks.clone(), &inbox);
    let collections: Vec<Collection> = both
        .tasks()
        .iter()
        .map(atm_common::Task::collection)
        .collect();
    assert_eq!(collections, [Collection::Tasks, Collection::Inbox]);
    assert_eq!(both.info(), tasks.info(), "the tasks' settings");
    assert_eq!(tasks_part(&both), tasks);
    assert_eq!(
        inbox_part(&both, &inbox),
        inbox,
        "byte for byte: no collection field on the items"
    );
    assert_eq!(
        serde_json::to_value(inbox_part(&both, &inbox)).unwrap(),
        serde_json::to_value(&inbox).unwrap()
    );
}

/// No inbox: the tasks alone, and an empty inbox part with the inbox's settings
#[test]
fn without_items_the_record_is_the_tasks_and_the_inbox_part_is_empty() {
    let tasks = record(json!({"meta": {}, "tasks": [{"id": "T-1"}]}));
    let inbox = record(json!({"meta": {"collection": "inbox"}, "tasks": []}));
    let both = merged(tasks.clone(), &inbox);
    assert_eq!(both, tasks);
    assert_eq!(inbox_part(&both, &inbox), inbox);
}
