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
    for not_a_task in [json!(null), json!("T-1"), json!(7)] {
        assert!(
            serde_json::from_value::<Task>(not_a_task.clone()).is_err(),
            "{not_a_task}"
        );
    }
}

#[test]
fn a_task_is_written_in_its_fields_order_without_what_it_doesnt_know() {
    let stored = r#"{"status":"todo","id":"T-1","from_a_newer_atm":{"z":1,"a":[2]},"name":"N"}"#;
    let read: Task = serde_json::from_str(stored).unwrap();
    assert_eq!(
        serde_json::to_string(&read).unwrap(),
        r#"{"id":"T-1","name":"N","status":"todo"}"#
    );
}

#[test]
fn a_whole_task_atm_wrote_reads_and_writes_back_byte_for_byte() {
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
    let written = serde_json::to_string(&serde_json::from_str::<Task>(stored).unwrap()).unwrap();
    let again: Task = serde_json::from_str(&written).unwrap();
    assert_eq!(serde_json::to_string(&again).unwrap(), written);
    let (stored, written): (Value, Value) = (
        serde_json::from_str(stored).unwrap(),
        serde_json::from_str(&written).unwrap(),
    );
    assert_eq!(written, stored, "every field read and written");
}

#[test]
fn a_field_of_the_wrong_type_reads_as_absent() {
    let stored = concat!(
        r#"{"id":7,"name":null,"status":["todo"],"sprint":"no $ sprint","release":"not a release!","#,
        r#""created_at":"yesterday","number":-1,"labels":"ux","notes":"broken","pr":{"url":"x"},"#,
        r#""questions":"why?","phase":"two"}"#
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
    assert!(!read.has_phase(), "a phase atm can't read is none");
    assert!(read.is_empty());
    read.set_status(&StatusId::parse("todo").unwrap());
    read.set_name("N");
    assert_eq!(
        serde_json::to_string(&read).unwrap(),
        r#"{"name":"N","status":"todo"}"#
    );
}

#[test]
fn a_change_writes_its_fields_in_their_declared_order() {
    let mut t = task(json!({"status": "todo", "id": "T-1"}));
    let at = Instant::parse("2026-05-01T08:00:00Z").unwrap();
    t.touch(None, at);
    t.start(at, Some(&crate::Actor::named("claude:1")));
    t.set_labels(vec![label("ux")]);
    assert_eq!(
        stored(&t),
        r#"{"id":"T-1","status":"todo","labels":["ux"],"updated_at":"2026-05-01T08:00:00Z","started_at":"2026-05-01T08:00:00Z","started_by":"claude:1","worker":{"who":"claude:1","since":"2026-05-01T08:00:00Z"}}"#
    );
    assert!(!t.unset_with(), "it had none");
    assert!(t.remove_label(&label("ux")), "emptied: the field goes");
    t.record_commit(&CommitSha::parse("abc").unwrap());
    t.set_status(&StatusId::parse("in_progress").unwrap());
    t.set_labels(vec![label("api")]);
    assert_eq!(
        stored(&t),
        r#"{"id":"T-1","status":"in_progress","labels":["api"],"updated_at":"2026-05-01T08:00:00Z","started_at":"2026-05-01T08:00:00Z","started_by":"claude:1","commit":"abc","commits":["abc"],"worker":{"who":"claude:1","since":"2026-05-01T08:00:00Z"}}"#
    );
}

#[test]
fn every_commit_recorded_is_kept_in_order_once_and_the_latest_shows() {
    let sha = |text: &str| CommitSha::parse(text).unwrap();
    let listed = |t: &Task| t.commits().map(ToString::to_string).collect::<Vec<_>>();
    let mut t = task(json!({"id": "T-1"}));
    assert_eq!(listed(&t), Vec::<String>::new());
    assert_eq!(t.commit(), None);
    t.record_commit(&sha("aaa"));
    assert_eq!(listed(&t), ["aaa"]);
    t.record_commit(&sha("bbb"));
    t.record_commit(&sha("aaa"));
    assert_eq!(
        listed(&t),
        ["aaa", "bbb"],
        "once each, in the order recorded"
    );
    assert_eq!(t.commit(), Some(&sha("aaa")), "the latest recorded shows");
    let older = task(json!({"id": "T-1", "commit": "ccc"}));
    assert_eq!(listed(&older), ["ccc"], "a task from before the list");
    let mut older = older;
    older.record_commit(&sha("ddd"));
    assert_eq!(listed(&older), ["ccc", "ddd"]);
    assert_eq!(older.commit(), Some(&sha("ddd")));
    let malformed = task(json!({"id": "T-1", "commit": "eee", "commits": 7}));
    assert_eq!(
        listed(&malformed),
        ["eee"],
        "a malformed list reads as missing"
    );
    let named = task(json!({"id": "T-1", "commit": "fff", "commits": ["HEAD", "--all", "fff"]}));
    assert_eq!(listed(&named), ["fff"], "an entry that isn't a SHA too");
}

#[test]
fn a_fields_text_is_read_and_anything_else_is_absent() {
    let whole = task(json!({"id": "T-1", "name": "N", "status": "todo", "sprint": "S"}));
    assert_eq!(whole.id().unwrap(), "T-1");
    assert_eq!(whole.name(), Some("N"));
    assert_eq!(whole.status().unwrap(), "todo");
    assert_eq!(whole.sprint(), Some(&SprintId::parse("S").unwrap()));
    let odd = task(json!({"id": 7, "name": null, "status": ["todo"], "sprint": {}}));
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
        task(json!({"x": 1})).is_empty(),
        "a field atm doesn't know is the store's to keep"
    );
    assert!(!Task::draft("N").is_empty());
}

#[test]
fn tasks_are_the_same_whatever_order_their_fields_were_in() {
    assert_eq!(
        task(json!({"id": "T-1", "name": "N"})),
        serde_json::from_str::<Task>(r#"{"name":"N","id":"T-1"}"#).unwrap()
    );
}
