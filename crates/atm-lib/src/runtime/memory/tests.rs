//! An atm of memory parts: the workspaces and projects it is given, in order, each memory project its own however
//! many workspaces list one by the same ID, a folder's opened from the folder; its clock, environment and state folder.

use std::path::Path;

use atm_common::{Instant, TASK_DIR, Task};
use serde_json::{Map, json};

use super::MemoryRuntime;
use crate::schemes::MemoryProject;
use atm_common::test_dir::TestDir;
use atm_db::MemoryStore;

/// A project in memory holding the one task `id`.
fn holding(id: &str) -> MemoryProject {
    let task = Task::from_value(json!({"id": id, "name": id})).expect("a task");
    MemoryProject::new(MemoryStore::new(vec![task], Vec::new(), &Map::new()).expect("task data"))
}

/// The task IDs of `default`'s or `workspace`'s project `id`.
fn task_ids(runtime: &MemoryRuntime, workspace: &str, id: &str) -> Vec<String> {
    let workspaces = runtime.workspaces();
    let found = workspaces
        .get(&super::workspace_named(workspace))
        .expect("the workspace");
    let project = found
        .member(&super::project_named(id))
        .and_then(|m| m.project())
        .expect("the project");
    project
        .store()
        .record()
        .expect("its record")
        .tasks()
        .iter()
        .filter_map(|t| t.id().map(str::to_owned))
        .collect()
}

#[test]
fn by_default_it_has_default_listing_nothing_at_its_time_with_no_state_folder() {
    let runtime = MemoryRuntime::default();
    let workspaces = runtime.workspaces();
    assert_eq!(workspaces.ids(), ["default"]);
    assert_eq!(workspaces.default_workspace().entries(), []);
    assert_eq!(runtime.runtime().clock().now(), MemoryRuntime::NOW);
    assert_eq!(MemoryRuntime::NOW.to_string(), "2026-05-01T08:00:30Z");
    assert!(!runtime.runtime().config().state_dir().exists());
    let other = Instant::from_unix_seconds(42);
    assert_eq!(
        MemoryRuntime::default().at(other).runtime().clock().now(),
        other,
        "its clock set"
    );
}

#[test]
fn its_state_folder_is_one_in_the_folder_a_test_gives() {
    let dir = TestDir::new();
    let runtime = MemoryRuntime::default().with_state_dir(dir.path());
    assert_eq!(
        runtime.runtime().config().state_dir(),
        dir.path().join("state")
    );
}

#[test]
fn each_workspace_lists_its_projects_in_order_each_its_own_under_the_same_id() {
    let runtime = MemoryRuntime::of(holding("T-1"))
        .listing("default", "p2", holding("T-2"))
        .listing("work", "p1", holding("W-1"))
        .with_workspace("empty")
        .with_workspace("work");
    let workspaces = runtime.workspaces();
    // In the store's order (default first), whatever order they were given in
    assert_eq!(workspaces.ids(), ["default", "empty", "work"]);
    let listed: Vec<(String, String)> = workspaces
        .default_workspace()
        .entries()
        .iter()
        .map(|e| (e.id().unwrap_or_default().into(), e.path().to_string()))
        .collect();
    assert_eq!(
        listed,
        [
            ("p1".into(), "memory:default.p1".into()),
            ("p2".into(), "memory:default.p2".to_string())
        ]
    );
    assert_eq!(task_ids(&runtime, "default", "p1"), ["T-1"]);
    assert_eq!(task_ids(&runtime, "default", "p2"), ["T-2"]);
    assert_eq!(task_ids(&runtime, "work", "p1"), ["W-1"], "work's own p1");
    let empty = workspaces
        .get(&super::workspace_named("empty"))
        .expect("made");
    assert_eq!(empty.entries(), []);
}

#[test]
fn a_memory_project_is_one_however_often_it_is_opened() {
    let shared = holding("T-1");
    let runtime = MemoryRuntime::of(shared.clone());
    // Changed through another atm listing the same project
    MemoryRuntime::of(shared.clone())
        .open("p1")
        .change(|work| {
            work.tasks().clear();
            Ok(())
        })
        .expect("changed");
    assert!(
        task_ids(&runtime, "default", "p1").is_empty(),
        "the test's change seen"
    );
}

#[test]
fn a_folders_project_is_opened_from_the_folder() {
    let dir = TestDir::new();
    dir.with_file(
        &format!("app/{TASK_DIR}/tasks.json"),
        json!({"meta": {}, "tasks": [{"id": "F-1", "name": "In a folder"}]}).to_string(),
    );
    let folder = dir.path().join("app");
    let runtime = MemoryRuntime::default().listing_folder("default", "app", Path::new(&folder));
    assert_eq!(
        runtime.workspaces().default_workspace().entries()[0].path(),
        folder.to_string_lossy()
    );
    assert_eq!(task_ids(&runtime, "default", "app"), ["F-1"]);
}

#[test]
fn a_member_of_default_is_found_by_its_id() {
    assert!(
        MemoryRuntime::of(holding("T-1"))
            .member("p1")
            .project()
            .is_ok()
    );
}

#[test]
#[should_panic(expected = "the project")]
fn a_member_default_doesnt_list_fails_the_test() {
    let _ = MemoryRuntime::of(holding("T-1")).member("p9");
}

#[test]
#[should_panic(expected = "a workspace ID")]
fn a_workspace_id_that_isnt_one_fails_the_test() {
    let _ = MemoryRuntime::default().with_workspace("../x");
}
