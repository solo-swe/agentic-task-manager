//! A task drafted and edited: the fields written where the task file has them, a change told from no change, and
//! each field named as the task file names it.

use serde_json::{Value, json};

use std::time::Duration;

use super::{ListField, TextField};
use crate::{Instant, ReleaseId, SprintId, Task};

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

fn sprint(name: &str) -> SprintId {
    SprintId::parse(name).unwrap()
}

fn release(id: &str) -> ReleaseId {
    ReleaseId::parse(id).unwrap()
}

#[test]
fn a_draft_gets_its_id_first_and_its_number_and_creation_after() {
    let mut task = Task::draft("Add the thing");
    assert_eq!(
        stored(&task),
        r#"{"name":"Add the thing"}"#,
        "no ID yet: none written"
    );
    task.mark_created(at(AT), Some(&crate::Actor::named("alice")));
    task.set_id("u1");
    task.set_number(7);
    assert_eq!(
        stored(&task),
        format!(
            r#"{{"id":"u1","name":"Add the thing","created_at":"{AT}","updated_at":"{AT}","created_by":"alice","updated_by":"alice","number":7}}"#
        ),
        "the ID first, where the draft keeps its place"
    );
    for no_one in [None, Some(crate::Actor::named(""))] {
        let mut unnamed = Task::draft("x");
        unnamed.mark_created(at(AT), no_one.as_ref());
        assert_eq!(
            json!(unnamed),
            json!({"name": "x", "created_at": AT, "updated_at": AT})
        );
    }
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
    // One of the wrong type: set over it, or unset, it goes
    let mut odd = serde_json::from_value::<Task>(json!({"priority": 1, "with": []})).unwrap();
    assert!(odd.set(TextField::Priority, "P1"));
    assert!(odd.unset(TextField::With), "it had one, of the wrong type");
    assert_eq!(json!(odd), json!({"priority": "P1"}));
}

#[test]
fn each_text_field_is_stored_under_its_name() {
    let mut task = Task::new();
    for (field, name) in [
        (TextField::Name, "name"),
        (TextField::Description, "description"),
        (TextField::Type, "type"),
        (TextField::Priority, "priority"),
        (TextField::ReviewMode, "review"),
        (TextField::With, "with"),
    ] {
        assert_eq!(field.name(), name);
        task.set(field, "v");
        assert_eq!(json!(task)[name], json!("v"), "{name}");
    }
}

#[test]
fn a_release_is_set_unset_and_renamed() {
    let mut task =
        serde_json::from_value::<Task>(json!({"id": "T-1", "release": "bad id!"})).unwrap();
    assert_eq!(task.release(), None);
    assert!(task.set_release(&release("1.0")));
    assert!(!task.set_release(&release("1.0")));
    assert_eq!(json!(task), json!({"id": "T-1", "release": "1.0"}));
    assert!(task.rename_release(&release("1.0"), &release("2.0")));
    assert!(
        !task.rename_release(&release("1.0"), &release("3.0")),
        "it isn't 1.0 any more"
    );
    assert_eq!(task.release(), Some(&release("2.0")));
    assert!(task.unset_release() && !task.unset_release());
    assert_eq!(json!(task), json!({"id": "T-1"}));
    let mut odd = serde_json::from_value::<Task>(json!({"release": 3})).unwrap();
    assert!(odd.unset_release(), "it had one, of the wrong type");
    assert_eq!(json!(odd), json!({}));
}

#[test]
fn what_the_project_renamed_is_renamed_on_the_tasks_that_name_it() {
    let mut task = serde_json::from_value::<Task>(json!({
        "status": "todo", "type": "bug", "labels": ["ux", "api", "web"], "components": ["cli"],
        "sprint": "Alpha", "sprint_history": [{"sprint": "alpha", "from": AT}, {"sprint": "Beta"}, 3]
    }))
    .unwrap();
    assert!(task.rename(TextField::Type, "bug", "defect"));
    assert!(
        !task.rename(TextField::Type, "bug", "fault"),
        "it isn't bug any more"
    );
    assert!(!task.rename(TextField::Priority, "P1", "P0"), "it has none");
    let status = |id: &str| crate::StatusId::parse(id).unwrap();
    assert!(
        task.rename_status("todo", &status("open")) && !task.rename_status("todo", &status("x"))
    );
    assert!(task.rename_in(ListField::Labels, "ux", "design"));
    assert!(
        task.rename_in(ListField::Labels, "api", "web"),
        "it had both: one is kept"
    );
    assert!(!task.rename_in(ListField::Labels, "none", "x"));
    assert!(!task.rename_in(ListField::Files, "a", "b"), "no such list");
    assert!(task.rename_sprint("ALPHA", &sprint("Gamma")));
    assert!(!task.rename_sprint("Alpha", &sprint("Delta")));
    assert_eq!(
        json!(task),
        json!({
            "status": "open", "type": "defect", "labels": ["design", "web"], "components": ["cli"],
            "sprint": "Gamma", "sprint_history": [{"sprint": "Gamma", "from": AT}, {"sprint": "Beta"}]
        }),
        "a history entry that isn't one goes once the history changes"
    );
    let mut past =
        serde_json::from_value::<Task>(json!({"sprint_history": [{"sprint": "Alpha"}]})).unwrap();
    assert!(
        past.rename_sprint("alpha", &sprint("Gamma")),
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
        // an entry that isn't a text goes with the change
        (json!(["x", "old", 3]), json!(["x", "new"])),
    ] {
        let mut task = serde_json::from_value::<Task>(json!({"labels": before})).unwrap();
        assert!(task.rename_in(ListField::Labels, "old", "new"), "{before}");
        assert_eq!(json!(task)["labels"], after, "{before}");
    }
    let mut text = serde_json::from_value::<Task>(json!({"labels": "old"})).unwrap();
    assert!(
        !text.rename_in(ListField::Labels, "old", "new"),
        "a text is no list"
    );
    assert_eq!(json!(text)["labels"], json!("old"), "kept as it was");
}

#[test]
fn a_list_field_is_read_set_whole_and_dropped_when_empty() {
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
        assert_eq!(task.list(field), [] as [String; 0]);
        task.set_list(field, vec!["a".into()]);
        assert_eq!(task.list(field), ["a"], "{name}");
        assert_eq!(json!(task)[name], json!(["a"]), "{name}");
    }
    task.set_list(ListField::Related, Vec::new());
    assert_eq!(
        json!(task)["related"],
        json!([]),
        "set empty: written empty"
    );
    task.drop_empty_list(ListField::Related);
    task.drop_empty_list(ListField::Files);
    let value = json!(task);
    assert_eq!(value.get("related"), None, "an empty list goes");
    assert_eq!(value["files"], json!(["a"]), "one with entries stays");
    let odd = serde_json::from_value::<Task>(json!({"labels": "ux"})).unwrap();
    assert!(odd.list(ListField::Labels).is_empty(), "a text is no list");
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
    let cases: [ListEditCase; 9] = [
        (json!(["a", "b"]), &["c"], &[], Some(json!(["a", "b", "c"]))),
        (json!(["a", "b"]), &["b"], &[], None),
        (json!(["a", "b"]), &[], &["a"], Some(json!(["b"]))),
        (json!(["a", "b"]), &[], &["z"], None),
        (json!(["a", "b"]), &["a"], &["a"], Some(json!(["b"]))),
        // a list emptied is written empty: whether it goes is the caller's
        (json!(["a"]), &[], &["a"], Some(json!([]))),
        // an entry that isn't a text is no entry: it goes once the list changes
        (json!([1, "a"]), &["b"], &["a"], Some(json!(["b"]))),
        // a field that isn't a list is read as an empty one, and replaced once it changes
        (json!("ab"), &[], &["a"], None),
        (json!(5), &["a"], &[], Some(json!(["a"]))),
    ];
    for (before, add, remove, after) in cases {
        let mut task = serde_json::from_value::<Task>(json!({"labels": before})).unwrap();
        let changed = task.edit_list(ListField::Labels, &texts(add), &texts(remove));
        assert_eq!(changed, after.is_some(), "{before} +{add:?} -{remove:?}");
        assert_eq!(
            json!(task)["labels"],
            after.unwrap_or(before.clone()),
            "{before} +{add:?} -{remove:?}"
        );
    }
    let mut none = serde_json::from_value::<Task>(json!({})).unwrap();
    assert!(!none.edit_list(ListField::Files, &[], &texts(&["a"])));
    assert_eq!(json!(none).get("files"), None, "nothing written");
    assert!(none.edit_list(ListField::Files, &texts(&["a"]), &[]));
    assert_eq!(json!(none)["files"], json!(["a"]));
}

#[test]
fn an_entry_is_added_once_and_a_field_that_isnt_a_list_becomes_one() {
    let mut task =
        serde_json::from_value::<Task>(json!({"components": ["api"], "labels": "ux"})).unwrap();
    assert!(task.add_to(ListField::Components, "ui"));
    assert!(!task.add_to(ListField::Components, "api"));
    assert_eq!(json!(task)["components"], json!(["api", "ui"]));
    assert!(task.add_to(ListField::Labels, "a"));
    assert_eq!(json!(task)["labels"], json!(["a"]));
    assert!(task.add_to(ListField::Related, "T-1"));
    assert_eq!(json!(task)["related"], json!(["T-1"]));
}

#[test]
fn an_entry_removed_goes_everywhere_and_takes_the_emptied_field_with_it() {
    let mut task = serde_json::from_value::<Task>(
        json!({"labels": ["a", "b", "a"], "files": ["x"], "related": "T-1"}),
    )
    .unwrap();
    assert!(task.remove_from(ListField::Labels, "a"));
    assert_eq!(json!(task)["labels"], json!(["b"]));
    assert!(!task.remove_from(ListField::Labels, "z"));
    assert!(task.remove_from(ListField::Files, "x"));
    assert_eq!(json!(task).get("files"), None, "emptied: gone");
    assert!(!task.remove_from(ListField::Related, "T-1"), "not a list");
    assert_eq!(json!(task)["related"], json!("T-1"), "kept as it was");
    assert!(!task.remove_from(ListField::UseCases, "u"), "not there");
}

#[test]
fn a_sprint_change_ends_the_open_history_entry_and_starts_the_next() {
    let mut task = serde_json::from_value::<Task>(json!({"id": "T-1"})).unwrap();
    // In the backlog already: nothing
    assert!(!task.set_sprint(None, hour(0)));
    assert_eq!(json!(task), json!({"id": "T-1"}));
    assert!(task.set_sprint(Some(&sprint("S1")), hour(1)));
    assert_eq!(
        stored(&task),
        format!(
            r#"{{"id":"T-1","sprint_history":[{{"sprint":"S1","from":"{}"}}],"sprint":"S1"}}"#,
            hour(1)
        ),
        "its history first, then the sprint, as the task file has them"
    );
    // In it already: nothing
    assert!(!task.set_sprint(Some(&sprint("S1")), hour(2)));
    assert!(task.set_sprint(Some(&sprint("S2")), hour(3)));
    assert_eq!(
        json!(task),
        json!({"id": "T-1", "sprint": "S2", "sprint_history": [
            {"sprint": "S1", "from": hour(1), "to": hour(3)},
            {"sprint": "S2", "from": hour(3)}
        ]})
    );
    // Back to the backlog: the sprint goes, its entry ends
    assert!(task.set_sprint(None, hour(4)));
    assert_eq!(
        json!(task),
        json!({"id": "T-1", "sprint_history": [
            {"sprint": "S1", "from": hour(1), "to": hour(3)},
            {"sprint": "S2", "from": hour(3), "to": hour(4)}
        ]})
    );
}

#[test]
fn a_sprint_set_on_a_damaged_one_starts_clean() {
    // A history that isn't a list starts again
    let mut broken = serde_json::from_value::<Task>(json!({"sprint_history": "x"})).unwrap();
    assert!(broken.set_sprint(Some(&sprint("S1")), at(AT)));
    assert_eq!(
        json!(broken),
        json!({"sprint_history": [{"sprint": "S1", "from": AT}], "sprint": "S1"})
    );
    // A sprint that isn't a sprint's ID (null too), to the backlog: gone, and no empty history left
    for odd in [json!(3), json!(null), json!("no $ sprint")] {
        let mut task = serde_json::from_value::<Task>(json!({"sprint": odd})).unwrap();
        assert!(task.set_sprint(None, at(AT)), "{odd}");
        assert_eq!(json!(task), json!({}), "{odd}");
    }
    // An entry whose end isn't a time is ended already
    let mut ended =
        serde_json::from_value::<Task>(json!({"sprint_history": [{"sprint": "S0", "to": 1}]}))
            .unwrap();
    assert!(ended.set_sprint(Some(&sprint("S1")), at(AT)));
    assert_eq!(
        json!(ended)["sprint_history"][0],
        json!({"sprint": "S0", "to": 1})
    );
}

#[test]
fn a_served_key_goes_right_after_the_id() {
    let mut task =
        serde_json::from_value::<Task>(json!({"id": "u1", "name": "N", "key": "OLD-1"})).unwrap();
    task.set_key("ATM-1".into());
    assert_eq!(stored(&task), r#"{"id":"u1","key":"ATM-1","name":"N"}"#);
    let mut no_id = serde_json::from_value::<Task>(json!({"name": "N"})).unwrap();
    no_id.set_key("ATM-1".into());
    assert_eq!(stored(&no_id), r#"{"name":"N"}"#, "no ID: no key");
}
