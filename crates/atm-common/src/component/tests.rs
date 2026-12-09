//! A checked component read by what it is: its globs (none when the file gave none), the files they hold, and each
//! field absent when the component doesn't have it.

use serde_json::{Value, json};

use super::Component;

fn component(stored: Value) -> Component {
    match stored {
        Value::Object(fields) => Component::checked(fields),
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
        (full.id(), full.label(), full.review()),
        ("ui", Some("Dashboard"), Some("async"))
    );
    let bare = component(json!({"id": "ui"}));
    assert_eq!((bare.label(), bare.review()), (None, None));
}
