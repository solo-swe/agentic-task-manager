//! A project opened from a folder in it, a test's own (outside git): its settings, root, version control and
//! maintenance, a malformed task file read tolerantly, and a settings file it can't work with refused.

use atm_common::TASK_DIR;
use atm_db::ProjectSettings;

use super::Project;
use crate::test_dir::TestDir;

fn project_folder() -> TestDir {
    let dir = TestDir::new();
    std::fs::create_dir_all(dir.path().join(TASK_DIR)).unwrap();
    dir
}

#[test]
fn a_project_opened_from_its_folder_is_json_git_on_git() {
    let dir = project_folder();
    let deep = dir.path().join("src/lib");
    std::fs::create_dir_all(&deep).unwrap();
    let project = Project::open(&deep).unwrap();
    assert_eq!(
        project.root(),
        Some(dir.path()),
        "found above where it was opened"
    );
    assert_eq!(project.settings(), Some(&ProjectSettings::default()));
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
        Project::open(dir.path())
            .unwrap()
            .store()
            .list_tasks()
            .is_err()
    );
    let tolerant = Project::open_tolerant(dir.path()).unwrap();
    assert_eq!(tolerant.store().list_tasks().unwrap().len(), 0);
}

#[test]
fn a_store_or_version_control_atm_doesnt_know_is_refused_on_open() {
    let dir = project_folder();
    let settings = dir.path().join(TASK_DIR).join("settings.json");
    std::fs::write(&settings, r#"{"store": "cloud"}"#).unwrap();
    assert!(Project::open(dir.path()).is_err());
    std::fs::write(&settings, r#"{"vcs": "svn"}"#).unwrap();
    assert!(Project::open(dir.path()).is_err());
}

#[test]
fn a_project_without_a_folder_joins_no_workspace() {
    let project = Project::with_store(Box::new(atm_db::MemoryStore::without_data()));
    let refused = project.join_default_workspace().unwrap_err();
    assert_eq!(
        refused.to_string(),
        "a project without a folder joins no workspace"
    );
    // The hook's way in never fails
    project.join_default_workspace_if_needed();
}
