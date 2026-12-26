use serde_json::{Value, json};

use super::ProjectRecord;
use crate::{Project, Task};

fn record(value: Value) -> ProjectRecord {
    serde_json::from_value(value).unwrap()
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
fn a_record_is_stored_as_it_reads_it() {
    for (stored, written) in [
        (
            r#"{"meta":{"key":"ATM","z":1},"tasks":[{"status":"todo","id":"T-1","new":[1]}]}"#,
            r#"{"meta":{"key":"ATM"},"tasks":[{"id":"T-1","status":"todo"}]}"#,
        ),
        (
            r#"{"tasks":[],"other":{"b":1},"meta":{}}"#,
            r#"{"meta":{},"tasks":[]}"#,
        ),
        (r#"{"meta":"odd"}"#, r#"{"tasks":[]}"#),
        ("{}", r#"{"tasks":[]}"#),
    ] {
        let read = record(serde_json::from_str(stored).unwrap());
        assert_eq!(serde_json::to_string(&read).unwrap(), written, "{stored}");
    }
}

#[test]
fn what_the_task_list_holds_that_is_no_task_is_no_task() {
    let read = record(json!({"tasks": ["junk", {"id": "T-1"}, 7, {"id": "T-2"}, null, []]}));
    let ids: Vec<&str> = read
        .tasks()
        .iter()
        .filter_map(Task::id)
        .map(crate::TaskId::as_str)
        .collect();
    assert_eq!(ids, ["T-1", "T-2"]);
}

#[test]
fn a_record_holding_other_tasks_keeps_its_settings() {
    let read = record(json!({"meta": {"key": "ATM"}, "tasks": [{"id": "T-1"}]}));
    let tasks: Vec<Task> = serde_json::from_value(json!([{"id": "T-2"}, {"id": "T-3"}])).unwrap();
    assert_eq!(
        serde_json::to_string(&read.with_tasks(tasks)).unwrap(),
        r#"{"meta":{"key":"ATM"},"tasks":[{"id":"T-2"},{"id":"T-3"}]}"#
    );
    assert_eq!(read.tasks().len(), 1, "the record itself as it was");
}

#[test]
fn a_record_of_settings_and_tasks_stores_them_in_that_order() {
    let info: Project = serde_json::from_value(json!({"key": "ATM"})).unwrap();
    let made = ProjectRecord::of(
        info,
        vec![serde_json::from_value::<Task>(json!({"id": "T-1"})).unwrap()],
    );
    assert_eq!(
        serde_json::to_string(&made).unwrap(),
        r#"{"meta":{"key":"ATM"},"tasks":[{"id":"T-1"}]}"#
    );
    assert_eq!(
        serde_json::to_string(&ProjectRecord::of(Project::default(), Vec::new())).unwrap(),
        r#"{"meta":{},"tasks":[]}"#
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
fn the_sprints_releases_and_phases_are_the_records_beside_its_settings() {
    let read = record(json!({"meta": {
        "key": "ATM",
        "sprints": [{"id": "S1"}, {"goal": "no id"}],
        "releases": [{"id": "v1"}],
        "phases": [{"id": 1, "name": "One"}, "two"]
    }}));
    let sprints: Vec<&str> = read.sprint_entries().map(|s| s.id().as_str()).collect();
    assert_eq!(sprints, ["S1"]);
    let releases: Vec<&str> = read.release_entries().map(|r| r.id().as_str()).collect();
    assert_eq!(releases, ["v1"]);
    let phases: Vec<_> = read.phases().map(|p| (p.id(), p.name())).collect();
    assert_eq!(
        phases,
        [(Some(1), Some("One"))],
        "an entry that isn't a phase is none"
    );
    assert!(read.has_phases());
    assert_eq!(
        serde_json::to_value(read.info()).unwrap(),
        json!({"key": "ATM"})
    );
    assert_eq!(record(json!({})).sprint_entries().count(), 0);
}

#[test]
fn new_settings_leave_the_sprints_and_releases_as_they_are() {
    let mut read = record(
        json!({"meta": {"key": "ATM", "sprints": [{"id": "S1"}], "releases": [{"id": "v1"}]}}),
    );
    read.set_info(serde_json::from_value(json!({"project": "P"})).unwrap());
    assert_eq!(
        serde_json::to_value(&read).unwrap(),
        json!({"meta": {"project": "P", "sprints": [{"id": "S1"}], "releases": [{"id": "v1"}]}, "tasks": []})
    );
}

#[test]
fn the_format_is_metas_and_the_legacy_one_without() {
    for (meta, format, keys) in [
        (json!({}), Some(1), false),
        (json!({"format": 1}), Some(1), false),
        (json!({"format": 2}), Some(2), true),
        (json!({"format": 0}), None, false),
        (json!({"format": "2"}), Some(1), false),
        (json!({"format": null}), Some(1), false),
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
