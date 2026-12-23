//! A project's record over what the task file stores: what is one, that storing it again changes nothing, and its
//! settings and tasks read and changed in place.

use serde_json::{Value, json};

use super::ProjectRecord;
use crate::{ProjectInfo, Task};

fn record(value: Value) -> ProjectRecord {
    serde_json::from_value(value).unwrap()
}

#[test]
fn what_the_task_list_holds_that_is_no_task_is_named_with_its_place() {
    let named = |value: Value| -> Vec<(usize, &'static str, String)> {
        record(value)
            .malformed_task_entries()
            .into_iter()
            .map(|(at, field)| (at, field.name(), field.held()))
            .collect()
    };
    assert_eq!(
        named(json!({"tasks": [5, {"id": "T-1"}, "x", null]})),
        [
            (1, "tasks", "5".to_owned()),
            (3, "tasks", "'x'".to_owned()),
            (4, "tasks", "null".to_owned()),
        ]
    );
    assert_eq!(named(json!({"tasks": [{"id": "T-1"}]})), []);
    assert_eq!(named(json!({})), []);
}

#[test]
fn a_record_is_an_object_whose_tasks_are_a_list() {
    for (value, is_one) in [
        (json!({}), true),
        (json!({"meta": {}, "tasks": []}), true),
        (json!({"tasks": [{"id": "T-1"}]}), true),
        (json!({"meta": "odd", "tasks": []}), true),
        (json!({"tasks": [{"id": "T-1"}, "T-2"]}), true),
        (json!(null), false),
        (json!([]), false),
        (json!({"tasks": {}}), false),
    ] {
        assert_eq!(
            serde_json::from_value::<ProjectRecord>(value.clone()).is_ok(),
            is_one,
            "{value}"
        );
    }
    assert_eq!(record(json!({})), ProjectRecord::new());
}

#[test]
fn a_record_stored_again_is_unchanged_in_its_order_and_its_unknown_fields() {
    for stored in [
        r#"{"meta":{"key":"ATM","z":1},"tasks":[{"status":"todo","id":"T-1","new":[1]}]}"#,
        r#"{"tasks":[],"other":{"b":1,"a":2},"meta":{}}"#,
        r#"{"meta":{}}"#,
        r#"{"meta":{"format":"2","id":"","key":"x y","statuses":[3,{"id":"a","kind":"x","more":1}],"workflow":null}}"#,
        "{}",
    ] {
        let value: Value = serde_json::from_str(stored).unwrap();
        let read = record(value.clone());
        assert_eq!(serde_json::to_string(&read).unwrap(), stored);
        assert_eq!(serde_json::to_value(&read).unwrap(), value);
    }
}

/// The same record holding other tasks is stored as it was, but for its tasks: without settings, with fields atm
/// doesn't know, in its order; holding none, its list stays
#[test]
fn a_record_holding_other_tasks_is_stored_as_it_was_but_for_them() {
    let read = record(json!({"other": 1, "tasks": [{"id": "T-1"}], "z": 2}));
    let tasks: Vec<Task> = serde_json::from_value(json!([{"id": "T-2"}, {"id": "T-3"}])).unwrap();
    assert_eq!(
        serde_json::to_string(&read.with_tasks(tasks)).unwrap(),
        r#"{"other":1,"tasks":[{"id":"T-2"},{"id":"T-3"}],"z":2}"#
    );
    assert_eq!(
        serde_json::to_string(&read.with_tasks(Vec::new())).unwrap(),
        r#"{"other":1,"tasks":[],"z":2}"#
    );
    assert_eq!(read.tasks().len(), 1, "the record itself as it was");
}

#[test]
fn what_the_task_list_holds_that_is_no_task_is_no_task_and_keeps_its_place() {
    let stored = r#"{"tasks":["junk",{"id":"T-1"},7,{"id":"T-2"},null]}"#;
    let mut read = record(serde_json::from_str(stored).unwrap());
    let ids = |r: &ProjectRecord| {
        r.tasks()
            .iter()
            .filter_map(Task::id)
            .map(crate::TaskId::as_str)
            .collect::<Vec<_>>()
            .join(" ")
    };
    assert_eq!(ids(&read), "T-1 T-2");
    assert_eq!(serde_json::to_string(&read).unwrap(), stored);
    // With fewer tasks than it was read with, what is left of the others comes after the last task
    read.tasks_mut().clear();
    assert_eq!(
        serde_json::to_string(&read).unwrap(),
        r#"{"tasks":["junk",7,null]}"#
    );
    read.tasks_mut()
        .push(serde_json::from_value::<Task>(json!({"id": "T-3"})).unwrap());
    assert_eq!(
        serde_json::to_string(&read).unwrap(),
        r#"{"tasks":["junk",{"id":"T-3"},7,null]}"#
    );
}

#[test]
fn settings_that_arent_an_object_are_kept_until_changed_and_an_emptied_task_list_stays() {
    let stored = r#"{"x":1,"meta":"odd","tasks":[{"id":"T-1"}]}"#;
    let mut read = record(serde_json::from_str(stored).unwrap());
    assert_eq!(serde_json::to_string(&read).unwrap(), stored);
    read.tasks_mut().clear();
    assert_eq!(
        serde_json::to_string(&read).unwrap(),
        r#"{"x":1,"meta":"odd","tasks":[]}"#
    );
    read.set_repository("https://example.com/a");
    assert_eq!(
        serde_json::to_string(&read).unwrap(),
        r#"{"x":1,"meta":{"repository":"https://example.com/a"},"tasks":[]}"#
    );
    // A record with no tasks list and no tasks writes none
    assert_eq!(serde_json::to_string(&ProjectRecord::new()).unwrap(), "{}");
}

#[test]
fn a_record_of_settings_and_tasks_stores_them_in_that_order() {
    let info: ProjectInfo = serde_json::from_value(json!({"key": "ATM"})).unwrap();
    let made = ProjectRecord::of(
        info,
        vec![serde_json::from_value::<Task>(json!({"id": "T-1"})).unwrap()],
    );
    assert_eq!(
        serde_json::to_string(&made).unwrap(),
        r#"{"meta":{"key":"ATM"},"tasks":[{"id":"T-1"}]}"#
    );
    assert_eq!(
        serde_json::to_string(&ProjectRecord::of(ProjectInfo::default(), Vec::new())).unwrap(),
        r#"{"meta":{},"tasks":[]}"#
    );
}

#[test]
fn tasks_added_to_a_record_without_any_are_stored_last() {
    let mut read = record(json!({"meta": {}}));
    read.tasks_mut()
        .push(serde_json::from_value::<Task>(json!({"id": "T-1"})).unwrap());
    assert_eq!(
        serde_json::to_string(&read).unwrap(),
        r#"{"meta":{},"tasks":[{"id":"T-1"}]}"#
    );
}

#[test]
fn the_tasks_are_read_and_changed_in_place() {
    let mut read = record(json!({"tasks": [{"id": "T-1"}, {"id": "T-2", "name": "N"}]}));
    assert_eq!(read.tasks().len(), 2);
    let id = |id: &str| crate::TaskId::parse(id).unwrap();
    assert_eq!(read.task(&id("T-2")).and_then(Task::name), Some("N"));
    assert_eq!(read.task(&id("T-3")), None);
    read.tasks_mut()[0].set_name("M");
    assert_eq!(read.task(&id("T-1")).and_then(Task::name), Some("M"));
}

#[test]
fn the_settings_are_meta_when_it_is_an_object_and_none_otherwise() {
    let read = record(json!({"meta": {"key": "ATM", "lease_minutes": 5}}));
    assert_eq!(read.key().map(crate::ProjectKey::as_str), Some("ATM"));
    assert_eq!(
        serde_json::to_value(read.info()).unwrap(),
        json!({"key": "ATM", "lease_minutes": 5})
    );
    for none in [json!({"meta": "odd"}), json!({})] {
        let odd = record(none.clone());
        assert!(odd.info().is_empty(), "{none}");
        assert_eq!(odd.key(), None, "{none}");
    }
}

#[test]
fn settings_set_on_a_record_with_none_are_made_first() {
    for start in [json!({}), json!({"meta": "odd"}), json!({"meta": {"a": 1}})] {
        let mut read = record(start.clone());
        read.set_next_number(3);
        assert_eq!(read.next_number(), Some(3), "{start}");
    }
}

#[test]
fn tolerant_settings_replace_the_records_whole() {
    let mut read = record(json!({"meta": {"key": "ATM", "types": []}, "tasks": []}));
    read.set_info(serde_json::from_value(json!({"project": "P"})).unwrap());
    assert_eq!(
        serde_json::to_value(&read).unwrap(),
        json!({"meta": {"project": "P"}, "tasks": []})
    );
}

#[test]
fn the_format_is_metas_and_the_legacy_one_without() {
    // (meta, format, keys format)
    for (meta, format, keys) in [
        (json!({}), Some(1), false),
        (json!({"format": 1}), Some(1), false),
        (json!({"format": 2}), Some(2), true),
        (json!({"format": 0}), None, false),
        (json!({"format": "2"}), None, false),
        (json!({"format": null}), None, false),
    ] {
        let read = record(json!({"meta": meta}));
        assert_eq!(
            (read.format(), read.keys_format()),
            (format, keys),
            "{meta}"
        );
    }
    assert_eq!(ProjectRecord::new().format(), Some(1));
    assert_eq!(record(json!({"meta": "odd"})).format(), Some(1));
}
