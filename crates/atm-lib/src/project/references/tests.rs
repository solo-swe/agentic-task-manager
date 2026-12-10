//! How a project's tasks are named, on the in-memory store: references resolved in a keys-format file and one from
//! before task keys, a working task told from an archived one, dependencies (another project's looked up in a test's
//! own empty state folder), and the key a task is handed on by.

use atm_common::Task;
use atm_db::MemoryStore;
use serde_json::{Value, json};

use super::Project;
use crate::foreign::TestStateFolder;
use atm_common::test_dir::TestDir;

const ONE: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8001";
const TWO: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8002";
/// A task of no project here
const ELSEWHERE: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8099";

fn tasks(list: &Value) -> Vec<Task> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|t| atm_common::Task::from_value(t.clone()).unwrap())
        .collect()
}

/// ATM-1 working (alias ATM-7), ATM-2 archived
fn keyed() -> Project {
    let meta = json!({"format": 2, "key": "ATM", "next_number": 3});
    let working =
        json!([{"id": ONE, "number": 1, "aliases": ["ATM-7"], "name": "one", "status": "todo"}]);
    let archived = json!([{"id": TWO, "number": 2, "name": "two", "status": "done"}]);
    Project::new(Box::new(
        MemoryStore::new(tasks(&working), tasks(&archived), meta.as_object().unwrap()).unwrap(),
    ))
}

/// T-1 working, T-2 archived, before task keys
fn legacy() -> Project {
    let working = json!([{"id": "T-1", "name": "one", "status": "todo"}]);
    let archived = json!([{"id": "T-2", "name": "two", "status": "done"}]);
    Project::new(Box::new(
        MemoryStore::new(tasks(&working), tasks(&archived), &serde_json::Map::new()).unwrap(),
    ))
}

#[test]
fn a_key_an_alias_a_uuid_or_an_old_draft_mark_resolve_to_the_stored_id() {
    let project = keyed();
    for reference in ["ATM-1", "atm-1", "~ATM-1", "ATM-7", ONE] {
        assert_eq!(project.resolve_task(reference).unwrap(), ONE, "{reference}");
    }
    assert_eq!(project.resolve_task("ATM-2").unwrap(), TWO, "archived too");
    assert!(project.resolve_task("ATM-9").is_err());
    assert_eq!(
        project
            .resolve_tasks(&["ATM-1".into(), "ATM-2".into()])
            .unwrap(),
        [ONE, TWO]
    );
    assert!(
        project
            .resolve_tasks(&["ATM-1".into(), "ATM-9".into()])
            .is_err()
    );
}

#[test]
fn before_task_keys_a_reference_is_the_id_as_it_is() {
    assert_eq!(legacy().resolve_task("T-9").unwrap(), "T-9");
    assert_eq!(legacy().resolve_task("~T-1").unwrap(), "T-1");
}

#[test]
fn a_working_task_is_told_from_an_archived_one_and_one_there_isnt() {
    for (project, working, archived) in [(keyed(), "ATM-1", "ATM-2"), (legacy(), "T-1", "T-2")] {
        assert!(project.working_task(working).is_ok(), "{working}");
        let refused = project.working_task(archived).unwrap_err().to_string();
        assert!(refused.contains("archived"), "{refused}");
    }
    let missing = legacy().working_task("T-9").unwrap_err().to_string();
    assert!(!missing.contains("archived"), "{missing}");
}

#[test]
fn a_dependency_here_resolves_as_a_task_does() {
    let state = TestDir::new();
    let _folder = TestStateFolder::at(state.path());
    assert_eq!(keyed().resolve_dependency(" ATM-1 ").unwrap(), ONE);
    assert_eq!(
        keyed()
            .resolve_dependencies(&["ATM-7".into(), "ATM-2".into()])
            .unwrap(),
        [ONE, TWO]
    );
    // Before task keys an unknown one is the ID, as for a task
    assert_eq!(legacy().resolve_dependency("T-9").unwrap(), "T-9");
}

#[test]
fn a_dependency_no_registered_project_has_is_refused() {
    let state = TestDir::new();
    let _folder = TestStateFolder::at(state.path());
    let project = keyed();
    // Another project's task by its reference, its UUID, or a key with another prefix: none registered
    let reference = format!("other:{ELSEWHERE}");
    assert_eq!(
        project
            .resolve_dependency(&reference)
            .unwrap_err()
            .to_string(),
        format!("no task {reference} among your registered projects")
    );
    assert!(project.resolve_dependency(ELSEWHERE).is_err());
    assert!(project.resolve_dependency("LFB-1").is_err());
    assert!(project.resolve_dependency("ATM-9").is_err());
}

#[test]
fn a_task_is_handed_on_by_its_key_or_before_task_keys_its_id() {
    let project = keyed();
    let task = project.store().get_task(ONE).unwrap().unwrap().clone();
    assert_eq!(
        (project.task_key(&task), project.task_label(&task)),
        ("ATM-1".into(), "ATM-1".into())
    );
    let project = legacy();
    let task = project.store().get_task("T-1").unwrap().unwrap().clone();
    assert_eq!(project.task_label(&task), "T-1");
    assert_eq!(
        project.task_key(&atm_common::Task::new()),
        "",
        "a task without an ID"
    );
}
