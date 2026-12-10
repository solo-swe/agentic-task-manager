//! A task drafted and edited: the fields written where the task file has them, a change told from no change, and
//! each field named as the task file names it.

use serde_json::{Value, json};

use std::time::Duration;

use super::{ListField, TextField};
use crate::{Instant, Task};

const AT: &str = "2026-05-01T08:00:00Z";

fn at(text: &str) -> Instant {
    Instant::parse(text).unwrap()
}

/// `n` hours after [`AT`].
fn hour(n: u64) -> Instant {
    at(AT) + Duration::from_secs(n * 3600)
}

fn stored(task: &Task) -> String {
    serde_json::to_string(task).unwrap()
}

#[test]
fn a_draft_gets_its_id_first_and_its_number_and_creation_after() {
    let mut task = Task::draft("Add the thing");
    assert_eq!(stored(&task), r#"{"id":null,"name":"Add the thing"}"#);
    task.mark_created(at(AT), Some("alice"));
    task.set_id("u1");
    task.set_number(7);
    assert_eq!(
        task.to_value(),
        json!({
            "id": "u1", "name": "Add the thing", "created_at": AT, "updated_at": AT, "created_by": "alice",
            "updated_by": "alice", "number": 7
        })
    );
    assert!(
        stored(&task).starts_with(r#"{"id":"u1","name""#),
        "the ID stays first"
    );
    let mut unnamed = Task::draft("x");
    unnamed.mark_created(at(AT), None);
    assert_eq!(
        unnamed.to_value(),
        json!({"id": null, "name": "x", "created_at": AT, "updated_at": AT})
    );
}

#[test]
fn a_text_field_set_says_whether_it_changed_and_one_unset_whether_it_was_there() {
    let mut task = Task::draft("a");
    assert!(task.set(TextField::Name, "b"));
    assert!(
        !task.set(TextField::Name, "b"),
        "the same value is no change"
    );
    assert!(task.set(TextField::Priority, "P1"));
    assert_eq!((task.name(), task.priority()), (Some("b"), Some("P1")));
    assert!(task.unset(TextField::Priority));
    assert!(!task.unset(TextField::Priority));
    assert_eq!(task.priority(), None);
}

#[test]
fn each_text_field_is_stored_under_its_name() {
    let mut task = Task::new();
    for (field, name) in [
        (TextField::Name, "name"),
        (TextField::Description, "description"),
        (TextField::Type, "type"),
        (TextField::Priority, "priority"),
        (TextField::Release, "release"),
        (TextField::ReviewMode, "review"),
        (TextField::With, "with"),
    ] {
        assert_eq!(field.name(), name);
        task.set(field, "v");
        assert_eq!(task.to_value()[name], json!("v"), "{name}");
    }
}

#[test]
fn what_the_project_renamed_is_renamed_on_the_tasks_that_name_it() {
    let mut task = Task::from_value(json!({
        "status": "todo", "release": "1.0", "labels": ["ux", "api", "web"], "components": ["cli"],
        "sprint": "Alpha", "sprint_history": [{"sprint": "alpha", "from": AT}, {"sprint": "Beta"}, 3]
    }))
    .unwrap();
    assert!(task.rename(TextField::Release, "1.0", "2.0"));
    assert!(
        !task.rename(TextField::Release, "1.0", "3.0"),
        "it isn't 1.0 any more"
    );
    assert!(!task.rename(TextField::Priority, "P1", "P0"), "it has none");
    assert!(task.rename_status("todo", "open") && !task.rename_status("todo", "x"));
    assert!(task.rename_in(ListField::Labels, "ux", "design"));
    assert!(
        task.rename_in(ListField::Labels, "api", "web"),
        "it had both: one is kept"
    );
    assert!(!task.rename_in(ListField::Labels, "none", "x"));
    assert!(!task.rename_in(ListField::Files, "a", "b"), "no such list");
    assert!(task.rename_sprint("ALPHA", "Gamma"));
    assert!(!task.rename_sprint("Alpha", "Delta"));
    assert_eq!(
        task.to_value(),
        json!({
            "status": "open", "release": "2.0", "labels": ["design", "web"], "components": ["cli"],
            "sprint": "Gamma", "sprint_history": [{"sprint": "Gamma", "from": AT}, {"sprint": "Beta"}, 3]
        })
    );
    let mut past = Task::from_value(json!({"sprint_history": [{"sprint": "Alpha"}]})).unwrap();
    assert!(
        past.rename_sprint("alpha", "Gamma"),
        "its history alone names it"
    );
}

#[test]
fn an_entry_renamed_to_one_the_task_has_keeps_the_first_of_the_two() {
    // (the list, what it is after renaming `old` to `new`)
    for (before, after) in [
        (json!(["old", "x", "new"]), json!(["new", "x"])),
        (json!(["new", "x", "old"]), json!(["new", "x"])),
        (json!(["old", "old"]), json!(["new"])),
        (json!(["x", "old", 3]), json!(["x", "new", 3])),
    ] {
        let mut task = Task::from_value(json!({"labels": before})).unwrap();
        assert!(task.rename_in(ListField::Labels, "old", "new"), "{before}");
        assert_eq!(task.to_value()["labels"], after, "{before}");
    }
    let mut text = Task::from_value(json!({"labels": "old"})).unwrap();
    assert!(
        !text.rename_in(ListField::Labels, "old", "new"),
        "a text is no list"
    );
}

#[test]
fn a_list_field_is_read_as_stored_set_whole_and_dropped_when_empty() {
    let mut task = Task::new();
    for (field, name) in [
        (ListField::Files, "files"),
        (ListField::Labels, "labels"),
        (ListField::Requirements, "requirements"),
        (ListField::UseCases, "use_cases"),
        (ListField::Components, "components"),
        (ListField::Related, "related"),
        (ListField::Dependencies, "dependencies"),
    ] {
        assert_eq!(field.name(), name);
        assert_eq!(task.stored_list(field), None);
        task.set_list(field, vec![json!("a")]);
        assert_eq!(task.stored_list(field), Some(&json!(["a"])), "{name}");
    }
    task.set_list(ListField::Related, Vec::new());
    task.drop_empty_list(ListField::Related);
    task.drop_empty_list(ListField::Files);
    let value = task.to_value();
    assert_eq!(value.get("related"), None, "an empty list goes");
    assert_eq!(value["files"], json!(["a"]), "one with entries stays");
    let odd = Task::from_value(json!({"labels": "ux"})).unwrap();
    assert_eq!(
        odd.stored_list(ListField::Labels),
        Some(&Value::String("ux".into()))
    );
}

fn texts(list: &[&str]) -> Vec<String> {
    list.iter().map(ToString::to_string).collect()
}

/// A list edit's case: the list stored, the entries added and removed, and the list after (none: unchanged, not
/// written).
type ListEditCase = (
    Value,
    &'static [&'static str],
    &'static [&'static str],
    Option<Value>,
);

#[test]
fn an_edited_list_loses_what_is_removed_and_gains_what_it_lacked_at_the_end() {
    let cases: [ListEditCase; 8] = [
        (json!(["a", "b"]), &["c"], &[], Some(json!(["a", "b", "c"]))),
        (json!(["a", "b"]), &["b"], &[], None),
        (json!(["a", "b"]), &[], &["a"], Some(json!(["b"]))),
        (json!(["a", "b"]), &[], &["z"], None),
        (json!(["a", "b"]), &["a"], &["a"], Some(json!(["b"]))),
        // a list emptied is written empty: whether it goes is the caller's
        (json!(["a"]), &[], &["a"], Some(json!([]))),
        // an entry that isn't a text stays
        (json!([1, "a"]), &["b"], &["a"], Some(json!([1, "b"]))),
        // read as Python reads it: a text is its characters
        (json!("ab"), &[], &["a"], Some(json!(["b"]))),
    ];
    for (before, add, remove, after) in cases {
        let mut task = Task::from_value(json!({"labels": before})).unwrap();
        let changed = task
            .edit_list(ListField::Labels, &texts(add), &texts(remove))
            .unwrap();
        assert_eq!(changed, after.is_some(), "{before} +{add:?} -{remove:?}");
        assert_eq!(
            task.to_value()["labels"],
            after.unwrap_or(before.clone()),
            "{before} +{add:?} -{remove:?}"
        );
    }
    let mut none = Task::from_value(json!({})).unwrap();
    assert!(
        !none
            .edit_list(ListField::Files, &[], &texts(&["a"]))
            .unwrap()
    );
    assert_eq!(none.to_value().get("files"), None, "nothing written");
    assert!(
        none.edit_list(ListField::Files, &texts(&["a"]), &[])
            .unwrap()
    );
    assert_eq!(none.to_value()["files"], json!(["a"]));
}

#[test]
fn a_list_that_is_a_number_cant_be_edited() {
    let mut task = Task::from_value(json!({"files": 5})).unwrap();
    assert_eq!(
        task.edit_list(ListField::Files, &texts(&["a"]), &[])
            .unwrap_err()
            .to_string(),
        "files 5: expected a list"
    );
    assert_eq!(task.to_value()["files"], json!(5), "left as it was");
}

#[test]
fn an_entry_is_added_once_and_a_field_that_isnt_a_list_becomes_one() {
    let mut task = Task::from_value(json!({"components": ["api"], "labels": "ux"})).unwrap();
    assert!(task.add_to(ListField::Components, "ui"));
    assert!(!task.add_to(ListField::Components, "api"));
    assert_eq!(task.to_value()["components"], json!(["api", "ui"]));
    assert!(task.add_to(ListField::Labels, "a"));
    assert_eq!(task.to_value()["labels"], json!(["a"]));
    assert!(task.add_to(ListField::Related, "T-1"));
    assert_eq!(task.to_value()["related"], json!(["T-1"]));
}

#[test]
fn an_entry_removed_goes_everywhere_and_takes_the_emptied_field_with_it() {
    let mut task =
        Task::from_value(json!({"labels": ["a", "b", "a"], "files": ["x"], "related": "T-1"}))
            .unwrap();
    assert!(task.remove_from(ListField::Labels, "a"));
    assert_eq!(task.to_value()["labels"], json!(["b"]));
    assert!(!task.remove_from(ListField::Labels, "z"));
    assert!(task.remove_from(ListField::Files, "x"));
    assert_eq!(task.to_value().get("files"), None, "emptied: gone");
    assert!(!task.remove_from(ListField::Related, "T-1"), "not a list");
    assert!(!task.remove_from(ListField::UseCases, "u"), "not there");
}

#[test]
fn a_sprint_change_ends_the_open_history_entry_and_starts_the_next() {
    let mut task = Task::from_value(json!({"id": "T-1"})).unwrap();
    // In the backlog already: nothing
    assert!(!task.set_sprint(None, hour(0)));
    assert_eq!(task.to_value(), json!({"id": "T-1"}));
    assert!(task.set_sprint(Some("S1"), hour(1)));
    // In it already: nothing
    assert!(!task.set_sprint(Some("S1"), hour(2)));
    assert!(task.set_sprint(Some("S2"), hour(3)));
    assert_eq!(
        task.to_value(),
        json!({"id": "T-1", "sprint": "S2", "sprint_history": [
            {"sprint": "S1", "from": hour(1), "to": hour(3)},
            {"sprint": "S2", "from": hour(3)}
        ]})
    );
    // Back to the backlog: the sprint goes, its entry ends
    assert!(task.set_sprint(None, hour(4)));
    assert_eq!(
        task.to_value(),
        json!({"id": "T-1", "sprint_history": [
            {"sprint": "S1", "from": hour(1), "to": hour(3)},
            {"sprint": "S2", "from": hour(3), "to": hour(4)}
        ]})
    );
}

#[test]
fn a_sprint_set_on_a_damaged_or_null_one_starts_clean() {
    // A null sprint is the backlog
    let mut null = Task::from_value(json!({"sprint": null})).unwrap();
    assert!(!null.set_sprint(None, at(AT)));
    // A history that isn't a list starts again
    let mut broken = Task::from_value(json!({"sprint_history": "x"})).unwrap();
    assert!(broken.set_sprint(Some("S1"), at(AT)));
    assert_eq!(
        broken.to_value(),
        json!({"sprint_history": [{"sprint": "S1", "from": AT}], "sprint": "S1"})
    );
    // A sprint that isn't text, to the backlog: gone, and no empty history left
    let mut odd = Task::from_value(json!({"sprint": 3})).unwrap();
    assert!(odd.set_sprint(None, at(AT)));
    assert_eq!(odd.to_value(), json!({}));
}
