//! A task drafted and edited: the fields written where the task file has them, a change told from no change, and
//! each field named as the task file names it.

use serde_json::{Value, json};

use super::{ListField, TextField};
use crate::Task;

const AT: &str = "2026-05-01T08:00:00Z";

fn stored(task: &Task) -> String {
    serde_json::to_string(task).unwrap()
}

#[test]
fn a_draft_gets_its_id_first_and_its_number_and_creation_after() {
    let mut task = Task::draft("Add the thing");
    assert_eq!(stored(&task), r#"{"id":null,"name":"Add the thing"}"#);
    task.mark_created(AT, Some("alice"));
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
    unnamed.mark_created(AT, None);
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
