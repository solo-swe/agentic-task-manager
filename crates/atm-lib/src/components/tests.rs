//! The components listed with their tasks, and a component defined: its fields, what it takes over, what is refused.
//! What it takes over in detail is `moving`'s; editing and renaming theirs.

use serde_json::json;

use super::test_support::{document, project};
use super::{ComponentDetails, ComponentMove, add_component, list_components};

fn no_paths() -> Vec<String> {
    Vec::new()
}

/// A component is served as its entry, its paths said after its fields only where the entry has none
#[test]
fn a_component_is_served_as_its_entry_with_its_paths_said_once() {
    let served = |entry: &str| {
        let component = serde_json::from_str(entry).unwrap();
        serde_json::to_string(&ComponentDetails::of(component)).unwrap()
    };
    for (entry, text) in [
        (
            r#"{"id":"ui","label":"UI"}"#,
            r#"{"id":"ui","label":"UI","paths":[]}"#,
        ),
        (
            r#"{"paths":["a/**"],"id":"ui"}"#,
            r#"{"paths":["a/**"],"id":"ui"}"#,
        ),
        (r#"{"id":"ui","paths":5}"#, r#"{"id":"ui","paths":5}"#),
    ] {
        assert_eq!(served(entry), text, "{entry}");
    }
}

#[test]
fn the_components_are_listed_in_order_with_their_tasks_in_both_files() {
    let meta = json!({"components": [
        {"id": "ui", "paths": ["ui/**"]}, {"id": "cli", "paths": []}, {"id": "docs"}
    ]});
    let p = project(
        &json!([{"id": "T-1", "components": ["ui"]}, {"id": "T-2", "components": ["ui", "cli"]}, {"id": "T-3"}]),
        &json!([{"id": "T-0", "components": ["ui"]}]),
        &meta,
    );
    let listed = list_components(&p).unwrap();
    let counts: Vec<(&str, usize)> = listed
        .iter()
        .map(|c| (c.component.component().id().as_str(), c.tasks))
        .collect();
    assert_eq!(counts, [("ui", 3), ("cli", 1), ("docs", 0)]);
    // Served as the component with its count beside its fields, its paths said where its entry has none
    assert_eq!(
        serde_json::to_value(&listed).unwrap(),
        json!([
            {"id": "ui", "paths": ["ui/**"], "tasks": 3},
            {"id": "cli", "paths": [], "tasks": 1},
            {"id": "docs", "paths": [], "tasks": 0},
        ])
    );
    let none = list_components(&project(&json!([]), &json!([]), &json!({}))).unwrap();
    assert_eq!(none, []);
}

#[test]
fn a_component_is_defined_with_its_name_globs_and_review_mode() {
    let mut p = project(&json!([]), &json!([]), &json!({}));
    let (component, moved) = add_component(
        &mut p,
        "ui",
        Some("Dashboard"),
        &["dashboard/**".into()],
        Some("async"),
        None,
        false,
    )
    .unwrap();
    assert_eq!(
        json!(component),
        json!({"id": "ui", "label": "Dashboard", "paths": ["dashboard/**"], "review": "async"})
    );
    assert_eq!(moved, ComponentMove::default());
    assert_eq!(document(&p)["meta"]["components"], json!([component]));
    // Only an ID: no name or review mode, and no globs
    let (bare, _) =
        add_component(&mut p, "cli", Some(""), &no_paths(), Some(""), None, false).unwrap();
    assert_eq!(json!(bare), json!({"id": "cli", "paths": []}));
    assert_eq!(document(&p)["meta"]["components"][1], json!(bare));
}

#[test]
fn a_component_from_a_label_is_named_by_the_labels_text_unless_given_a_name() {
    let meta = json!({"labels": [{"id": "ui", "label": "Dashboard"}, "cli"]});
    let tasks = json!([{"id": "T-1", "labels": ["ui"]}, {"id": "T-2", "labels": ["cli"]}]);
    let mut p = project(&tasks, &json!([]), &meta);
    let (named, _) =
        add_component(&mut p, "ui", None, &no_paths(), None, Some("ui"), false).unwrap();
    assert_eq!(named.label(), Some("Dashboard"));
    // A label without a text names nothing; a name given wins
    let (plain, _) =
        add_component(&mut p, "cli", None, &no_paths(), None, Some("cli"), false).unwrap();
    assert_eq!(plain.label(), None);
    let mut p = project(&tasks, &json!([]), &meta);
    let (given, _) = add_component(
        &mut p,
        "web",
        Some("Web"),
        &no_paths(),
        None,
        Some("ui"),
        false,
    )
    .unwrap();
    assert_eq!(given.label(), Some("Web"));
}

#[test]
fn an_id_that_isnt_one_or_a_component_already_there_is_refused() {
    let mut p = project(
        &json!([]),
        &json!([]),
        &json!({"components": [{"id": "ui", "paths": []}]}),
    );
    for bad in ["", "a b", "x/y", &"x".repeat(65)] {
        assert_eq!(
            add_component(&mut p, bad, None, &no_paths(), None, None, false)
                .unwrap_err()
                .to_string(),
            format!("'{bad}': a component ID is letters, digits, '.', '-' and '_' (at most 64)")
        );
    }
    assert_eq!(
        add_component(&mut p, "ui", None, &no_paths(), None, None, false)
            .unwrap_err()
            .to_string(),
        "there is already a component 'ui' (atm component edit changes it)"
    );
}

#[test]
fn an_empty_glob_an_unknown_review_mode_or_assign_without_globs_is_refused() {
    let mut p = project(&json!([]), &json!([]), &json!({}));
    let refused = |p: &mut _, paths: &[String], review, assign| {
        add_component(p, "ui", None, paths, review, None, assign)
            .unwrap_err()
            .to_string()
    };
    assert_eq!(
        refused(&mut p, &["a/**".into(), String::new()], None, false),
        "--path needs a glob, e.g. 'dashboard/**'"
    );
    assert_eq!(
        refused(&mut p, &no_paths(), Some("later"), false),
        "--review 'later': use one of blocker, async, batch, none"
    );
    assert_eq!(
        refused(&mut p, &no_paths(), None, true),
        "--assign gives the component to the tasks its globs match: it needs --path"
    );
    // Nothing was written
    assert_eq!(document(&p)["meta"].get("components"), None);
}

#[test]
fn a_label_no_task_has_refuses_the_whole_definition() {
    let mut p = project(
        &json!([{"id": "T-1", "labels": ["ui"]}]),
        &json!([]),
        &json!({}),
    );
    assert_eq!(
        add_component(&mut p, "ui", None, &no_paths(), None, Some("typo"), false)
            .unwrap_err()
            .to_string(),
        "no task has the label 'typo'"
    );
    assert_eq!(document(&p)["meta"].get("components"), None);
}

#[test]
fn every_review_mode_is_taken() {
    for mode in ["blocker", "async", "batch", "none"] {
        let mut p = project(&json!([]), &json!([]), &json!({}));
        let (component, _) =
            add_component(&mut p, "ui", None, &no_paths(), Some(mode), None, false).unwrap();
        assert_eq!(component.review(), Some(mode));
    }
}
