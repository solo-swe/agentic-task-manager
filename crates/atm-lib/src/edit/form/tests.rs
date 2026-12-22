//! The Edit mode's form on a project in memory: each field's whole value made into `atm task edit`'s change, the
//! values checked, and the collection's policy (who edits, and when).

use atm_common::TaskId;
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

fn tasks() -> Value {
    json!([
        {"id": "T-1", "name": "One", "status": "todo", "type": "feature", "priority": "P2",
         "labels": ["ui", "api"], "dependencies": ["T-2"], "files": ["a.rs"]},
        {"id": "T-2", "name": "Two", "status": "done"},
        {"id": "T-3", "name": "Three", "status": "todo"}
    ])
}

fn form(v: Value) -> EditForm {
    serde_json::from_value(v).expect("a form")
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
fn each_field_sent_becomes_its_whole_value_and_what_isnt_sent_stays() {
    let mut p = project_of(tasks(), json!({}), "claude:a");
    let report = edit_by_form(
        &mut p,
        &t1(),
        &form(json!({
            "name": "One, better", "description": "Now *with* text", "type": "bugfix", "priority": "P1",
            "labels": ["api", "cli"], "dependencies": ["T-3"], "related": ["T-2"], "files": ["a.rs", "b.rs"]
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
    let unchanged = edit_by_form(&mut p, &t1(), &form(json!({}))).unwrap();
    assert_eq!(unchanged.changed, Vec::<String>::new());
    assert_eq!(stored(&p, "T-1"), before);
    // An empty list empties the field, as `atm task edit --remove-label` does
    edit_by_form(
        &mut p,
        &t1(),
        &form(json!({"labels": [], "dependencies": []})),
    )
    .unwrap();
    let task = stored(&p, "T-1");
    assert_eq!(
        (&task["labels"], &task["dependencies"]),
        (&json!([]), &json!([]))
    );
}

#[test]
fn a_value_already_there_changes_nothing() {
    let mut p = project_of(tasks(), json!({}), "claude:a");
    let report = edit_by_form(
        &mut p,
        &t1(),
        &form(
            json!({"name": "One", "type": "feature", "priority": "P2", "labels": ["api", "ui"],
                     "dependencies": ["T-2"], "files": ["a.rs"]}),
        ),
    )
    .unwrap();
    assert!(report.changed.is_empty(), "{:?}", report.changed);
}

/// Each refusal writes nothing
#[test]
fn what_isnt_a_value_or_a_task_is_refused() {
    let cases = [
        (json!({"name": "  "}), "a task's name says something"),
        (json!({"type": "nope"}), "nope"),
        (json!({"priority": "P9"}), "P9"),
        (json!({"labels": ["has space"]}), "label"),
        (json!({"dependencies": ["T-9"]}), "T-9"),
        (json!({"dependencies": ["T-1"]}), "itself"),
        (json!({"related": ["T-9"]}), "T-9"),
        (json!({"files": ["../out"]}), ".."),
    ];
    for (given, refusal) in cases {
        let mut p = project_of(tasks(), json!({}), "claude:a");
        let before = stored(&p, "T-1");
        let error = edit_by_form(&mut p, &t1(), &form(given.clone())).unwrap_err();
        assert!(error.to_string().contains(refusal), "{given}: {error}");
        assert_eq!(stored(&p, "T-1"), before, "{given}");
    }
    let mut p = project_of(tasks(), json!({}), "claude:a");
    assert!(
        edit_by_form(
            &mut p,
            &TaskId::parse("T-9").unwrap(),
            &form(json!({"name": "x"}))
        )
        .is_err()
    );
}

#[test]
fn a_form_takes_only_its_fields() {
    for given in [
        json!({"status": "done"}),
        json!({"sprint": "S1"}),
        json!({"name": 3}),
    ] {
        assert!(
            serde_json::from_value::<EditForm>(given.clone()).is_err(),
            "{given}"
        );
    }
}

/// The inbox's items: a person edits one while it is open; an agent never, and no one once it is decided; a type it
/// hasn't is refused, an unchanged one isn't sent on
#[test]
fn an_inbox_item_is_a_persons_to_edit_while_open() {
    let items = json!([
        {"id": "IN-1", "name": "Open", "status": "created"},
        {"id": "IN-2", "name": "Done with", "status": "discarded"}
    ]);
    let inbox = json!({"collection": "inbox"});
    let item = |id: &str| TaskId::parse(id).unwrap();
    let mut agent = project_of(items.clone(), inbox.clone(), "claude:a");
    assert_eq!(
        edit_by_form(&mut agent, &item("IN-1"), &form(json!({"name": "x"})))
            .unwrap_err()
            .to_string(),
        "only a person may edit a task in the inbox"
    );
    let mut person = project_of(items, inbox, "Hakan");
    assert_eq!(
        edit_by_form(&mut person, &item("IN-2"), &form(json!({"name": "x"})))
            .unwrap_err()
            .to_string(),
        "a task of the inbox is edited only while it is open"
    );
    assert!(
        edit_by_form(&mut person, &item("IN-1"), &form(json!({"priority": "P1"})))
            .unwrap_err()
            .to_string()
            .contains("no types or priorities")
    );
    let report = edit_by_form(
        &mut person,
        &item("IN-1"),
        &form(json!({"name": "Open, renamed", "description": "More"})),
    )
    .unwrap();
    assert_eq!(report.changed, ["name", "description"]);
    assert_eq!(stored(&person, "IN-1")["updated_by"], json!("Hakan"));
}
