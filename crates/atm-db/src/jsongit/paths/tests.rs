use std::fs;

use atm_common::inbox::{INBOX_ARCHIVE_FILE, INBOX_FILE};
use atm_common::{ARCHIVE_FILE, TASK_DIR, TASKS_FILE};

use super::{LegacyTaskFile, legacy_files, paths_at};
use crate::test_support::outside_git;
use atm_common::test_dir::TestDir;

#[test]
fn the_files_are_in_the_task_folder_at_the_projects_root() {
    let project = TestDir::new();
    fs::create_dir_all(project.path().join(TASK_DIR)).unwrap();
    let paths = paths_at(project.path(), &outside_git()).unwrap();
    assert_eq!(paths.root, project.path());
    assert_eq!(paths.tasks, paths.root.join(TASK_DIR).join(TASKS_FILE));
    assert_eq!(paths.archive(), paths.dir.join(ARCHIVE_FILE));
    assert_eq!(paths.inbox(), paths.dir.join(INBOX_FILE));
}

#[cfg(unix)]
#[test]
fn a_task_folder_linked_elsewhere_has_no_files() {
    let project = TestDir::new();
    let elsewhere = TestDir::new();
    std::os::unix::fs::symlink(elsewhere.path(), project.path().join(TASK_DIR)).unwrap();
    assert!(paths_at(project.path(), &outside_git()).is_err());
}

#[cfg(unix)]
#[test]
fn a_store_file_linked_elsewhere_is_refused() {
    use std::os::unix::fs::symlink;
    let elsewhere = TestDir::new();
    for name in [
        TASKS_FILE,
        ARCHIVE_FILE,
        INBOX_FILE,
        INBOX_ARCHIVE_FILE,
        ".gitattributes",
    ] {
        let one = TestDir::new();
        let dir = one.path().join(TASK_DIR);
        fs::create_dir(&dir).unwrap();
        symlink(elsewhere.path().join("x"), dir.join(name)).unwrap();
        let error = paths_at(one.path(), &outside_git())
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(name)
                && error.ends_with("is a symlink; atm reads and writes only regular files there"),
            "{name}: {error}"
        );
    }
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
