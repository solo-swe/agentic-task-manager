//! A vocabulary entry renamed in the project's own list keeps everything else the list says; a project on the
//! defaults has no list to rename in, and gets one written whole.

use serde_json::json;

use super::super::test_support::{meta_of, record, with_meta};
use super::VocabList;
use crate::Kind;
use crate::project_info::TermEntry;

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
        {"id": "bugfix"},
        {"id": "docs"}
    ]}));
    assert!(project.rename_term(VocabList::Type, "feature", "feat", None));
    assert!(project.rename_term(VocabList::Type, "docs", "docs", Some("Writing")));
    assert_eq!(
        meta_of(&project),
        json!({"types": [
            {"id": "feat", "label": "Feature", "color": "blue"},
            {"id": "bugfix"},
            {"id": "docs", "label": "Writing"}
        ]})
    );
}

#[test]
fn an_entry_that_isnt_an_object_is_none_to_rename_and_goes_with_a_change() {
    let mut project = with_meta(json!({"types": ["bugfix", {"id": "chore"}]}));
    assert!(!project.rename_term(VocabList::Type, "bugfix", "bug", None));
    assert_eq!(
        meta_of(&project),
        json!({"types": ["bugfix", {"id": "chore"}]})
    );
    assert!(project.rename_term(VocabList::Type, "chore", "upkeep", Some("Upkeep")));
    assert_eq!(
        meta_of(&project),
        json!({"types": [{"id": "upkeep", "label": "Upkeep"}]})
    );
}

#[test]
fn nothing_changes_without_a_list_of_its_own_that_has_the_entry() {
    for meta in [
        json!({}),
        json!({"types": "feature"}),
        json!({"types": [{"id": "bugfix"}]}),
        json!({"priorities": [{"id": "feature"}]}),
    ] {
        let mut project = with_meta(meta.clone());
        assert!(
            !project.rename_term(VocabList::Type, "feature", "feat", Some("F")),
            "{meta}"
        );
        assert_eq!(meta_of(&project), meta);
    }
    let stored = json!({"tasks": []});
    let mut bare = record(stored.clone());
    assert!(!bare.rename_term(VocabList::Status, "todo", "open", None));
    assert_eq!(
        serde_json::to_value(&bare).unwrap(),
        stored,
        "no settings are made for it"
    );
}

#[test]
fn a_list_and_the_default_priority_are_written_beside_the_other_settings() {
    let mut project = with_meta(json!({"key": "K", "priorities": ["old"]}));
    project.set_terms(
        VocabList::Priority,
        vec![
            TermEntry::new("must", "Must", None),
            TermEntry::new("could", "Could", None),
        ],
    );
    project.set_default_priority("could");
    assert_eq!(
        serde_json::to_string(project.info()).unwrap(),
        r#"{"key":"K","priorities":[{"id":"must","label":"Must"},{"id":"could","label":"Could"}],"default_priority":"could"}"#
    );
    project.set_terms(
        VocabList::Status,
        vec![TermEntry::new("todo", "To do", Some(Kind::Todo))],
    );
    assert_eq!(
        meta_of(&project)["statuses"],
        json!([{"id": "todo", "label": "To do", "kind": "todo"}])
    );
}
