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
fn a_new_project_is_made_today_with_the_settings_given_then_its_key_and_task_numbers() {
    let now = crate::Instant::parse("2026-05-01T10:00:00Z").unwrap();
    let new =
        super::ProjectRecord::new_project(&given(json!({"project": "My App", "odd": [1]})), now);
    assert_eq!(new.tasks(), []);
    assert_eq!(
        serde_json::to_string(new.info()).unwrap(),
        r#"{"created":"2026-05-01","project":"My App","odd":[1],"key":"MYAPP","format":2,"next_number":1}"#
    );
    // The key and the day given are kept
    let own = super::ProjectRecord::new_project(
        &given(json!({"key": "APP", "created": "2025-01-02"})),
        now,
    );
    assert_eq!(
        meta_of(&own),
        json!({"created": "2025-01-02", "key": "APP", "format": 2, "next_number": 1})
    );
    // No name: the key no name suggests
    assert_eq!(
        super::ProjectRecord::new_project(&ProjectInfo::default(), now)
            .key()
            .unwrap()
            .as_str(),
        "TASK"
    );
}

#[test]
fn settings_are_named_given_no_id_and_a_review_mode_unless_they_name_one() {
    assert_eq!(
        serde_json::to_value(ProjectInfo::named("Atlas")).unwrap(),
        json!({"project": "Atlas"})
    );
    let file = given(json!({"id": "abcd1234", "project": "Atlas"}));
    assert_eq!(file.names().collect::<Vec<_>>(), ["id", "project"]);
    assert_eq!(
        serde_json::to_value(file.clone().without_id()).unwrap(),
        json!({"project": "Atlas"})
    );
    assert_eq!(
        serde_json::to_value(file.with_review_unless_named("none")).unwrap(),
        json!({"id": "abcd1234", "project": "Atlas", "review": "none"})
    );
    // One named is kept, whatever it holds
    for named in [json!("async"), json!(5)] {
        let own = given(json!({ "review": named }));
        assert_eq!(
            serde_json::to_value(own.with_review_unless_named("none")).unwrap(),
            json!({ "review": named })
        );
    }
}

#[test]
fn a_key_given_that_is_no_project_key_is_named_as_given() {
    for (key, shown) in [
        (json!("A"), "'A'"),
        (json!("TOOLONG1"), "'TOOLONG1'"),
        (json!(3), "3"),
        (json!("A-B"), "'A-B'"),
    ] {
        assert_eq!(
            given(json!({ "key": key })).malformed_key().as_deref(),
            Some(shown),
            "{key}"
        );
    }
    assert_eq!(given(json!({"key": "ATM"})).malformed_key(), None);
    assert_eq!(ProjectInfo::default().malformed_key(), None);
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
