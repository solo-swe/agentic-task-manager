//! A checked component read by what it is: its globs (none when the file gave none), the files they hold, and each
//! field absent when the component doesn't have it; and changed by what a person sets on it, each change saying
//! whether it was one.

use serde_json::{Value, json};

use super::{Component, ComponentField};
use crate::ids::ComponentId;

fn id(text: &str) -> ComponentId {
    ComponentId::parse(text).unwrap()
}

fn component(stored: Value) -> Component {
    match stored {
        Value::Object(fields) => Component::checked(fields).unwrap(),
        other => panic!("not an object: {other}"),
    }
}

#[test]
fn a_component_without_paths_has_none_and_says_so_when_served() {
    let plain = component(json!({"id": "cli"}));
    assert_eq!(plain.paths().count(), 0);
    assert!(!plain.holds("crates/atm-cli/src/main.rs"));
    assert_eq!(plain.to_value(), json!({"id": "cli", "paths": []}));
    assert_eq!(serde_json::to_value(&plain).unwrap(), plain.to_value());
}

#[test]
fn a_component_holds_the_files_one_of_its_globs_matches() {
    let ui = component(json!({"id": "ui", "paths": ["dashboard/**", "*.svelte"]}));
    assert_eq!(ui.paths().collect::<Vec<_>>(), ["dashboard/**", "*.svelte"]);
    for (path, held) in [
        ("dashboard/src/app.ts", true),
        ("lib/Card.svelte", true),
        ("crates/atm-cli/src/main.rs", false),
        ("dashboard", false),
        ("", false),
    ] {
        assert_eq!(ui.holds(path), held, "{path}");
    }
}

#[test]
fn its_fields_are_read_and_absent_when_it_has_none() {
    let full = component(json!({"id": "ui", "label": "Dashboard", "review": "async", "paths": []}));
    assert_eq!(
        (full.id().as_str(), full.label(), full.review()),
        ("ui", Some("Dashboard"), Some("async"))
    );
    let bare = component(json!({"id": "ui"}));
    assert_eq!((bare.label(), bare.review()), (None, None));
}

#[test]
fn a_new_component_has_its_id_its_globs_and_a_label_only_when_given_one() {
    let globs = ["dashboard/**".to_string()];
    assert_eq!(
        Component::new(id("ui"), Some("Dashboard"), &globs).to_value(),
        json!({"id": "ui", "label": "Dashboard", "paths": ["dashboard/**"]})
    );
    assert_eq!(
        serde_json::to_string(&Component::new(id("cli"), None, &[]).stored()).unwrap(),
        r#"{"id":"cli","paths":[]}"#
    );
}

#[test]
fn a_component_atm_wrote_is_written_back_byte_for_byte() {
    for text in [
        r#"{"id":"ui","label":"Dashboard","paths":["dashboard/**"],"review":"async"}"#,
        r#"{"id":"cli","paths":[],"x":1,"label":"CLI"}"#,
        r#"{"id":"docs"}"#,
    ] {
        let read = component(serde_json::from_str(text).unwrap());
        assert_eq!(serde_json::to_string(&read.stored()).unwrap(), text);
    }
}

/// A field of the wrong type reads as absent and is written back as it was, until it is set or unset
#[test]
fn a_malformed_field_reads_as_absent_and_is_kept_until_it_is_changed() {
    let text = r#"{"id":"ui","label":7,"review":["async"],"paths":["a/**",3]}"#;
    let mut read = component(serde_json::from_str(text).unwrap());
    assert_eq!((read.label(), read.review()), (None, None));
    assert_eq!(read.paths().collect::<Vec<_>>(), ["a/**"]);
    assert_eq!(serde_json::to_string(&read.stored()).unwrap(), text);
    read.set(ComponentField::Label, "UI");
    read.unset(ComponentField::Review);
    read.add_path("b/**");
    assert_eq!(
        serde_json::to_string(&read.stored()).unwrap(),
        r#"{"id":"ui","label":"UI","paths":["a/**","b/**"]}"#
    );
}

#[test]
fn an_entry_without_a_component_id_is_no_component() {
    for stored in [json!({}), json!({"id": 1}), json!({"id": "a b"})] {
        let Value::Object(stored) = stored else {
            unreachable!()
        };
        assert!(Component::checked(stored).is_err());
    }
}

#[test]
fn a_field_set_or_unset_says_whether_that_changed_the_component() {
    for field in [ComponentField::Label, ComponentField::Review] {
        let mut ui = component(json!({"id": "ui"}));
        assert!(!ui.unset(field), "{}: it had none", field.name());
        assert!(ui.set(field, "async"));
        assert!(!ui.set(field, "async"), "{}: the same again", field.name());
        assert!(ui.set(field, "batch"));
        assert_eq!(ui.to_value()[field.name()], "batch");
        assert!(ui.unset(field));
        assert_eq!(ui.to_value(), json!({"id": "ui", "paths": []}));
    }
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
    assert!(bare.holds("lib/Card.svelte"));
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
