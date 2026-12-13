//! A vocabulary entry renamed in the project's own list keeps everything else the list says; a project on the
//! defaults has no list to rename in, and gets one written whole.

use serde_json::json;

use super::super::test_support::{meta_of, record, with_meta};
use super::{TermId, VocabList};
use crate::project_info::TermEntry;
use crate::{Kind, PriorityId, ProjectRecord};

/// The entry `from` of `list` renamed `to` (and labeled `label`), as [`ProjectRecord::rename_term`] does it.
fn rename(
    project: &mut ProjectRecord,
    list: VocabList,
    (from, to): (&str, &str),
    label: Option<&str>,
) -> bool {
    let id = |text| TermId::parse(list, text).unwrap();
    project.rename_term(&id(from), &id(to), label)
}

#[test]
fn an_entry_id_is_parsed_as_its_lists_and_shown_as_it_is() {
    for list in [VocabList::Status, VocabList::Type, VocabList::Priority] {
        let id = TermId::parse(list, "in_review").unwrap();
        assert_eq!((id.list(), id.as_str()), (list, "in_review"));
        assert_eq!(id.to_string(), "in_review");
        assert!(TermId::parse(list, "a b").is_err(), "{list:?}");
    }
}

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
    assert!(rename(
        &mut project,
        VocabList::Type,
        ("feature", "feat"),
        None
    ));
    assert!(rename(
        &mut project,
        VocabList::Type,
        ("docs", "docs"),
        Some("Writing")
    ));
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
    assert!(!rename(
        &mut project,
        VocabList::Type,
        ("bugfix", "bug"),
        None
    ));
    assert_eq!(
        meta_of(&project),
        json!({"types": ["bugfix", {"id": "chore"}]})
    );
    assert!(rename(
        &mut project,
        VocabList::Type,
        ("chore", "upkeep"),
        Some("Upkeep")
    ));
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
            !rename(
                &mut project,
                VocabList::Type,
                ("feature", "feat"),
                Some("F")
            ),
            "{meta}"
        );
        assert_eq!(meta_of(&project), meta);
    }
    let stored = json!({"tasks": []});
    let mut bare = record(stored.clone());
    assert!(!rename(
        &mut bare,
        VocabList::Status,
        ("todo", "open"),
        None
    ));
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
    project.set_default_priority(&PriorityId::parse("could").unwrap());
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
