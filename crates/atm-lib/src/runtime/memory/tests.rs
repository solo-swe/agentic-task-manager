//! An atm of memory parts: the workspaces and projects it is given, in order, each memory project its own however
//! many workspaces list one by the same ID, a folder's opened from the folder; its clock, environment and state folder.

use std::path::Path;

use atm_common::{Instant, TASK_DIR, Task};
use serde_json::{Map, json};

use super::MemoryRuntime;
use atm_common::WorkspaceId;
use atm_common::test_dir::TestDir;
use atm_db::MemoryStore;

/// Task data holding the one task `id`.
fn holding(id: &str) -> MemoryStore {
    let task = serde_json::from_value::<Task>(json!({"id": id, "name": id})).expect("a task");
    MemoryStore::new(vec![task], Vec::new(), &Map::new()).expect("task data")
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
        .filter_map(|t| t.id().map(ToString::to_string))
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
fn its_workspaces_kept_in_its_state_folder_are_the_files_there_listing_none_of_its_projects() {
    let dir = TestDir::new();
    let work = WorkspaceId::parse("work").expect("a workspace ID");
    let runtime = MemoryRuntime::of(holding("T-1"))
        .with_state_dir(dir.path())
        .keeping_workspaces_in_state_folder();
    assert_eq!(runtime.workspaces().default_workspace().entries(), []);
    assert!(
        runtime
            .runtime()
            .workspace_store()
            .create(&work)
            .expect("made")
    );
    assert!(
        runtime.runtime().workspace_store().exists(&work),
        "kept for the next runtime"
    );
    assert!(
        dir.path().join("state").is_dir(),
        "written to its state folder"
    );
    assert!(
        !MemoryRuntime::default()
            .with_state_dir(dir.path())
            .runtime()
            .workspace_store()
            .exists(&work),
        "workspaces in memory don't read them"
    );
    assert_eq!(
        runtime
            .open("p1")
            .store()
            .record()
            .expect("its record")
            .tasks()
            .len(),
        1,
        "its project still opened"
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
        .map(|e| {
            (
                e.id().map(ToString::to_string).unwrap_or_default(),
                e.path().to_string(),
            )
        })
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
    let runtime = MemoryRuntime::of(holding("T-1"));
    // Changed through a copy of the atm, as a command changes it
    runtime
        .clone()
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
fn version_control_is_given_to_the_project_of_the_workspace_named() {
    let object = |text: &str| atm_common::ObjectId::parse(&text.repeat(40)).unwrap();
    let at = |head: &str| {
        let mut git = atm_vcs::MockVersionControl::new();
        git.expect_head().return_const(Some(object(head)));
        atm_vcs::Vcs::new(std::sync::Arc::new(git))
    };
    let runtime = MemoryRuntime::of(holding("T-1"))
        .listing("work", "p1", holding("W-1"))
        .with_vcs("p1", at("a"))
        .with_vcs_in("work", "p1", at("b"));
    let head = |project: &crate::Project| project.vcs().and_then(|v| v.head());
    assert_eq!(head(&runtime.open("p1")), Some(object("a")));
    let work = runtime
        .workspaces()
        .get(&super::workspace_named("work"))
        .expect("the workspace")
        .member(&super::project_named("p1"))
        .and_then(|m| m.project())
        .expect("work's p1");
    assert_eq!(head(&work), Some(object("b")), "work's own");
}

#[test]
#[should_panic(expected = "a project in memory")]
fn version_control_for_a_project_the_workspace_doesnt_list_fails_the_test() {
    let git = atm_vcs::Vcs::new(std::sync::Arc::new(atm_vcs::MockVersionControl::new()));
    let _ = MemoryRuntime::of(holding("T-1")).with_vcs_in("work", "p1", git);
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
