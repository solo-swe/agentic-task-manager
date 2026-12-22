//! The task folder's check, in a test's own folders: one not there yet passes, one linked elsewhere or reached through
//! a link outside the project is refused.

use std::fs;

use atm_common::TASK_DIR;
use atm_common::test_dir::TestDir;

use super::check_task_folder;

#[test]
fn a_task_folder_not_there_yet_passes_its_checks() {
    let project = TestDir::new();
    assert!(check_task_folder(project.path(), &project.path().join(TASK_DIR)).is_ok());
}

#[cfg(unix)]
#[test]
fn a_symlinked_task_folder_is_refused() {
    use std::os::unix::fs::symlink;
    let project = TestDir::new();
    let elsewhere = TestDir::new();
    symlink(elsewhere.path(), project.path().join(TASK_DIR)).unwrap();
    let error = check_task_folder(project.path(), &project.path().join(TASK_DIR)).unwrap_err();
    assert!(
        error
            .to_string()
            .ends_with("is a symlink; atm works only on a real folder inside the project")
    );
}

#[cfg(unix)]
#[test]
fn a_task_folder_reached_through_a_linked_parent_outside_the_project_is_refused() {
    use std::os::unix::fs::symlink;
    let project = TestDir::new();
    let elsewhere = TestDir::new();
    fs::create_dir_all(elsewhere.path().join(TASK_DIR)).unwrap();
    symlink(elsewhere.path(), project.path().join("linked")).unwrap();
    let error = check_task_folder(
        project.path(),
        &project.path().join("linked").join(TASK_DIR),
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("leads outside the project"),
        "{error}"
    );
}
