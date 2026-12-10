//! The fields atm couldn't read, named by record: the settings, sprints, releases and components, a working task (but
//! what the raw checks name), the archive, the inbox, the coordination record and this project's workspace entries.

use atm_common::inbox::Inbox;
use atm_common::test_dir::TestDir;
use atm_common::{CoordinationRecord, ProjectAddress, TASK_DIR, Task};
use serde_json::{Value, json};

use super::super::test_support::{task_object, vocabulary};
use super::{
    check_archive, check_coordination, check_inbox, check_plans, check_settings, check_task,
    check_workspace_entries,
};
use crate::runtime::MemoryRuntime;

/// What doctor says of a field: `record`, the field and what it holds
fn said(record: &str, field: &str, held: &str) -> String {
    format!("{record}: '{field}' holds {held}, which atm can't read and leaves as it is")
}

fn warnings_of(check: impl FnOnce(&mut Vec<String>)) -> Vec<String> {
    let mut warnings = Vec::new();
    check(&mut warnings);
    warnings
}

#[test]
fn the_settings_name_their_malformed_fields_but_those_the_vocabulary_checks() {
    let meta = json!({
        "project": "p", "next_id": "x", "custom": 1, "key": "x y", "review": 5, "description": null
    });
    assert_eq!(
        warnings_of(|w| check_settings(Some(&meta), w)),
        [said("meta", "next_id", "'x'"), said("meta", "key", "'x y'")]
    );
}

#[test]
fn settings_that_are_none_or_no_object_name_nothing() {
    for meta in [None, Some(&json!([1])), Some(&json!("meta"))] {
        assert!(
            warnings_of(|w| check_settings(meta, w)).is_empty(),
            "{meta:?}"
        );
    }
}

#[test]
fn sprints_and_releases_name_their_malformed_fields_but_a_sprints_release() {
    let vocab = vocabulary(&json!({
        "releases": [{"id": "1.0", "pr": {"number": "x"}, "released_at": "soon"}],
        "sprints": [{"id": "S1", "start": "soon", "release": "x y", "report": 5, "custom": 1}],
        "components": [{"id": "api", "custom": 1}]
    }));
    assert_eq!(
        warnings_of(|w| check_plans(&vocab, w)),
        [
            said("the sprint 'S1'", "start", "'soon'"),
            said("the sprint 'S1'", "report", "5"),
            said("the release '1.0'", "pr", "{'number': 'x'}"),
            said("the release '1.0'", "released_at", "'soon'"),
        ]
    );
}

#[test]
fn a_task_names_its_malformed_fields_but_those_the_raw_checks_name() {
    let task = task_object(
        "T-1",
        &json!({"created_at": 5, "status": 5, "custom": 1, "pr": {"url": "u"}, "labels": "a", "number": "7"}),
    );
    assert_eq!(
        warnings_of(|w| check_task("T-1", &task, w)),
        [
            said("T-1", "created_at", "5"),
            said("T-1", "pr", "{'url': 'u'}"),
            said("T-1", "number", "'7'"),
        ]
    );
}

#[test]
fn an_archived_task_names_every_malformed_field_by_its_id_or_place() {
    let task = |stored: Value| serde_json::from_value::<Task>(stored).unwrap();
    let archived = [
        task(json!({"id": "T-0", "created_at": 5, "status": 5})),
        task(json!({"updated_at": "x"})),
        task(json!({"id": "T-2"})),
    ];
    assert_eq!(
        warnings_of(|w| check_archive(&archived, w)),
        [
            said("T-0 in the archive", "created_at", "5"),
            said("T-0 in the archive", "status", "5"),
            said("task #2 in the archive", "updated_at", "'x'"),
        ]
    );
}

#[test]
fn the_inbox_its_items_and_their_replies_name_their_malformed_fields() {
    let inbox = Inbox::read(json!({"version": 1, "next": "x", "items": [
        {"id": "IN-1", "state": "created", "text": "a", "created_at": 5, "replies": [{"id": "r1", "at": "soon"}, 7]},
        {"id": "IN-2", "state": "created", "text": "b", "tasks": ["T-1", 2]}
    ]}))
    .unwrap();
    assert_eq!(
        warnings_of(|w| check_inbox(&inbox, w)),
        [
            said("the inbox", "next", "'x'"),
            said("the inbox's IN-1", "created_at", "5"),
            said("the inbox's IN-1", "replies", "7"),
            said("the inbox's IN-1, reply 1", "at", "'soon'"),
            said("the inbox's IN-2", "tasks", "2"),
        ]
    );
    assert_eq!(
        warnings_of(|w| check_inbox(&Inbox::empty(), w)),
        Vec::<String>::new()
    );
}

#[test]
fn the_coordination_records_entries_name_their_malformed_fields_by_section_and_task() {
    let record: CoordinationRecord = serde_json::from_value(json!({
        "claims": {"T-1": {"agent": 5, "custom": 1}},
        "completed": {"T-2": {"completed_at": "soon"}},
        "waiting": {"T-3": {"questions": ["ok?", 5]}},
        "resolved": {"T-4": {"answers": 5}},
        "hints": {"h": 5}
    }))
    .unwrap();
    let entry = |what: &str| format!("the coordination record's {what}");
    assert_eq!(
        warnings_of(|w| check_coordination(&record, w)),
        [
            said(&entry("claim on T-1"), "agent", "5"),
            said(&entry("completion of T-2"), "completed_at", "'soon'"),
            said(&entry("wait of T-3"), "questions", "5"),
            said(&entry("decision on T-4"), "answers", "5"),
        ]
    );
}

#[test]
fn only_the_entries_of_this_project_in_the_workspaces_are_named() {
    let dir = TestDir::new();
    dir.with_file(
        &format!("{TASK_DIR}/tasks.json"),
        r#"{"meta": {}, "tasks": []}"#,
    );
    let here = dir.path().to_str().unwrap();
    let other = dir.path().join("other");
    let listing =
        |path: &str| json!({"id": "p1", "name": "p", "path": path, "added_at": 5, "custom": 1});
    let workspace =
        json!({"version": 1, "projects": [listing(here), listing(other.to_str().unwrap())]});
    dir.with_file("state/workspaces/default.json", workspace.to_string());
    let runtime = MemoryRuntime::default()
        .with_state_dir(dir.path())
        .keeping_workspaces_in_state_folder()
        .runtime();
    let project = runtime
        .open_project(&ProjectAddress::of_folder(dir.path()), false)
        .unwrap();
    assert_eq!(
        warnings_of(|w| check_workspace_entries(&project, w)),
        [said(
            "the workspace default's entry of this project",
            "added_at",
            "5"
        )]
    );
    // A copy of the project on another working copy's data is found nowhere
    let copy = project.on_store(Box::new(atm_db::MemoryStore::without_data()));
    assert_eq!(
        warnings_of(|w| check_workspace_entries(&copy, w)),
        Vec::<String>::new()
    );
}
