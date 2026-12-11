//! A task file's text checked as every command checks it, strictly or tolerantly for the dashboard, and the last task
//! with an ID.

mod folders;

use serde_json::{Value, json};

use super::{TaskFile, checked_tasks, last_with_id, record_of, task_document, tolerant_tasks};
use crate::interface::Problems;
use atm_common::{Result, Task, TaskId};

/// A task file's text as read: none when it isn't JSON
fn read(text: &str) -> Option<Value> {
    serde_json::from_str(text).ok()
}

/// The task file `text`, checked as `load_tasks` checks it
fn checked(text: &str) -> Result<TaskFile> {
    checked_tasks(task_document(read(text), "tasks.json")?, "tasks.json")
}

fn error(text: &str) -> String {
    checked(text).unwrap_err().to_string()
}

fn tolerant(text: &str) -> Result<(TaskFile, Problems)> {
    tolerant_tasks(task_document(read(text), "tasks.json")?, "tasks.json")
}

#[test]
fn a_task_file_keeps_its_tasks_and_their_fields_in_order() {
    let loaded = checked(r#"{"tasks": [{"id": "T-2", "z": 1, "a": 2}, {"id": "T-1"}]}"#).unwrap();
    let ids: Vec<Option<&str>> = loaded.tasks().map(|t| t.id().map(TaskId::as_str)).collect();
    assert_eq!(ids, [Some("T-2"), Some("T-1")]);
    assert_eq!(
        serde_json::to_string(loaded.tasks().next().unwrap()).unwrap(),
        r#"{"id":"T-2","z":1,"a":2}"#
    );
}

#[test]
fn a_file_that_isnt_a_task_file_is_refused() {
    for text in ["[]", "{\"tasks\": {}}", "not json", "{\"meta\": {}}"] {
        assert_eq!(
            error(text),
            "tasks.json is not a valid task file (expected an object with a 'tasks' list)",
            "{text}"
        );
    }
}

/// What the checks let through is a record; a document they would have refused, given anyway, is still refused
#[test]
fn a_record_is_made_of_a_checked_document_only() {
    assert!(record_of(json!({"tasks": [{"id": "T-1"}]}), "tasks.json").is_ok());
    assert_eq!(
        record_of(json!({"tasks": {}}), "tasks.json")
            .unwrap_err()
            .to_string(),
        "tasks.json is not a valid task file (expected an object with a 'tasks' list)"
    );
}

#[test]
fn a_malformed_task_stops_every_command() {
    assert!(
        error(r#"{"tasks": [{"id": "T-1"}, {"name": "x"}]}"#)
            .ends_with(": task #2 isn't a task (an object with an \"id\"); run atm doctor")
    );
    assert!(error(r#"{"tasks": [{"id": "T 1"}]}"#).ends_with(
        ": the task ID 'T 1' has characters atm doesn't allow (letters, digits, '.', '_' and '-' only): fix it in \
         the file, then run atm doctor"
    ));
    assert!(
        error(r#"{"tasks": [{"id": "T-1", "dependencies": "T-2"}]}"#)
            .ends_with(": T-1's dependencies aren't a list of IDs; run atm doctor")
    );
}

/// Read tolerantly, those tasks are shown with what is wrong with each: an ID atm doesn't allow, and dependencies that
/// aren't a list of IDs, shown with those that can be read (none when they aren't a list at all)
#[test]
fn a_malformed_task_is_shown_tolerantly_with_what_is_wrong() {
    let (file, problems) = tolerant(
        r#"{"tasks": [
            {"id": "T 1"},
            {"id": "T-2", "dependencies": ["T-1", 3]},
            {"id": "T-3", "dependencies": "T-2"}
        ]}"#,
    )
    .unwrap();
    let deps: Vec<Value> = file
        .tasks()
        .map(|t| json!(t).get("dependencies").cloned().unwrap_or(Value::Null))
        .collect();
    assert_eq!(deps, [Value::Null, json!(["T-1"]), json!([])]);
    let lists = "its dependencies aren't a list of task IDs (shown with the IDs that can be read)";
    assert_eq!(
        problems.tasks,
        [
            (
                "T 1".to_owned(),
                vec![
                    "the ID 'T 1' has characters atm doesn't allow (letters, digits, '.', '_' and '-')"
                        .to_owned()
                ]
            ),
            ("T-2".to_owned(), vec![lists.to_owned()]),
            ("T-3".to_owned(), vec![lists.to_owned()]),
        ]
        .into_iter()
        .collect()
    );
}

#[test]
fn a_newer_format_is_refused_saying_to_upgrade() {
    let message = error(r#"{"meta": {"format": 3}, "tasks": []}"#);
    assert!(
        message.ends_with(
            " is format 3, written by a newer atm (this one reads formats up to 2): upgrade atm to work on this \
             project"
        ),
        "{message}"
    );
    assert!(
        error(r#"{"meta": {"format": "2"}, "tasks": []}"#)
            .ends_with(": meta.format must be a whole number (1 or 2); run atm doctor")
    );
    // Shown on the dashboard neither
    assert!(tolerant(r#"{"meta": {"format": 3}, "tasks": []}"#).is_err());
}

#[test]
fn a_keys_format_file_holds_uuids_numbers_and_the_projects_short_name() {
    let uuid = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8091";
    let good = format!(
        r#"{{"meta": {{"format": 2, "key": "ATM"}}, "tasks": [{{"id": "{uuid}", "number": 527, "key_final": true, "aliases": ["T-527"]}}]}}"#
    );
    let loaded = checked(&good).unwrap();
    assert_eq!(loaded.tasks().next().unwrap().number(), Some(527));
    // An old key_final, whatever it holds, is ignored (ADR-009)
    let old = format!(
        r#"{{"meta": {{"format": 2, "key": "ATM"}}, "tasks": [{{"id": "{uuid}", "number": 1, "key_final": "yes"}}]}}"#
    );
    assert!(checked(&old).is_ok());

    assert!(
        error(r#"{"meta": {"format": 2, "key": "ATM"}, "tasks": [{"id": "T-1", "number": 1}]}"#)
            .ends_with(": task T-1: its id isn't a UUID (a format-2 file stores tasks by UUID); run atm doctor")
    );
    for (task, problem) in [
        (
            format!(r#"{{"id": "{uuid}"}}"#),
            "it has no number (a whole number of at least 1)",
        ),
        (
            format!(r#"{{"id": "{uuid}", "number": 0}}"#),
            "it has no number (a whole number of at least 1)",
        ),
        (
            format!(r#"{{"id": "{uuid}", "number": 1, "aliases": "T-1"}}"#),
            "its aliases aren't a list of keys",
        ),
    ] {
        let message = error(&format!(
            r#"{{"meta": {{"format": 2, "key": "ATM"}}, "tasks": [{task}]}}"#
        ));
        assert!(
            message.ends_with(&format!(": task {uuid}: {problem}; run atm doctor")),
            "{message}"
        );
    }
    assert!(error(r#"{"meta": {"format": 2}, "tasks": []}"#).ends_with(
        ": meta.key, the project's short name its tasks' keys start with, is missing; run atm doctor"
    ));
    assert!(
        error(r#"{"meta": {"format": 2, "key": "TaskMan"}, "tasks": []}"#).ends_with(
            ": meta.key 'TaskMan' isn't a short name (3 to 6 letters and digits); run atm doctor"
        )
    );
    // A legacy file is read as before: its IDs needn't be UUIDs, nor have numbers
    assert!(checked(r#"{"tasks": [{"id": "T-1"}]}"#).is_ok());
}

#[test]
fn a_keys_format_files_problems_are_shown_not_refused_on_the_dashboard() {
    let (loaded, problems) =
        tolerant(r#"{"meta": {"format": 2}, "tasks": [{"id": "T-1"}]}"#).unwrap();
    assert_eq!(loaded.tasks().count(), 1);
    assert_eq!(
        problems.tasks["T-1"],
        ["its id isn't a UUID (a format-2 file stores tasks by UUID)"]
    );
    assert!(
        problems
            .file
            .iter()
            .any(|p| p.starts_with("meta.key, the project's short name"))
    );
}

#[test]
fn an_unusable_vocabulary_stops_every_command() {
    assert_eq!(
        error(r#"{"meta": {"types": []}, "tasks": []}"#),
        "meta.types must be a non-empty list"
    );
}

#[test]
fn the_last_task_with_an_id_wins() {
    let tasks: Vec<Task> = [
        json!({"id": "T-1", "v": 1}),
        json!({"id": "T-2"}),
        json!({"id": "T-1", "v": 2}),
    ]
    .into_iter()
    .map(|task| serde_json::from_value(task).unwrap())
    .collect();
    let tid = |id: &str| TaskId::parse(id).unwrap();
    assert_eq!(
        json!(last_with_id(&tasks, &tid("T-1")).unwrap())["v"],
        json!(2)
    );
    assert_eq!(last_with_id(&tasks, &tid("T-9")), None);
    assert_eq!(last_with_id(&[], &tid("T-1")), None);
}
