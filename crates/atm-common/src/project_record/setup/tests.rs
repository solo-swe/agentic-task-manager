use serde_json::{Value, json};

use super::super::test_support::{meta_of, record, with_meta};
use super::{GIVEN_SETTINGS, ProjectRecord};
use crate::Project;

fn settings(settings: Value) -> Project {
    assert!(settings.is_object(), "not an object: {settings}");
    serde_json::from_value(settings).unwrap()
}

fn given(settings: Value) -> ProjectRecord {
    assert!(settings.is_object(), "not an object: {settings}");
    let mut record = serde_json::Map::new();
    record.insert("meta".into(), settings);
    serde_json::from_value(Value::Object(record)).unwrap()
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
        ["format", "sprints"],
        "the key it already has, and what it has the same, is left as it is; what atm doesn't know isn't read"
    );
    assert_eq!(
        project.settings_not_given(&given(json!({"project": "Other", "labels": ["ux"]}))),
        [""; 0]
    );
    assert_eq!(
        project.settings_not_given(&given(json!({"format": "2", "key": "x"}))),
        [""; 0],
        "of another type: none given"
    );
    let bare = record(json!({"tasks": []}));
    assert_eq!(
        bare.settings_not_given(&given(json!({"key": "ATM"}))),
        ["key"]
    );
}

#[test]
fn a_list_given_is_refused_unless_the_project_has_it_the_same() {
    let project = with_meta(json!({"sprints": [{"id": "S1"}], "releases": []}));
    assert_eq!(
        project.settings_not_given(&given(json!({
            "format": 3, "sprints": [{"id": "S2"}], "releases": [{"id": "1.0"}], "phases": [{"id": 1}]
        }))),
        ["format", "phases", "sprints", "releases"]
    );
    assert_eq!(
        project.settings_not_given(&given(json!({"sprints": [{"id": "S1"}], "releases": []}))),
        [""; 0],
        "the lists it has the same"
    );
    assert_eq!(
        project.settings_not_given(&given(json!({"phases": []}))),
        ["phases"],
        "an empty list where it has none"
    );
}

#[test]
fn a_setup_file_is_a_json_object_of_meta_keys_its_lists_kept() {
    let read =
        ProjectRecord::of_setup_text(r#"{"project": "P", "sprints": [{"id": "S1"}]}"#).unwrap();
    assert_eq!(
        read,
        given(json!({"project": "P", "sprints": [{"id": "S1"}]}))
    );
    assert_eq!(read.tasks(), []);
    for refused in ["", "not JSON", r#"["project"]"#, r#""text""#] {
        assert!(ProjectRecord::of_setup_text(refused).is_err(), "{refused}");
    }
}

#[test]
fn the_names_given_are_the_settings_then_the_lists() {
    assert_eq!(
        given(json!({"releases": [], "project": "P", "sprints": [{"id": "S1"}], "key": "KEY"}))
            .setting_names(),
        ["project", "key", "sprints", "releases"]
    );
    assert_eq!(ProjectRecord::new().setting_names(), [""; 0]);
}

#[test]
fn the_files_own_settings_are_set_and_the_others_left_alone() {
    let mut project = with_meta(json!({"key": "ATM", "project": "Atlas", "labels": ["ux"]}));
    let set = project.set_given(&given(json!({
        "labels": ["api"], "key": "NEW", "description": "Maps", "project": "Atlas",
        "repository_type": "git"
    })));
    assert_eq!(set, ["project", "description", "repository_type", "labels"]);
    assert_eq!(
        meta_of(&project),
        json!({"key": "ATM", "project": "Atlas", "labels": ["api"], "description": "Maps", "repository_type": "git"})
    );
    let mut bare = record(json!({"tasks": []}));
    assert_eq!(bare.set_given(&ProjectRecord::new()), [""; 0]);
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
    let new = ProjectRecord::new_project(&given(json!({"project": "My App", "odd": [1]})), now);
    assert_eq!(new.tasks(), []);
    assert_eq!(
        serde_json::to_string(new.info()).unwrap(),
        r#"{"project":"My App","created":"2026-05-01","format":2,"key":"MYAPP","next_number":1}"#
    );
    let own = ProjectRecord::new_project(
        &given(json!({"key": "APP", "created": "2025-01-02", "sprints": [{"id": "S1"}]})),
        now,
    );
    assert_eq!(
        meta_of(&own),
        json!({"created": "2025-01-02", "key": "APP", "format": 2, "next_number": 1, "sprints": [{"id": "S1"}]})
    );
    assert_eq!(
        ProjectRecord::new_project(&ProjectRecord::new(), now)
            .key()
            .unwrap()
            .as_str(),
        "TASK"
    );
}

#[test]
fn settings_are_named_given_no_id_and_a_review_mode_unless_they_name_one() {
    assert_eq!(
        serde_json::to_value(Project::named("Atlas")).unwrap(),
        json!({"project": "Atlas"})
    );
    let file = settings(json!({"id": "abcd1234", "project": "Atlas"}));
    assert_eq!(file.names().collect::<Vec<_>>(), ["id", "project"]);
    assert_eq!(
        serde_json::to_value(file.clone().without_id()).unwrap(),
        json!({"project": "Atlas"})
    );
    assert_eq!(
        serde_json::to_value(file.with_review_unless_named("none")).unwrap(),
        json!({"id": "abcd1234", "project": "Atlas", "review": "none"})
    );
    for (named, kept) in [(json!("async"), "async"), (json!(5), "none")] {
        let own = settings(json!({ "review": named }));
        assert_eq!(
            serde_json::to_value(own.with_review_unless_named("none")).unwrap(),
            json!({ "review": kept })
        );
    }
}

#[test]
fn a_setting_given_of_the_wrong_type_is_none_given() {
    let mut project = with_meta(json!({"statuses": [{"id": "a", "kind": "todo"}]}));
    project.set_given(&given(json!({"statuses": 5, "review": "async"})));
    assert_eq!(
        meta_of(&project),
        json!({"statuses": [{"id": "a", "kind": "todo"}], "review": "async"})
    );
}
