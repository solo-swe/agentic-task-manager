//! The Edit mode's request on a project in memory: read as `atm task edit`'s change, its values checked, and the
//! collection's policy (who edits, and when).

use atm_common::{Task, TaskId};
use atm_db::MemoryStore;
use serde_json::{Map, Value, json};

use super::*;
use crate::runtime::MemoryRuntime;

fn project_of(tasks: Value, meta: Value, actor: &str) -> Project {
    let list: Vec<Task> = serde_json::from_value(tasks).unwrap();
    let meta: Map<String, Value> = serde_json::from_value(meta).unwrap();
    MemoryRuntime::of(MemoryStore::new(list, Vec::new(), &meta).unwrap())
        .open("p1")
        .with_actor(Some(actor.into()))
}

/// A project working on its inbox, these its items (ADR-020), run by `actor`.
fn inbox_of(items: Value, actor: &str) -> Project {
    let mut list: Vec<Task> = serde_json::from_value(items).unwrap();
    for item in &mut list {
        item.set_collection(atm_common::Collection::Inbox);
    }
    MemoryRuntime::of(MemoryStore::new(list, Vec::new(), &Map::new()).unwrap())
        .open("p1")
        .on_collection(atm_common::Collection::Inbox)
        .unwrap()
        .with_actor(Some(actor.into()))
}

fn tasks() -> Value {
    json!([
        {"id": "T-1", "name": "One", "status": "todo", "type": "feature", "priority": "P2",
         "labels": ["ui", "api"], "dependencies": ["T-2"], "files": ["a.rs"]},
        {"id": "T-2", "name": "Two", "status": "done"},
        {"id": "T-3", "name": "Three", "status": "todo"}
    ])
}

fn request(v: Value) -> TaskEditRequest {
    serde_json::from_value(v).expect("a request")
}

fn t1() -> TaskId {
    TaskId::parse("T-1").unwrap()
}

fn stored(p: &Project, id: &str) -> Value {
    let task = p
        .store()
        .get_task(&TaskId::parse(id).unwrap())
        .unwrap()
        .cloned()
        .unwrap();
    json!(task)
}

#[test]
fn each_field_sent_is_changed_and_what_isnt_sent_stays() {
    let mut p = project_of(tasks(), json!({}), "claude:a");
    let report = edit_by_request(
        &mut p,
        &t1(),
        &request(json!({
            "name": "One, better", "description": "Now *with* text", "type": "bugfix", "priority": "P1",
            "add_labels": ["cli"], "remove_labels": ["ui"],
            "add_dependencies": ["T-3"], "remove_dependencies": ["T-2"],
            "add_related": ["T-2"], "add_files": ["b.rs"]
        })),
    )
    .unwrap();
    assert_eq!(
        report.changed,
        [
            "name",
            "description",
            "type",
            "priority",
            "files",
            "labels",
            "related",
            "dependencies"
        ]
    );
    let task = stored(&p, "T-1");
    assert_eq!(
        (
            &task["name"],
            &task["description"],
            &task["type"],
            &task["priority"]
        ),
        (
            &json!("One, better"),
            &json!("Now *with* text"),
            &json!("bugfix"),
            &json!("P1")
        )
    );
    assert_eq!(task["labels"], json!(["api", "cli"]));
    assert_eq!(task["dependencies"], json!(["T-3"]));
    assert_eq!(task["related"], json!(["T-2"]));
    assert_eq!(task["files"], json!(["a.rs", "b.rs"]));
    // Nothing sent: nothing changes, and the task isn't touched
    let before = stored(&p, "T-1");
    let unchanged = edit_by_request(&mut p, &t1(), &request(json!({}))).unwrap();
    assert_eq!(unchanged.changed, Vec::<String>::new());
    assert_eq!(stored(&p, "T-1"), before);
}

/// What the page didn't show isn't taken away: a label someone added meanwhile stays
#[test]
fn only_what_the_request_names_is_taken_away() {
    let mut p = project_of(tasks(), json!({}), "claude:a");
    edit_by_request(
        &mut p,
        &t1(),
        &request(json!({"remove_labels": ["ui"], "remove_files": ["gone.rs"]})),
    )
    .unwrap();
    let task = stored(&p, "T-1");
    assert_eq!(
        (&task["labels"], &task["files"]),
        (&json!(["api"]), &json!(["a.rs"]))
    );
}

/// Each refusal writes nothing
#[test]
fn what_isnt_a_value_or_a_task_is_refused() {
    let cases = [
        (json!({"name": "  "}), "a task's name says something"),
        (json!({"type": "nope"}), "nope"),
        (json!({"priority": "P9"}), "P9"),
        (json!({"add_labels": ["has space"]}), "label"),
        (json!({"add_dependencies": ["T-9"]}), "T-9"),
        (json!({"add_dependencies": ["T-1"]}), "itself"),
        (json!({"add_related": ["T-9"]}), "T-9"),
        (json!({"add_files": ["../out"]}), ".."),
    ];
    for (given, refusal) in cases {
        let mut p = project_of(tasks(), json!({}), "claude:a");
        let before = stored(&p, "T-1");
        let error = edit_by_request(&mut p, &t1(), &request(given.clone())).unwrap_err();
        assert!(error.to_string().contains(refusal), "{given}: {error}");
        assert_eq!(stored(&p, "T-1"), before, "{given}");
    }
    let mut p = project_of(tasks(), json!({}), "claude:a");
    assert!(
        edit_by_request(
            &mut p,
            &TaskId::parse("T-9").unwrap(),
            &request(json!({"name": "x"}))
        )
        .is_err()
    );
}

#[test]
fn a_request_takes_only_its_fields() {
    for given in [
        json!({"status": "done"}),
        json!({"sprint": "S1"}),
        json!({"labels": ["ui"]}),
        json!({"name": 3}),
    ] {
        assert!(
            serde_json::from_value::<TaskEditRequest>(given.clone()).is_err(),
            "{given}"
        );
    }
}

/// The inbox's items: a person edits one while it is open; an agent never, and no one once it is decided; a type it
/// hasn't is refused
#[test]
fn an_inbox_item_is_a_persons_to_edit_while_open() {
    let items = json!([
        {"id": "IN-1", "name": "Open", "status": "created"},
        {"id": "IN-2", "name": "Done with", "status": "discarded"}
    ]);
    let item = |id: &str| TaskId::parse(id).unwrap();
    let mut agent = inbox_of(items.clone(), "claude:a");
    assert_eq!(
        edit_by_request(&mut agent, &item("IN-1"), &request(json!({"name": "x"})))
            .unwrap_err()
            .to_string(),
        "only a person may edit a task in the inbox"
    );
    let mut person = inbox_of(items, "Hakan");
    assert_eq!(
        edit_by_request(&mut person, &item("IN-2"), &request(json!({"name": "x"})))
            .unwrap_err()
            .to_string(),
        "a task of the inbox is edited only while it is open"
    );
    assert!(
        edit_by_request(
            &mut person,
            &item("IN-1"),
            &request(json!({"priority": "P1"}))
        )
        .unwrap_err()
        .to_string()
        .contains("no types or priorities")
    );
    let report = edit_by_request(
        &mut person,
        &item("IN-1"),
        &request(json!({"name": "Open, renamed", "description": "More"})),
    )
    .unwrap();
    assert_eq!(report.changed, ["name", "description"]);
    assert_eq!(stored(&person, "IN-1")["updated_by"], json!("Hakan"));
}
