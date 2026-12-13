//! A setup file sets a project's name, settings and vocabularies, and nothing a command of its own or atm keeps.

use serde_json::{Value, json};

use super::super::test_support::{meta_of, record, with_meta};
use super::GIVEN_SETTINGS;
use crate::{ProjectInfo, Vocabulary};

fn given(settings: Value) -> ProjectInfo {
    assert!(settings.is_object(), "not an object: {settings}");
    serde_json::from_value(settings).unwrap()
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
    let project = with_meta(json!({"key": "ATM", "format": 2, "project": "Atlas", "odd": [1]}));
    let file = given(json!({
        "project": "Other", "key": "ATM", "format": 3, "sprints": [], "made_up": true, "odd": [1]
    }));
    assert_eq!(
        project.settings_not_given(&file),
        ["format", "sprints", "made_up"],
        "the key it already has, and what it has the same, is left as it is"
    );
    assert_eq!(
        project.settings_not_given(&given(json!({"project": "Other", "labels": ["ux"]}))),
        [""; 0]
    );
    assert_eq!(
        project.settings_not_given(&given(json!({"format": "2", "key": "x"}))),
        ["format", "key"],
        "of another type: not what the project has"
    );
    let bare = record(json!({"tasks": []}));
    assert_eq!(
        bare.settings_not_given(&given(json!({"key": "ATM"}))),
        ["key"]
    );
}

#[test]
fn the_files_own_settings_are_set_and_the_others_left_alone() {
    let mut project = with_meta(json!({"key": "ATM", "project": "Atlas", "labels": ["ux"]}));
    let set = project.set_given(&given(json!({
        "labels": ["api"], "key": "NEW", "description": "Maps", "project": "Atlas",
        "repository_type": "git"
    })));
    assert_eq!(set, ["labels", "description", "project", "repository_type"]);
    assert_eq!(
        serde_json::to_string(project.info()).unwrap(),
        r#"{"key":"ATM","project":"Atlas","labels":["api"],"description":"Maps","repository_type":"git"}"#
    );
    let mut bare = record(json!({"tasks": []}));
    assert_eq!(bare.set_given(&ProjectInfo::default()), [""; 0]);
    assert_eq!(
        serde_json::to_value(&bare).unwrap(),
        json!({"tasks": []}),
        "no settings made for none"
    );
    assert_eq!(bare.set_given(&given(json!({"project": "P"}))), ["project"]);
    assert_eq!(meta_of(&bare), json!({"project": "P"}));
}

#[test]
fn a_setting_given_of_the_wrong_type_is_set_as_given_for_the_vocabulary_to_refuse() {
    let mut project = with_meta(json!({"statuses": [{"id": "a", "kind": "todo"}]}));
    project.set_given(&given(json!({"statuses": 5, "review": "async"})));
    assert_eq!(meta_of(&project), json!({"statuses": 5, "review": "async"}));
    assert_eq!(
        Vocabulary::of_record(&project).unwrap_err().to_string(),
        "meta.statuses must be a non-empty list"
    );
}
