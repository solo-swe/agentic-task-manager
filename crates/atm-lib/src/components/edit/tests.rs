//! A component edited: its name and review mode set or removed, globs added, what it takes over, what is refused.

use atm_common::FieldChange;
use serde_json::{Value, json};

use super::super::test_support::{document, project};
use super::{ComponentEdit, edit_component};
use crate::project::Project;

fn with_ui(tasks: &Value) -> Project {
    project(
        tasks,
        &json!([]),
        &json!({"components": [{"id": "ui", "label": "UI", "paths": ["ui/**"], "review": "async"}]}),
    )
}

fn globs(list: &[&str]) -> Vec<String> {
    list.iter().map(|g| (*g).to_owned()).collect()
}

/// A component's fields, none changed.
fn kept() -> ComponentEdit {
    ComponentEdit::default()
}

#[test]
fn a_name_and_review_mode_are_set_or_removed_and_only_changes_are_named() {
    let mut p = with_ui(&json!([]));
    let set = ComponentEdit {
        label: FieldChange::Set("Dashboard".into()),
        review: FieldChange::Set("blocker".into()),
    };
    let edited = edit_component(&mut p, "ui", &set, &[], None, false).unwrap();
    assert_eq!(edited.changed, ["label", "review"]);
    assert_eq!(
        json!(edited.component),
        json!({"id": "ui", "label": "Dashboard", "paths": ["ui/**"], "review": "blocker"})
    );
    assert_eq!(
        document(&p)["meta"]["components"][0],
        json!(edited.component)
    );
    // The same values again, or none given: nothing changed
    let same = edit_component(&mut p, "ui", &set, &[], None, false).unwrap();
    assert_eq!(same.changed, Vec::<String>::new());
    let none = edit_component(&mut p, "ui", &kept(), &[], None, false).unwrap();
    assert_eq!(none.changed, Vec::<String>::new());
    // Removed, once
    let remove = ComponentEdit {
        label: FieldChange::Remove,
        review: FieldChange::Remove,
    };
    let removed = edit_component(&mut p, "ui", &remove, &[], None, false).unwrap();
    assert_eq!(removed.changed, ["label", "review"]);
    assert_eq!(
        json!(removed.component),
        json!({"id": "ui", "paths": ["ui/**"]})
    );
    let again = edit_component(&mut p, "ui", &remove, &[], None, false).unwrap();
    assert_eq!(again.changed, Vec::<String>::new());
}

#[test]
fn globs_are_added_once_each() {
    let mut p = with_ui(&json!([]));
    let edited = edit_component(
        &mut p,
        "ui",
        &kept(),
        &globs(&["ui/**", "web/**", "web/**"]),
        None,
        false,
    )
    .unwrap();
    assert_eq!(edited.changed, ["paths"]);
    assert_eq!(
        edited.component.paths().collect::<Vec<_>>(),
        ["ui/**", "web/**"]
    );
    let known = edit_component(&mut p, "ui", &kept(), &globs(&["web/**"]), None, false).unwrap();
    assert_eq!(known.changed, Vec::<String>::new());
}

#[test]
fn assign_and_a_label_move_take_the_globs_added() {
    let mut p = with_ui(&json!([
        {"id": "T-1", "files": ["web/a.ts"]},
        {"id": "T-2", "labels": ["front"]}
    ]));
    let edited = edit_component(
        &mut p,
        "ui",
        &kept(),
        &globs(&["web/**"]),
        Some("front"),
        true,
    )
    .unwrap();
    assert_eq!(edited.moved.by_files, ["T-1"]);
    assert_eq!(edited.moved.from_label, ["T-2"]);
}

#[test]
fn an_unknown_component_is_refused_naming_the_components() {
    let mut p = with_ui(&json!([]));
    assert_eq!(
        edit_component(&mut p, "nope", &kept(), &[], None, false)
            .unwrap_err()
            .to_string(),
        "no component 'nope'; the components: ui"
    );
    let mut none = project(&json!([]), &json!([]), &json!({}));
    assert_eq!(
        edit_component(&mut none, "ui", &kept(), &[], None, false)
            .unwrap_err()
            .to_string(),
        "no component 'ui'; the components: none yet"
    );
}

#[test]
fn a_bad_glob_or_review_mode_assign_without_globs_or_an_unknown_label_is_refused_and_nothing_written()
 {
    let mut p = project(
        &json!([{"id": "T-1", "files": ["ui/a.ts"]}]),
        &json!([]),
        &json!({"components": [{"id": "ui", "paths": []}]}),
    );
    let refused =
        |p: &mut Project, add: &[String], review: FieldChange<String>, from_label, assign| {
            let edit = ComponentEdit {
                label: FieldChange::Set("New".into()),
                review,
            };
            edit_component(p, "ui", &edit, add, from_label, assign)
                .unwrap_err()
                .to_string()
        };
    assert_eq!(
        refused(&mut p, &[String::new()], FieldChange::Keep, None, false),
        "--path needs a glob, e.g. 'dashboard/**'"
    );
    assert_eq!(
        refused(&mut p, &[], FieldChange::Set("soon".into()), None, false),
        "--review 'soon': use one of blocker, async, batch, none"
    );
    assert_eq!(
        refused(&mut p, &[], FieldChange::Keep, None, true),
        "--assign gives ui to the tasks its globs match, and it has none: add --add-path"
    );
    assert_eq!(
        refused(&mut p, &[], FieldChange::Keep, Some("typo"), false),
        "no task has the label 'typo'"
    );
    assert_eq!(
        document(&p)["meta"]["components"][0],
        json!({"id": "ui", "paths": []})
    );
}
