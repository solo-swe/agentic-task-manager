//! A project opened from a folder in it, a test's own (outside git): its settings, root, version control and
//! maintenance, a malformed task file read tolerantly, and a settings file it can't work with refused.

use std::path::Path;

use atm_common::test_dir::TestDir;
use atm_common::{Order, ProjectAddress, ProjectConfig, Result, TASK_DIR, WorkspaceId};

use super::Project;
use crate::runtime::MemoryRuntime;

fn project_folder() -> TestDir {
    let dir = TestDir::new();
    std::fs::create_dir_all(dir.path().join(TASK_DIR)).unwrap();
    dir
}

/// The project at or above `folder`, opened by an atm of memory parts whose state folder is in `dir` (`tolerant` as
/// asked).
fn open(dir: &TestDir, folder: &Path, tolerant: bool) -> Result<Project> {
    MemoryRuntime::default()
        .with_state_dir(dir.path())
        .runtime()
        .open_project(&ProjectAddress::of_folder(folder), tolerant)
}

#[test]
fn a_project_opened_from_its_folder_is_json_git_on_git() {
    let dir = project_folder();
    let deep = dir.path().join("src/lib");
    std::fs::create_dir_all(&deep).unwrap();
    let project = open(&dir, &deep, false).unwrap();
    assert_eq!(
        project.root(),
        Some(dir.path()),
        "found above where it was opened"
    );
    // No config file: the defaults, at its root
    assert_eq!(project.config(), &ProjectConfig::default().at(dir.path()));
    assert!(project.vcs().is_some() && project.store_maintenance().is_some());
}

#[test]
fn a_malformed_task_file_is_refused_unless_read_tolerantly() {
    let dir = project_folder();
    std::fs::write(
        dir.path().join(TASK_DIR).join("tasks.json"),
        r#"{"meta": {}, "tasks": [1]}"#,
    )
    .unwrap();
    assert!(
        open(&dir, dir.path(), false)
            .unwrap()
            .store()
            .list_tasks()
            .is_err()
    );
    let tolerant = open(&dir, dir.path(), true).unwrap();
    assert_eq!(tolerant.store().list_tasks().unwrap().len(), 0);
}

#[test]
fn a_store_or_version_control_atm_doesnt_know_is_refused_on_open() {
    let dir = project_folder();
    let config = dir.path().join(TASK_DIR).join(atm_db::open::CONFIG_FILE);
    std::fs::write(&config, "store = cloud\n").unwrap();
    assert!(open(&dir, dir.path(), false).is_err());
    std::fs::write(&config, "vcs = svn\n").unwrap();
    assert!(open(&dir, dir.path(), false).is_err());
}

/// A project in a folder joins `default` in its state folder, by its own ID when it has one, listed; joining again,
/// or the hook's way in, keeps it once
#[test]
fn a_project_in_a_folder_joins_the_default_workspace_once() {
    let dir = project_folder();
    std::fs::write(
        dir.path().join(TASK_DIR).join("tasks.json"),
        r#"{"meta": {"id": "app-id", "project": "App"}, "tasks": []}"#,
    )
    .unwrap();
    let project = open(&dir, dir.path(), false).unwrap();
    assert_eq!(
        project.join_default_workspace().unwrap(),
        ("app-id".to_owned(), true)
    );
    project.join_default_workspace_if_needed();
    assert_eq!(
        project.join_default_workspace().unwrap(),
        ("app-id".to_owned(), true)
    );
    let listed = project
        .runtime()
        .workspace_store()
        .projects(&WorkspaceId::default_workspace(), Order::Display);
    assert_eq!(listed.len(), 1);
}

#[test]
fn a_project_without_a_folder_joins_no_workspace() {
    let project = MemoryRuntime::of(atm_db::MemoryStore::without_data()).open("p1");
    let refused = project.join_default_workspace().unwrap_err();
    assert_eq!(
        refused.to_string(),
        "a project without a folder joins no workspace"
    );
    // The hook's way in never fails
    project.join_default_workspace_if_needed();
}
