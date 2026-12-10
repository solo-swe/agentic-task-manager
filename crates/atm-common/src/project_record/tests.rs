//! A project's record over what the task file stores: what is one, that storing it again changes nothing, and its
//! settings and tasks read and changed in place.

use serde_json::{Value, json};

use super::ProjectRecord;
use crate::Task;

fn record(value: Value) -> ProjectRecord {
    ProjectRecord::from_value(value).unwrap()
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
            ProjectRecord::from_value(value.clone()).is_some(),
            is_one,
            "{value}"
        );
    }
    assert_eq!(
        ProjectRecord::from_value(json!({})),
        Some(ProjectRecord::new())
    );
}

#[test]
fn a_record_stored_again_is_unchanged_in_its_order_and_its_unknown_fields() {
    for stored in [
        r#"{"meta":{"key":"ATM","z":1},"tasks":[{"status":"todo","id":"T-1","new":[1]}]}"#,
        r#"{"tasks":[],"other":{"b":1,"a":2},"meta":{}}"#,
        r#"{"meta":{}}"#,
        "{}",
    ] {
        let value: Value = serde_json::from_str(stored).unwrap();
        let read = record(value.clone());
        assert_eq!(serde_json::to_string(&read).unwrap(), stored);
        assert_eq!(read.to_value(), value);
    }
}

#[test]
fn what_the_task_list_holds_that_is_no_task_is_no_task_and_keeps_its_place() {
    let stored = r#"{"tasks":["junk",{"id":"T-1"},7,{"id":"T-2"},null]}"#;
    let mut read = record(serde_json::from_str(stored).unwrap());
    let ids = |r: &ProjectRecord| {
        r.tasks()
            .iter()
            .filter_map(Task::id)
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
    read.meta_mut().insert("key".into(), json!("ATM"));
    assert_eq!(
        serde_json::to_string(&read).unwrap(),
        r#"{"x":1,"meta":{"key":"ATM"},"tasks":[]}"#
    );
    // A record with no tasks list and no tasks writes none
    assert_eq!(serde_json::to_string(&ProjectRecord::new()).unwrap(), "{}");
}

#[test]
fn a_record_of_settings_and_tasks_stores_them_in_that_order() {
    let meta = json!({"key": "ATM"}).as_object().unwrap().clone();
    let made = ProjectRecord::of(
        meta,
        vec![serde_json::from_value::<Task>(json!({"id": "T-1"})).unwrap()],
    );
    assert_eq!(
        serde_json::to_string(&made).unwrap(),
        r#"{"meta":{"key":"ATM"},"tasks":[{"id":"T-1"}]}"#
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
    assert_eq!(read.task("T-2").and_then(Task::name), Some("N"));
    assert_eq!(read.task("T-3"), None);
    read.tasks_mut()[0].set(crate::task::TextField::Name, "M");
    assert_eq!(read.task("T-1").and_then(Task::name), Some("M"));
}

#[test]
fn the_settings_are_meta_when_it_is_an_object() {
    let read = record(json!({"meta": {"key": "ATM", "lease_minutes": 5}}));
    assert_eq!(read.key(), Some("ATM"));
    assert_eq!(read.setting("lease_minutes"), Some(&json!(5)));
    assert_eq!(read.setting("none"), None);
    assert_eq!(read.meta().map(serde_json::Map::len), Some(2));
    let odd = record(json!({"meta": "odd"}));
    assert_eq!(odd.meta(), None);
    assert_eq!(odd.setting("key"), None);
    assert_eq!(odd.key(), None);
    assert_eq!(odd.stored_meta(), Some(&json!("odd")));
    assert_eq!(ProjectRecord::new().stored_meta(), None);
}

#[test]
fn changing_the_settings_makes_them_an_object_first() {
    for start in [json!({}), json!({"meta": "odd"}), json!({"meta": {"a": 1}})] {
        let mut read = record(start);
        read.meta_mut().insert("key".into(), json!("ATM"));
        assert_eq!(read.key(), Some("ATM"));
    }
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
    ] {
        let read = record(json!({"meta": meta}));
        assert_eq!(
            (read.format(), read.keys_format()),
            (format, keys),
            "{meta}"
        );
    }
    assert_eq!(ProjectRecord::new().format(), Some(1));
}
