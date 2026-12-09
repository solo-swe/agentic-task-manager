//! A setup file sets a project's name, settings and vocabularies, and nothing a command of its own or atm keeps.

use serde_json::{Map, Value, json};

use super::super::test_support::with_meta;
use super::GIVEN_SETTINGS;
use crate::ProjectRecord;

fn given(settings: Value) -> Map<String, Value> {
    match settings {
        Value::Object(given) => given,
        other => panic!("not an object: {other}"),
    }
}

#[test]
fn what_atm_or_a_command_keeps_is_not_a_setup_files_to_set() {
    for kept in [
        "id",
        "key",
        "key_history",
        "sprints",
        "phases",
        "releases",
        "format",
        "next_number",
        "next_id",
        "archived",
        "created",
        "deleted",
    ] {
        assert!(!GIVEN_SETTINGS.contains(&kept), "{kept}");
    }
}

#[test]
fn a_setting_outside_the_files_own_is_refused_only_when_it_would_change() {
    let project = with_meta(json!({"key": "ATM", "format": 2, "project": "Atlas"}));
    let file = given(json!({
        "project": "Other", "key": "ATM", "format": 3, "sprints": [], "made_up": true
    }));
    assert_eq!(
        project.settings_not_given(&file),
        ["format", "sprints", "made_up"],
        "the key it already has is left as it is"
    );
    assert_eq!(
        project.settings_not_given(&given(json!({"project": "Other", "labels": ["ux"]}))),
        [""; 0]
    );
    let bare = ProjectRecord::from_value(json!({"tasks": []})).unwrap();
    assert_eq!(
        bare.settings_not_given(&given(json!({"key": "ATM"}))),
        ["key"]
    );
}

#[test]
fn the_files_own_settings_are_set_and_the_others_left_alone() {
    let mut project = with_meta(json!({"key": "ATM", "project": "Atlas", "labels": ["ux"]}));
    let set = project.set_given(&given(json!({
        "labels": ["api"], "key": "NEW", "description": "Maps", "project": "Atlas"
    })));
    assert_eq!(set, ["labels", "description", "project"]);
    assert_eq!(
        serde_json::to_string(project.stored_meta().unwrap()).unwrap(),
        r#"{"key":"ATM","project":"Atlas","labels":["api"],"description":"Maps"}"#
    );
    let mut bare = ProjectRecord::from_value(json!({"tasks": []})).unwrap();
    assert_eq!(bare.set_given(&Map::new()), [""; 0]);
    assert_eq!(bare.set_given(&given(json!({"project": "P"}))), ["project"]);
    assert_eq!(bare.stored_meta(), Some(&json!({"project": "P"})));
}
