//! Where the JSON store's files are, in a test's own folders outside git: the task folder's files of the project
//! found above where atm runs, and a task file left where an older atm kept it.

use std::fs;

use atm_common::inbox::{INBOX_ARCHIVE_FILE, INBOX_FILE};
use atm_common::{ARCHIVE_FILE, TASK_DIR, TASKS_FILE};

use super::{LegacyTaskFile, find_paths, legacy_files};
use crate::test_support::outside_git;
use atm_common::test_dir::TestDir;

#[test]
fn the_files_are_in_the_task_folder_of_the_project_above_where_atm_runs() {
    let project = TestDir::new();
    fs::create_dir_all(project.path().join(TASK_DIR)).unwrap();
    let deep = project.path().join("a/b");
    fs::create_dir_all(&deep).unwrap();
    let paths = find_paths(&deep, &outside_git()).unwrap();
    assert_eq!(
        fs::canonicalize(&paths.root).unwrap(),
        fs::canonicalize(project.path()).unwrap()
    );
    assert_eq!(paths.tasks, paths.root.join(TASK_DIR).join(TASKS_FILE));
    assert_eq!(paths.archive(), paths.dir.join(ARCHIVE_FILE));
    assert_eq!(paths.inbox(), paths.dir.join(INBOX_FILE));
    assert_eq!(paths.inbox_archive(), paths.dir.join(INBOX_ARCHIVE_FILE));
    assert_eq!(paths.folder().root(), paths.root);
}

/// The task folder's checks hold for the store's files too
#[cfg(unix)]
#[test]
fn a_task_folder_linked_elsewhere_has_no_files() {
    let project = TestDir::new();
    let elsewhere = TestDir::new();
    std::os::unix::fs::symlink(elsewhere.path(), project.path().join(TASK_DIR)).unwrap();
    assert!(find_paths(project.path(), &outside_git()).is_err());
}

#[test]
fn a_task_file_left_where_an_older_atm_kept_it_is_found_with_its_dashboard() {
    let project = TestDir::new();
    assert_eq!(legacy_files(project.path()), None);
    fs::write(project.path().join(TASKS_FILE), "{}").unwrap();
    assert_eq!(
        legacy_files(project.path()),
        Some(LegacyTaskFile {
            tasks: project.path().join(TASKS_FILE),
            dashboard: None
        })
    );
    // docs/ first, its dashboard beside it
    fs::create_dir_all(project.path().join("docs")).unwrap();
    fs::write(project.path().join("docs").join(TASKS_FILE), "{}").unwrap();
    fs::write(project.path().join("docs/tasks-dashboard.html"), "").unwrap();
    assert_eq!(
        legacy_files(project.path()),
        Some(LegacyTaskFile {
            tasks: project.path().join("docs").join(TASKS_FILE),
            dashboard: Some(project.path().join("docs/tasks-dashboard.html"))
        })
    );
}
