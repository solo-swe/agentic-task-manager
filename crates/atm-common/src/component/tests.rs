//! A checked component read by what it is: its globs (none when the file gave none), the files they hold, and each
//! field absent when the component doesn't have it; and changed by what a person sets on it, each change saying
//! whether it was one.

use serde_json::{Value, json};

use super::Component;
use crate::ReviewMode;
use crate::ids::{ComponentId, ProjectPath};

fn id(text: &str) -> ComponentId {
    ComponentId::parse(text).unwrap()
}

fn path(text: &str) -> ProjectPath {
    ProjectPath::parse(text).unwrap()
}

fn component(stored: Value) -> Component {
    serde_json::from_value(stored).unwrap()
}

/// The component as the task file keeps it.
fn entry(component: &Component) -> String {
    serde_json::to_string(component).unwrap()
}

#[test]
fn a_component_without_paths_has_none_and_its_entry_lists_none() {
    let plain = component(json!({"id": "cli"}));
    assert_eq!(plain.paths().count(), 0);
    assert!(!plain.holds(&path("crates/atm-cli/src/main.rs")));
    assert_eq!(entry(&plain), r#"{"id":"cli"}"#);
    assert!(!plain.stores_paths());
}

#[test]
fn a_component_stores_its_paths_when_its_file_lists_them_or_it_was_given_some() {
    for stored in [
        json!({"id": "cli", "paths": []}),
        json!({"id": "cli", "paths": ["a/**"]}),
    ] {
        assert!(component(stored.clone()).stores_paths(), "{stored}");
    }
    // Paths that aren't a list read as none
    assert!(!component(json!({"id": "cli", "paths": 5})).stores_paths());
    let mut given = component(json!({"id": "cli"}));
    given.add_path("a/**");
    assert!(given.stores_paths());
    assert!(Component::new(id("ui"), None, &[]).stores_paths());
}

#[test]
fn a_component_holds_the_files_one_of_its_globs_matches() {
    let ui = component(json!({"id": "ui", "paths": ["dashboard/**", "*.svelte"]}));
    assert_eq!(ui.paths().collect::<Vec<_>>(), ["dashboard/**", "*.svelte"]);
    for (file, held) in [
        ("dashboard/src/app.ts", true),
        ("lib/Card.svelte", true),
        ("crates/atm-cli/src/main.rs", false),
        ("dashboard", false),
    ] {
        assert_eq!(ui.holds(&path(file)), held, "{file}");
    }
}

#[test]
fn its_fields_are_read_and_absent_when_it_has_none() {
    let full = component(json!({"id": "ui", "label": "Dashboard", "review": "async", "paths": []}));
    assert_eq!(
        (full.id().as_str(), full.label(), full.review()),
        ("ui", Some("Dashboard"), Some(ReviewMode::Async))
    );
    let bare = component(json!({"id": "ui"}));
    assert_eq!((bare.label(), bare.review()), (None, None));
}

#[test]
fn a_new_component_has_its_id_its_globs_and_a_label_only_when_given_one() {
    let globs = ["dashboard/**".to_string()];
    assert_eq!(
        json!(Component::new(id("ui"), Some("Dashboard"), &globs)),
        json!({"id": "ui", "label": "Dashboard", "paths": ["dashboard/**"]})
    );
    assert_eq!(
        entry(&Component::new(id("cli"), None, &[])),
        r#"{"id":"cli","paths":[]}"#
    );
}

#[test]
fn a_component_is_written_in_its_fields_order() {
    for (text, written) in [
        (
            r#"{"id":"ui","review":"async","paths":["dashboard/**"],"label":"Dashboard"}"#,
            r#"{"id":"ui","label":"Dashboard","paths":["dashboard/**"],"review":"async"}"#,
        ),
        (r#"{"id":"docs"}"#, r#"{"id":"docs"}"#),
    ] {
        let read = component(serde_json::from_str(text).unwrap());
        assert_eq!(entry(&read), written);
    }
}

/// A field of the wrong type reads as absent
#[test]
fn a_malformed_field_reads_as_absent() {
    let text = r#"{"id":"ui","label":7,"review":["async"],"paths":["a/**",3]}"#;
    let mut read = component(serde_json::from_str(text).unwrap());
    assert_eq!((read.label(), read.review()), (None, None));
    assert_eq!(read.paths().collect::<Vec<_>>(), ["a/**"]);
    read.set_label(Some("UI".into()));
    read.set_review(None);
    read.add_path("b/**");
    assert_eq!(
        entry(&read),
        r#"{"id":"ui","label":"UI","paths":["a/**","b/**"]}"#
    );
}

#[test]
fn an_entry_without_a_component_id_is_no_component() {
    for stored in [
        json!(null),
        json!({}),
        json!({"id": 1}),
        json!({"id": "a b"}),
    ] {
        assert!(
            serde_json::from_value::<Component>(stored.clone()).is_err(),
            "{stored}"
        );
    }
}

/// The field `name`, set by `set` to `first` then `second` (written as `written`) and removed, says each time whether
/// that changed the component.
fn check_setter<T: Clone>(
    name: &str,
    set: fn(&mut Component, Option<T>) -> bool,
    (first, second): (T, T),
    written: &str,
) {
    let mut ui = component(json!({"id": "ui"}));
    assert!(!set(&mut ui, None), "{name}: it had none");
    assert!(set(&mut ui, Some(first.clone())));
    assert!(!set(&mut ui, Some(first)), "{name}: the same again");
    assert!(set(&mut ui, Some(second)));
    assert_eq!(json!(ui)[name], written);
    assert!(set(&mut ui, None));
    assert_eq!(json!(ui), json!({"id": "ui"}));
}

#[test]
fn a_field_set_or_removed_says_whether_that_changed_the_component() {
    check_setter(
        "label",
        Component::set_label,
        ("UI".into(), "Web".into()),
        "Web",
    );
    check_setter(
        "review",
        Component::set_review,
        (ReviewMode::Async, ReviewMode::Batch),
        "batch",
    );
}

#[test]
fn a_glob_is_added_once_after_the_ones_it_has() {
    let mut bare = component(json!({"id": "ui"}));
    assert!(bare.add_path("dashboard/**"));
    assert!(!bare.add_path("dashboard/**"));
    assert!(bare.add_path("*.svelte"));
    assert_eq!(
        bare.paths().collect::<Vec<_>>(),
        ["dashboard/**", "*.svelte"]
    );
    assert!(bare.holds(&path("lib/Card.svelte")));
}

#[test]
fn a_rename_changes_its_id_and_nothing_else() {
    let mut ui = component(json!({"id": "ui", "label": "Dashboard", "paths": ["dashboard/**"]}));
    ui.rename(id("web"));
    assert_eq!(
        serde_json::to_string(&ui).unwrap(),
        r#"{"id":"web","label":"Dashboard","paths":["dashboard/**"]}"#,
        "the ID keeps its place"
    );
}

#[test]
fn a_component_reads_what_it_cant_read_as_absent_and_writes_only_its_own_fields() {
    let read = component(json!({"id": "ui", "paths": ["a/**", 5], "custom": 1, "review": 5}));
    assert_eq!(
        serde_json::to_value(&read).unwrap(),
        json!({"id": "ui", "paths": ["a/**"]})
    );
}
