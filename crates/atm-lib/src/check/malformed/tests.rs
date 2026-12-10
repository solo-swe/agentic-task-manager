//! The fields atm couldn't read, named by record: the settings (an error for one the vocabulary can't use), sprints,
//! releases and components, the task list, a working task (an error for a required field), the archive, the inbox, the
//! coordination record and this project's workspace entries.

use atm_common::inbox::Inbox;
use atm_common::test_dir::TestDir;
use atm_common::{CoordinationRecord, ProjectAddress, ProjectInfo, TASK_DIR, Task, Vocabulary};
use serde_json::{Value, json};

use super::super::test_support::{record, typed_task};
use super::{
    check_archive, check_coordination, check_inbox, check_settings, check_task, check_task_list,
    check_unusable_settings, check_workspace_entries,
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

/// What doctor says of the settings `meta`: (errors, warnings), the vocabulary read leniently (the defaults when
/// what it means is refused)
fn settings_said(meta: &Value) -> (Vec<String>, Vec<String>) {
    let info: ProjectInfo = serde_json::from_value(meta.clone()).unwrap();
    let (vocab, unusable) = Vocabulary::of_info_lenient(&info);
    let (mut errors, mut warnings) = (Vec::new(), Vec::new());
    check_unusable_settings(&unusable, &mut errors);
    check_settings(&info, &vocab.unwrap_or_default(), &unusable, &mut warnings);
    (errors, warnings)
}

#[test]
fn the_settings_name_each_malformed_field_once() {
    let meta = json!({
        "project": "p", "next_id": "x", "custom": 1, "key": "x y", "review": 5, "description": null
    });
    assert_eq!(
        settings_said(&meta),
        (
            vec![said("meta", "review", "5")],
            vec![said("meta", "next_id", "'x'"), said("meta", "key", "'x y'")]
        )
    );
    assert_eq!(settings_said(&json!({})), (Vec::new(), Vec::new()));
}

/// Each entry, list or setting the vocabulary can't use is an error, named as the typed report names it
#[test]
fn what_the_vocabulary_cant_use_is_an_error_named_by_its_record() {
    let cases = [
        (
            json!({"types": 5, "priorities": [5, {"id": "P1"}, "x"]}),
            vec![
                said("meta", "priorities", "5"),
                said("meta", "priorities", "'x'"),
                said("meta", "types", "5"),
            ],
        ),
        (
            json!({"statuses": [
                {"id": "todo", "kind": "todo"}, {"id": "doing", "kind": "active"}, {"id": "done", "kind": "done"},
                {"id": 5, "kind": "todo"}, {"id": "x", "kind": "later"}
            ]}),
            vec![
                said("entry #4 of meta.statuses", "id", "5"),
                said("the entry 'x' of meta.statuses", "kind", "'later'"),
            ],
        ),
        (
            json!({"default_priority": 1, "sprint_names": null, "workflow": {"type": "direct", "base": 5, "max_rounds": -1}}),
            vec![
                said("meta", "default_priority", "1"),
                said("meta.workflow", "base", "5"),
                said("meta.workflow", "max_rounds", "-1"),
                said("meta", "sprint_names", "None"),
            ],
        ),
        (
            json!({"workflow": {"type": "sideways", "base": 5}}),
            vec![said("meta.workflow", "type", "'sideways'")],
        ),
        (
            json!({"workflow": [1]}),
            vec![said("meta", "workflow", "[1]")],
        ),
        (
            json!({
                "sprints": [{"id": "S1", "state": "finished", "due": "soon", "goal": 5, "start": "soon"}, {"goal": "g"}],
                "releases": [{"id": "1.0", "state": 5, "target": "soon", "name": 1}],
                "components": [{"id": "api", "paths": ["a/**", 5], "review": 5, "label": 1}]
            }),
            vec![
                said("the sprint 'S1'", "state", "'finished'"),
                said("the sprint 'S1'", "due", "'soon'"),
                said("the sprint 'S1'", "goal", "5"),
                said("meta", "sprints", "{'goal': 'g'}"),
                said("the release '1.0'", "state", "5"),
                said("the release '1.0'", "target", "'soon'"),
                said("the release '1.0'", "name", "1"),
                said("the component 'api'", "paths", "5"),
                said("the component 'api'", "review", "5"),
                said("the component 'api'", "label", "1"),
            ],
        ),
    ];
    for (meta, errors) in cases {
        let (found, warnings) = settings_said(&meta);
        assert_eq!(found, errors, "{meta}");
        // A sprint's start that is a text but no time, the vocabulary can do without
        let expected: Vec<String> = meta["sprints"]
            .as_array()
            .map(|_| vec![said("the sprint 'S1'", "start", "'soon'")])
            .unwrap_or_default();
        assert_eq!(warnings, expected, "{meta}");
    }
}

#[test]
fn sprints_releases_and_components_name_their_malformed_fields() {
    let meta = json!({
        "releases": [{"id": "1.0", "pr": {"number": "x"}, "released_at": "soon"}],
        "sprints": [{"id": "S1", "start": "soon", "release": "x y", "report": 5, "custom": 1}],
        "components": [{"id": "api", "custom": 1}]
    });
    assert_eq!(
        settings_said(&meta),
        (
            Vec::new(),
            vec![
                said("the sprint 'S1'", "start", "'soon'"),
                said("the sprint 'S1'", "release", "'x y'"),
                said("the sprint 'S1'", "report", "5"),
                said("the release '1.0'", "pr", "{'number': 'x'}"),
                said("the release '1.0'", "released_at", "'soon'"),
            ]
        )
    );
}

#[test]
fn what_the_task_list_holds_that_is_no_task_is_named() {
    let tasks = record(&json!({}), &json!([{"id": "T-1"}, 5, "x", null]));
    assert_eq!(
        warnings_of(|w| check_task_list(&tasks, w)),
        [
            said("the task file", "tasks", "5"),
            said("the task file", "tasks", "'x'"),
            said("the task file", "tasks", "None"),
        ]
    );
}

#[test]
fn a_task_names_its_malformed_fields_its_required_ones_as_errors() {
    let task = typed_task(
        "T-1",
        &json!({"created_at": 5, "status": 5, "custom": 1, "pr": {"url": "u"}, "labels": "a", "number": "7"}),
    );
    let (mut errors, mut warnings) = (Vec::new(), Vec::new());
    check_task("T-1", &task, &["status"], &mut errors, &mut warnings);
    assert_eq!(errors, [said("T-1", "status", "5")]);
    assert_eq!(
        warnings,
        [
            said("T-1", "created_at", "5"),
            said("T-1", "pr", "{'url': 'u'}"),
            said("T-1", "labels", "'a'"),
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
