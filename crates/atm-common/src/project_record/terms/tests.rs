//! A vocabulary entry renamed in the project's own list keeps everything else the list says; a project on the
//! defaults has no list to rename in, and gets one written whole.

use serde_json::json;

use super::super::test_support::with_meta;
use super::VocabList;
use crate::ProjectRecord;

#[test]
fn each_list_has_its_place_in_the_settings_and_its_task_field() {
    for (list, key, field) in [
        (VocabList::Status, "statuses", "status"),
        (VocabList::Type, "types", "type"),
        (VocabList::Priority, "priorities", "priority"),
    ] {
        assert_eq!((list.meta_key(), list.task_field()), (key, field));
    }
}

#[test]
fn an_entry_is_renamed_in_place_with_what_else_it_and_the_list_say() {
    let mut project = with_meta(json!({"types": [
        {"id": "feature", "label": "Feature", "color": "blue"},
        "bugfix",
        {"id": "docs"}
    ]}));
    assert!(project.rename_term(VocabList::Type, "feature", "feat", None));
    assert!(project.rename_term(VocabList::Type, "docs", "docs", Some("Writing")));
    assert_eq!(
        project.stored_meta(),
        Some(&json!({"types": [
            {"id": "feat", "label": "Feature", "color": "blue"},
            "bugfix",
            {"id": "docs", "label": "Writing"}
        ]}))
    );
}

#[test]
fn an_entry_that_was_a_text_stays_one_unless_it_gets_a_label() {
    let mut project = with_meta(json!({"types": ["bugfix", "chore"]}));
    assert!(project.rename_term(VocabList::Type, "bugfix", "bug", None));
    assert!(project.rename_term(VocabList::Type, "chore", "upkeep", Some("Upkeep")));
    assert_eq!(
        project.stored_meta(),
        Some(&json!({"types": ["bug", {"id": "upkeep", "label": "Upkeep"}]}))
    );
}

#[test]
fn nothing_changes_without_a_list_of_its_own_that_has_the_entry() {
    for meta in [
        json!({}),
        json!({"types": "feature"}),
        json!({"types": ["bugfix"]}),
        json!({"priorities": ["feature"]}),
    ] {
        let mut project = with_meta(meta.clone());
        assert!(
            !project.rename_term(VocabList::Type, "feature", "feat", Some("F")),
            "{meta}"
        );
        assert_eq!(project.stored_meta(), Some(&meta));
    }
    let stored = json!({"tasks": []});
    let mut bare = ProjectRecord::from_value(stored.clone()).unwrap();
    assert!(!bare.rename_term(VocabList::Status, "todo", "open", None));
    assert_eq!(bare.to_value(), stored, "no settings are made for it");
}

#[test]
fn a_list_and_the_default_priority_are_written_beside_the_other_settings() {
    let mut project = with_meta(json!({"key": "K", "priorities": ["old"]}));
    let entry = |id: &str| json!({"id": id}).as_object().unwrap().clone();
    project.set_terms(VocabList::Priority, vec![entry("must"), entry("could")]);
    project.set_default_priority("could");
    assert_eq!(
        serde_json::to_string(project.stored_meta().unwrap()).unwrap(),
        r#"{"key":"K","priorities":[{"id":"must"},{"id":"could"}],"default_priority":"could"}"#
    );
}
