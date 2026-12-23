//! A task drafted and edited: the fields written where the task file has them, a change told from no change, and
//! each field named as the task file names it.

use serde_json::{Value, json};

use std::time::Duration;

use crate::{
    Collaborator, ComponentId, Instant, Label, PriorityId, ProjectPath, ReleaseId, ReviewMode,
    SprintId, StatusId, Task, TaskId, TaskKey, TaskReference, TypeId,
};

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

fn label(text: &str) -> Label {
    Label::parse(text).unwrap()
}

fn labels(list: &[&str]) -> Vec<Label> {
    list.iter().map(|l| label(l)).collect()
}

fn component(id: &str) -> ComponentId {
    ComponentId::parse(id).unwrap()
}

fn path(text: &str) -> ProjectPath {
    ProjectPath::parse(text).unwrap()
}

fn reference(id: &str) -> TaskReference {
    TaskReference::parse(id).unwrap()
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
    task.set_id(&TaskId::parse("u1").unwrap());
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

/// An alias is added once, after those it has; a task with none gets its first
#[test]
fn an_alias_is_added_once() {
    let alias = |a: &str| crate::TaskAlias::parse(a).unwrap();
    let mut task: Task = serde_json::from_value(json!({"id": "T-1", "aliases": ["A-1"]})).unwrap();
    task.add_alias(alias("A-2"));
    task.add_alias(alias("A-2"));
    task.add_alias(alias("A-1"));
    assert_eq!(json!(task), json!({"id": "T-1", "aliases": ["A-1", "A-2"]}));
    let mut bare = Task::draft("x");
    bare.add_alias(alias("A-3"));
    assert_eq!(json!(bare), json!({"name": "x", "aliases": ["A-3"]}));
}

#[test]
fn a_field_set_says_whether_it_changed_and_one_unset_whether_it_was_there() {
    let p1 = PriorityId::parse("P1").unwrap();
    let mut task = Task::draft("a");
    assert!(task.set_name("b"));
    assert!(!task.set_name("b"), "the same value is no change");
    assert!(task.set_priority(&p1));
    assert!(!task.set_priority(&p1), "the same value is no change");
    assert_eq!((task.name(), task.priority()), (Some("b"), Some(&p1)));
    assert!(task.set_review_mode(ReviewMode::Async));
    assert!(task.unset_review_mode());
    assert!(!task.unset_review_mode());
    assert_eq!(task.review_mode(), None);
    assert!(task.set_with(Collaborator::User));
    assert!(task.unset_with());
    assert!(!task.unset_with());
    assert_eq!(task.with(), None);
    // One of the wrong type: set over it, or unset, it goes
    let mut odd = serde_json::from_value::<Task>(json!({"priority": 1, "with": []})).unwrap();
    assert!(odd.set_priority(&p1));
    assert!(odd.unset_with(), "it had one, of the wrong type");
    assert_eq!(json!(odd), json!({"priority": "P1"}));
}

/// A field's case: its name in the task file, how it is set, and the value written.
type FieldCase = (&'static str, fn(&mut Task), Value);

#[test]
fn each_field_is_stored_under_its_name() {
    let cases: [FieldCase; 6] = [
        ("name", |t| _ = t.set_name("v"), json!("v")),
        ("description", |t| _ = t.set_description("v"), json!("v")),
        (
            "type",
            |t| _ = t.set_type(&TypeId::parse("v").unwrap()),
            json!("v"),
        ),
        (
            "priority",
            |t| _ = t.set_priority(&PriorityId::parse("v").unwrap()),
            json!("v"),
        ),
        (
            "review",
            |t| _ = t.set_review_mode(ReviewMode::Batch),
            json!("batch"),
        ),
        (
            "with",
            |t| _ = t.set_with(Collaborator::User),
            json!("user"),
        ),
    ];
    let mut task = Task::new();
    for (name, set, value) in cases {
        set(&mut task);
        assert_eq!(json!(task)[name], value, "{name}");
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
    let type_id = |id: &str| TypeId::parse(id).unwrap();
    assert!(task.rename_type(&type_id("bug"), &type_id("defect")));
    assert!(
        !task.rename_type(&type_id("bug"), &type_id("fault")),
        "it isn't bug any more"
    );
    let priority = |id: &str| PriorityId::parse(id).unwrap();
    assert!(
        !task.rename_priority(&priority("P1"), &priority("P0")),
        "it has none"
    );
    let status = |id: &str| StatusId::parse(id).unwrap();
    assert!(
        task.rename_status(&status("todo"), &status("open"))
            && !task.rename_status(&status("todo"), &status("x"))
    );
    assert!(task.rename_label(&label("ux"), &label("design")));
    assert!(
        task.rename_label(&label("api"), &label("web")),
        "it had both: one is kept"
    );
    assert!(!task.rename_label(&label("none"), &label("x")));
    assert!(task.rename_component(&component("cli"), &component("tui")));
    assert!(
        !Task::new().rename_component(&component("cli"), &component("tui")),
        "no such list"
    );
    assert!(task.rename_sprint(&sprint("ALPHA"), &sprint("Gamma")));
    assert!(!task.rename_sprint(&sprint("Alpha"), &sprint("Delta")));
    assert_eq!(
        json!(task),
        json!({
            "status": "open", "type": "defect", "labels": ["design", "web"], "components": ["tui"],
            "sprint": "Gamma", "sprint_history": [{"sprint": "Gamma", "from": AT}, {"sprint": "Beta"}]
        }),
        "a history entry that isn't one goes once the history changes"
    );
    let mut past =
        serde_json::from_value::<Task>(json!({"sprint_history": [{"sprint": "Alpha"}]})).unwrap();
    assert!(
        past.rename_sprint(&sprint("alpha"), &sprint("Gamma")),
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
        // an entry that isn't a label (not a text, or not one) goes with the change
        (json!(["x", "old", 3, "UI"]), json!(["x", "new"])),
    ] {
        let mut task = serde_json::from_value::<Task>(json!({"labels": before})).unwrap();
        assert!(task.rename_label(&label("old"), &label("new")), "{before}");
        assert_eq!(json!(task)["labels"], after, "{before}");
    }
    let mut text = serde_json::from_value::<Task>(json!({"labels": "old"})).unwrap();
    assert!(
        !text.rename_label(&label("old"), &label("new")),
        "a text is no list"
    );
    assert_eq!(json!(text)["labels"], json!("old"), "kept as it was");
}

/// A list field's case: its name in the task file, how it is set to `["a"]`, and how it is read as texts.
type ListCase = (&'static str, fn(&mut Task), fn(&Task) -> Vec<String>);

#[test]
fn a_list_field_is_read_and_set_whole() {
    let cases: [ListCase; 7] = [
        (
            "files",
            |t| t.set_files(vec![path("a")]),
            |t| t.listed_files().map(ToString::to_string).collect(),
        ),
        (
            "labels",
            |t| t.set_labels(labels(&["a"])),
            |t| t.labels().map(ToString::to_string).collect(),
        ),
        (
            "requirements",
            |t| t.set_requirements(vec!["a".into()]),
            |t| t.requirements().map(ToString::to_string).collect(),
        ),
        (
            "use_cases",
            |t| t.set_use_cases(vec!["a".into()]),
            |t| t.use_cases().map(ToString::to_string).collect(),
        ),
        (
            "components",
            |t| t.set_components(vec![component("a")]),
            |t| t.components().map(ToString::to_string).collect(),
        ),
        (
            "related",
            |t| t.set_related(vec![reference("a")]),
            |t| t.related().map(ToString::to_string).collect(),
        ),
        (
            "dependencies",
            |t| t.set_dependencies(vec![reference("a")]),
            |t| t.dependencies().map(ToString::to_string).collect(),
        ),
    ];
    let mut task = Task::new();
    for (name, set, read) in cases {
        assert!(read(&task).is_empty(), "{name}");
        set(&mut task);
        assert_eq!(read(&task), ["a"], "{name}");
        assert_eq!(json!(task)[name], json!(["a"]), "{name}");
    }
    let odd = serde_json::from_value::<Task>(json!({"labels": "ux"})).unwrap();
    assert_eq!(odd.labels().count(), 0, "a text is no list");
}

#[test]
fn an_empty_list_set_is_written_and_dropped_only_when_asked() {
    let mut task = Task::new();
    task.set_related(Vec::new());
    task.set_components(Vec::new());
    assert_eq!(
        json!(task),
        json!({"related": [], "components": []}),
        "set empty: written empty"
    );
    task.drop_empty_related();
    task.drop_empty_components();
    assert_eq!(json!(task), json!({}), "an empty list goes");
    task.set_related(vec![reference("T-1")]);
    task.set_components(vec![component("cli")]);
    task.drop_empty_related();
    task.drop_empty_components();
    assert_eq!(
        json!(task),
        json!({"related": ["T-1"], "components": ["cli"]}),
        "one with entries stays"
    );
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
        // an entry that isn't a label is no entry: it goes once the list changes
        (json!([1, "a", "UI"]), &["b"], &["a"], Some(json!(["b"]))),
        // a field that isn't a list is read as an empty one, and replaced once it changes
        (json!("ab"), &[], &["a"], None),
        (json!(5), &["a"], &[], Some(json!(["a"]))),
    ];
    for (before, add, remove, after) in cases {
        let mut task = serde_json::from_value::<Task>(json!({"labels": before})).unwrap();
        let changed = task.edit_labels(&labels(add), &labels(remove));
        assert_eq!(changed, after.is_some(), "{before} +{add:?} -{remove:?}");
        assert_eq!(
            json!(task)["labels"],
            after.unwrap_or(before.clone()),
            "{before} +{add:?} -{remove:?}"
        );
    }
    let mut none = serde_json::from_value::<Task>(json!({})).unwrap();
    assert!(!none.edit_files(&[], &[path("a")]));
    assert_eq!(json!(none).get("files"), None, "nothing written");
    assert!(none.edit_files(&[path("a")], &[]));
    assert_eq!(json!(none)["files"], json!(["a"]));
}

#[test]
fn each_list_edit_changes_its_own_field() {
    let mut task = Task::new();
    let text = |t: &str| vec![t.to_string()];
    assert!(task.edit_files(&[path("f")], &[]));
    assert!(task.edit_labels(&labels(&["l"]), &[]));
    assert!(task.edit_requirements(&text("r"), &[]));
    assert!(task.edit_use_cases(&text("u"), &[]));
    assert!(task.edit_components(&[component("c")], &[]));
    assert!(task.edit_related(&[reference("T-1")], &[]));
    assert!(task.edit_dependencies(&[reference("T-2")], &[]));
    assert_eq!(
        json!(task),
        json!({
            "files": ["f"], "labels": ["l"], "requirements": ["r"], "use_cases": ["u"],
            "components": ["c"], "related": ["T-1"], "dependencies": ["T-2"]
        })
    );
}

#[test]
fn a_component_is_added_once_and_a_field_that_isnt_a_list_becomes_one() {
    let mut task = serde_json::from_value::<Task>(json!({"components": ["api"]})).unwrap();
    assert!(task.add_component(&component("ui")));
    assert!(!task.add_component(&component("api")));
    assert_eq!(json!(task)["components"], json!(["api", "ui"]));
    let mut text = serde_json::from_value::<Task>(json!({"components": "ui"})).unwrap();
    assert!(text.add_component(&component("a")));
    assert_eq!(json!(text)["components"], json!(["a"]));
}

#[test]
fn a_label_removed_goes_everywhere_and_takes_the_emptied_field_with_it() {
    let mut task =
        serde_json::from_value::<Task>(json!({"labels": ["a", "b", "a"], "name": "N"})).unwrap();
    assert!(task.remove_label(&label("a")));
    assert_eq!(json!(task)["labels"], json!(["b"]));
    assert!(!task.remove_label(&label("z")));
    assert!(task.remove_label(&label("b")));
    assert_eq!(json!(task), json!({"name": "N"}), "emptied: gone");
    let mut text = serde_json::from_value::<Task>(json!({"labels": "a"})).unwrap();
    assert!(!text.remove_label(&label("a")), "not a list");
    assert_eq!(json!(text)["labels"], json!("a"), "kept as it was");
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
    let key = || TaskKey::parse("ATM-1").unwrap();
    let mut task =
        serde_json::from_value::<Task>(json!({"id": "u1", "name": "N", "key": "OLD-1"})).unwrap();
    task.set_key(key());
    assert_eq!(stored(&task), r#"{"id":"u1","key":"ATM-1","name":"N"}"#);
    let mut no_id = serde_json::from_value::<Task>(json!({"name": "N"})).unwrap();
    no_id.set_key(key());
    assert_eq!(stored(&no_id), r#"{"name":"N"}"#, "no ID: no key");
}
