//! A task read from its stored object and written back: typed fields, what it doesn't know or reads as absent kept as
//! stored, the fields' order, and the order a change gives the fields it adds.

use serde_json::{Value, json};

use super::Task;
use crate::{CommitSha, Instant, Label, SprintId, StatusId};

fn label(text: &str) -> Label {
    Label::parse(text).unwrap()
}

fn task(value: Value) -> Task {
    serde_json::from_value(value).unwrap()
}

fn stored(task: &Task) -> String {
    serde_json::to_string(task).unwrap()
}

#[test]
fn only_an_object_is_a_task() {
    assert_eq!(
        serde_json::from_value::<Task>(json!({})).ok(),
        Some(Task::new())
    );
    for not_a_task in [json!(null), json!("T-1"), json!(7), json!([{"id": "T-1"}])] {
        assert!(
            serde_json::from_value::<Task>(not_a_task.clone()).is_err(),
            "{not_a_task}"
        );
    }
}

#[test]
fn a_task_stored_again_is_unchanged_in_its_order_and_its_unknown_fields() {
    let stored = r#"{"status":"todo","id":"T-1","from_a_newer_atm":{"z":1,"a":[2]},"name":"N"}"#;
    let read: Task = serde_json::from_str(stored).unwrap();
    assert_eq!(serde_json::to_string(&read).unwrap(), stored);
    let value: Value = serde_json::from_str(stored).unwrap();
    assert_eq!(json!(read), value);
    assert_eq!(serde_json::to_string(&json!(read)).unwrap(), stored);
}

/// Every field atm knows, in an order of its own, with an entry of each history: written back byte for byte
#[test]
fn a_whole_task_reads_and_writes_back_byte_for_byte() {
    let stored = concat!(
        r#"{"id":"0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8a01","number":7,"aliases":["T-7"],"name":"N","type":"feature","#,
        r#""status":"done","description":"D","priority":"P1","labels":["ux"],"dependencies":[],"requirements":["FR-1"],"#,
        r#""use_cases":[],"files":["a.rs"],"created_at":"2026-05-01T08:00:00Z","updated_at":"2026-05-01T09:00:00Z","#,
        r#""created_by":"hakan","updated_by":"claude:1","sprint_history":[{"sprint":"S1","from":"2026-05-01T08:00:00Z"}],"#,
        r#""sprint":"S1","release":"1.0","components":["cli"],"review":"async","with":"user","related":["T-2"],"#,
        r#""started_at":"2026-05-01T08:10:00Z","started_by":"claude:1","attempts":[{"from":"2026-05-01T08:00:00Z","#,
        r#""to":"2026-05-01T08:05:00Z","outcome":"lapsed","by":"claude:2"}],"blocks":[{"from":"2026-05-01T08:01:00Z","#,
        r#""to":"2026-05-01T08:02:00Z","on":"user"}],"reviews":[{"from":"2026-05-01T08:20:00Z","#,
        r#""to":"2026-05-01T08:30:00Z","outcome":"approved"}],"code_reviews":[{"id":"r1","ref":"CR-1"}],"#,
        r#""notes":[{"at":"2026-05-01T08:30:00Z","kind":"outcome","text":"Shipped","by":"claude:1"}],"#,
        r#""completed_at":"2026-05-01T08:40:00Z","completed_by":"claude:1","commit":"abc","#,
        r#""pr":{"number":3,"url":"https://x/3"},"merged_at":"2026-05-01T08:50:00Z","from":["IN-1"],"#,
        r#""last_failure":{"at":"2026-04-01T00:00:00Z","reason":"r"},"phase":2,"agent":"old"}"#
    );
    let read: Task = serde_json::from_str(stored).unwrap();
    assert_eq!(serde_json::to_string(&read).unwrap(), stored);
    assert_eq!(read.layout.unread_names().count(), 0, "every field typed");
}

/// A field of the wrong type reads as absent, is written back as stored, and is replaced once the task sets it
#[test]
fn a_field_of_the_wrong_type_reads_as_absent_and_is_written_back() {
    let stored = concat!(
        r#"{"id":7,"name":null,"status":["todo"],"sprint":"no $ sprint","release":"not a release!","#,
        r#""created_at":"yesterday","number":-1,"labels":"ux","notes":"broken","pr":{"url":"x"},"#,
        r#""questions":[1],"phase":"two"}"#
    );
    let mut read: Task = serde_json::from_str(stored).unwrap();
    assert_eq!(
        (read.id(), read.name(), read.status(), read.sprint()),
        (None, None, None, None)
    );
    assert_eq!(
        (read.release(), read.created_at(), read.number()),
        (None, None, None)
    );
    assert_eq!(
        (
            read.labels().count(),
            read.notes().count(),
            read.questions().count()
        ),
        (0, 0, 0)
    );
    assert_eq!((read.pull_request(), read.phase()), (None, None));
    assert!(read.has_phase(), "a phase of any type is one to migrate");
    assert_eq!(serde_json::to_string(&read).unwrap(), stored);
    read.set_status(&StatusId::parse("todo").unwrap());
    read.set_name("N");
    assert!(stored_starts(
        &read,
        r#"{"id":7,"name":"N","status":"todo","sprint":"no $ sprint""#
    ));
}

fn stored_starts(task: &Task, start: &str) -> bool {
    let written = stored(task);
    assert!(written.starts_with(start), "{written}");
    true
}

/// The fields a change adds go after those the task has, in the order it set them (not the order they are declared),
/// as the task file has always had them; one taken out and set again goes last
#[test]
fn a_change_adds_its_fields_after_the_others_in_the_order_it_set_them() {
    let mut t = task(json!({"status": "todo", "id": "T-1"}));
    let at = Instant::parse("2026-05-01T08:00:00Z").unwrap();
    t.touch(None, at);
    t.start(at, Some(&crate::Actor::named("claude:1")));
    t.set_labels(vec![label("ux")]);
    assert_eq!(
        stored(&t),
        r#"{"status":"todo","id":"T-1","updated_at":"2026-05-01T08:00:00Z","started_at":"2026-05-01T08:00:00Z","started_by":"claude:1","worker":{"who":"claude:1","since":"2026-05-01T08:00:00Z"},"labels":["ux"]}"#
    );
    assert!(!t.unset_with(), "it had none");
    assert!(t.remove_label(&label("ux")), "emptied: the field goes");
    t.record_commit(&CommitSha::parse("abc").unwrap());
    t.set_status(&StatusId::parse("in_progress").unwrap());
    t.set_labels(vec![label("api")]);
    assert_eq!(
        stored(&t),
        r#"{"status":"in_progress","id":"T-1","updated_at":"2026-05-01T08:00:00Z","started_at":"2026-05-01T08:00:00Z","started_by":"claude:1","worker":{"who":"claude:1","since":"2026-05-01T08:00:00Z"},"commit":"abc","labels":["api"]}"#
    );
}

#[test]
fn a_fields_text_is_read_and_anything_else_is_absent() {
    let whole = task(json!({"id": "T-1", "name": "N", "status": "todo", "sprint": "S"}));
    assert_eq!(whole.id().unwrap(), "T-1");
    assert_eq!(whole.name(), Some("N"));
    assert_eq!(whole.status().unwrap(), "todo");
    assert_eq!(whole.sprint(), Some(&SprintId::parse("S").unwrap()));
    let odd = task(json!({"id": 7, "name": null, "status": ["todo"], "sprint": {}}));
    // A text that isn't the field's kind of value is absent too
    let malformed = task(json!({"id": "no $ id", "status": "", "sprint": "no $ sprint"}));
    let empty = Task::new();
    for task in [odd, malformed, empty] {
        assert_eq!(task.id(), None);
        assert_eq!(task.name(), None);
        assert_eq!(task.status(), None);
        assert_eq!(task.sprint(), None);
    }
}

#[test]
fn a_task_with_nothing_stored_is_empty() {
    assert!(Task::new().is_empty());
    assert!(task(json!({})).is_empty());
    assert!(
        !task(json!({"x": 1})).is_empty(),
        "an unknown field is something"
    );
    assert!(!Task::draft("N").is_empty());
}

#[test]
fn tasks_are_the_same_whatever_order_their_fields_were_in() {
    assert_eq!(
        task(json!({"id": "T-1", "name": "N"})),
        serde_json::from_str::<Task>(r#"{"name":"N","id":"T-1"}"#).unwrap()
    );
    assert_ne!(
        task(json!({"id": "T-1", "x": 1})),
        task(json!({"id": "T-1", "x": 2}))
    );
}

/// Its fields by the names its file has them under (`type`, not the struct's `kind`); one it doesn't know isn't one
#[test]
fn a_task_names_its_malformed_fields_not_those_it_doesnt_know() {
    let read = task(json!({
        "id": "T-1", "type": 5, "custom": 1, "created_at": "soon", "sprint": 5, "labels": ["ok", 3], "pr": {"url": "u"}
    }));
    assert_eq!(
        crate::json_record::held_by_name(&read.malformed_fields()),
        [
            ("type", "5".into()),
            ("created_at", "'soon'".into()),
            ("sprint", "5".into()),
            ("labels", "3".into()),
            ("pr", r#"{"url":"u"}"#.into()),
        ]
    );
    assert_eq!(
        task(json!({"id": "T-1", "custom": 1})).malformed_fields(),
        Vec::new()
    );
}
