//! The task folder's files in a test's own folder: the task file read strictly or tolerantly, none there yet, and the
//! archive read by ID, or missing.

use atm_common::TASK_DIR;
use serde_json::json;

use super::super::{last_with_id, load_archive, load_tasks, load_tasks_tolerant};
use crate::jsongit::paths::{Paths, find_paths};
use crate::test_support::outside_git;
use atm_common::test_dir::TestDir;

fn project(tasks: &str) -> (TestDir, Paths) {
    let dir = TestDir::new();
    std::fs::create_dir(dir.path().join(TASK_DIR)).unwrap();
    std::fs::write(dir.path().join(TASK_DIR).join("tasks.json"), tasks).unwrap();
    let paths = find_paths(dir.path(), &outside_git()).unwrap();
    (dir, paths)
}

#[test]
fn a_task_file_is_read_and_checked_strictly_or_tolerantly() {
    let (_dir, paths) = project(r#"{"tasks": [{"id": "T-1"}, {"name": "x"}]}"#);
    let error = load_tasks(&paths).unwrap_err().to_string();
    assert!(
        error.ends_with(": task #2 isn't a task (an object with an \"id\"); run atm doctor"),
        "{error}"
    );
    let (loaded, problems) = load_tasks_tolerant(&paths).unwrap();
    assert_eq!(loaded.tasks().count(), 1);
    assert_eq!(problems.file.len(), 1);
    let (_ok_dir, ok) = project(r#"{"tasks": [{"id": "T-1"}]}"#);
    assert_eq!(load_tasks(&ok).unwrap().tasks().count(), 1);
}

#[test]
fn no_task_file_says_how_to_make_one_and_one_not_json_isnt_a_task_file() {
    let dir = TestDir::new();
    let paths = find_paths(dir.path(), &outside_git()).unwrap();
    assert!(
        load_tasks(&paths)
            .unwrap_err()
            .to_string()
            .ends_with(". Run /atm-create-tasks first.")
    );
    assert!(load_tasks_tolerant(&paths).is_err());
    let (_bad_dir, bad) = project("not json");
    assert!(
        load_tasks(&bad).unwrap_err().to_string().ends_with(
            "tasks.json is not a valid task file (expected an object with a 'tasks' list)"
        )
    );
}

#[test]
fn the_archive_is_read_by_id_and_may_be_missing() {
    let (dir, paths) = project(r#"{"tasks": []}"#);
    assert_eq!(
        load_archive(&paths).unwrap(),
        Vec::<atm_common::Task>::new()
    );
    std::fs::write(
        dir.path().join(TASK_DIR).join("tasks-archive.json"),
        r#"{"tasks": [{"id": "T-1", "v": 1}, "junk", {"id": "T-1", "v": 2}]}"#,
    )
    .unwrap();
    let archive = load_archive(&paths).unwrap();
    assert_eq!(archive.len(), 2, "the entries that are objects, in order");
    let t1 = atm_common::TaskId::parse("T-1").unwrap();
    assert_eq!(json!(last_with_id(&archive, &t1).unwrap())["v"], json!(2));
    std::fs::write(dir.path().join(TASK_DIR).join("tasks-archive.json"), "[]").unwrap();
    assert!(
        load_archive(&paths)
            .unwrap_err()
            .to_string()
            .ends_with("is not a valid archive (expected an object with a 'tasks' list)")
    );
}
