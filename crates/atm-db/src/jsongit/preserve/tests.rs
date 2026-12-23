//! The file written again: what the records didn't read kept, field by field and element by element.

use serde_json::{Value, json};

use super::{merged, preserved_text};

/// `merged` of three documents, as JSON text with its fields in order
#[allow(
    clippy::needless_pass_by_value,
    reason = "the cases' documents, written inline"
)]
fn merge(stored: Value, read: Value, written: Value) -> String {
    merged(stored, &read, written).to_string()
}

#[test]
fn what_is_written_as_it_was_read_stays_as_the_file_has_it() {
    let stored = json!({"b": 1, "a": "x", "custom": {"z": 1}, "n": "five"});
    let read = json!({"a": "x", "b": 1, "n": null});
    assert_eq!(
        merge(stored.clone(), read.clone(), read),
        stored.to_string()
    );
}

#[test]
fn a_field_not_read_stays_in_its_place_until_the_record_sets_it() {
    let stored = json!({"id": "T-1", "custom": 1, "name": "a", "priority": "high"});
    let read = json!({"id": "T-1", "name": "a"});
    assert_eq!(
        merge(
            stored.clone(),
            read.clone(),
            json!({"id": "T-1", "name": "b"})
        ),
        r#"{"id":"T-1","custom":1,"name":"b","priority":"high"}"#,
        "unknown and malformed kept, the changed field in its place"
    );
    assert_eq!(
        merge(
            stored,
            read,
            json!({"id": "T-1", "name": "a", "priority": "P1"})
        ),
        r#"{"id":"T-1","custom":1,"name":"a","priority":"P1"}"#,
        "a malformed field the record sets is its value now"
    );
}

#[test]
fn a_value_read_as_something_else_stays_while_the_record_gives_what_it_read() {
    // A list with an element atm couldn't read
    let stored = json!({"labels": ["a", 5], "name": "x"});
    let read = json!({"labels": ["a"], "name": "x"});
    assert_eq!(
        merge(
            stored.clone(),
            read.clone(),
            json!({"labels": ["a"], "name": "y"})
        ),
        r#"{"labels":["a",5],"name":"y"}"#
    );
    assert_eq!(
        merge(stored, read, json!({"labels": ["a", "b"], "name": "x"})),
        r#"{"labels":["a","b"],"name":"x"}"#,
        "changed: what the record gives"
    );
}

#[test]
fn a_default_the_file_left_out_stays_out_a_field_removed_goes_one_gained_follows() {
    let stored = json!({"name": "x", "gone": 1});
    let read = json!({"name": "x", "gone": 1, "status": "todo"});
    assert_eq!(
        merge(
            stored.clone(),
            read.clone(),
            json!({"name": "y", "status": "todo"})
        ),
        r#"{"name":"y"}"#
    );
    assert_eq!(
        merge(
            stored,
            read,
            json!({"name": "x", "status": "done", "done_at": "now", "gone": 1})
        ),
        r#"{"name":"x","gone":1,"status":"done","done_at":"now"}"#
    );
}

#[test]
fn list_elements_are_paired_by_id_each_keeping_what_it_didnt_read() {
    let stored = json!({"tasks": [
        {"id": "T-1", "custom": true, "name": "a"},
        {"id": "T-2", "name": "b", "x": 1},
        {"id": "T-3", "name": "c"}
    ]});
    let read = json!({"tasks": [
        {"id": "T-1", "name": "a"},
        {"id": "T-2", "name": "b"},
        {"id": "T-3", "name": "c"}
    ]});
    let written = json!({"tasks": [
        {"id": "T-2", "name": "B"},
        {"id": "T-1", "name": "a"},
        {"id": "T-4", "name": "d"}
    ]});
    assert_eq!(
        merge(stored, read, written),
        r#"{"tasks":[{"id":"T-2","name":"B","x":1},{"id":"T-1","custom":true,"name":"a"},{"id":"T-4","name":"d"}]}"#,
        "moved, changed, removed and added, each keeping its own"
    );
}

#[test]
fn elements_without_an_id_are_paired_by_being_the_same() {
    let stored = json!([{"at": 1, "text": "a", "x": 1}, {"at": 2, "text": "b"}]);
    let read = json!([{"at": 1, "text": "a"}, {"at": 2, "text": "b"}]);
    assert_eq!(
        merge(
            stored,
            read,
            json!([{"at": 1, "text": "a"}, {"at": 3, "text": "c"}])
        ),
        r#"[{"at":1,"text":"a","x":1},{"at":3,"text":"c"}]"#
    );
}

#[test]
fn a_list_atm_read_fewer_elements_of_is_written_as_the_record_has_it_once_changed() {
    let stored = json!({"tasks": [{"id": "T-1"}, 7, {"id": "T-2"}]});
    let read = json!({"tasks": [{"id": "T-1"}, {"id": "T-2"}]});
    assert_eq!(
        merge(
            stored.clone(),
            read.clone(),
            json!({"tasks": [{"id": "T-1"}, {"id": "T-2"}]})
        ),
        stored.to_string()
    );
    assert_eq!(
        merge(stored, read, json!({"tasks": [{"id": "T-1"}]})),
        r#"{"tasks":[{"id":"T-1"}]}"#
    );
}

#[test]
fn a_new_file_or_one_that_isnt_json_is_what_the_record_writes() {
    let written = json!({"tasks": []});
    let expected = "{\n  \"tasks\": []\n}\n";
    assert_eq!(preserved_text(None, &written, &written), expected);
    assert_eq!(
        preserved_text(Some("not json"), &written, &written),
        expected
    );
    assert_eq!(
        preserved_text(
            Some(r#"{"x":1,"tasks":[]}"#),
            &json!({"tasks": []}),
            &written
        ),
        "{\n  \"x\": 1,\n  \"tasks\": []\n}\n"
    );
}
