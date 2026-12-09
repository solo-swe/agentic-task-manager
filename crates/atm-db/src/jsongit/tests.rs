//! The JSON-in-git store in a test's own task folder (outside git): read on first use, a change written as it changed
//! and refused whole when it can't be, the archive and the inbox written when a change moved something there, and a
//! read error the same on every ask.

use atm_common::{Error, TASK_DIR};
use serde_json::json;

use super::{JsonGitStore, claims, paths};
use crate::Store;
use crate::test_dir::TestDir;

fn task(stored: serde_json::Value) -> atm_common::Task {
    atm_common::Task::from_value(stored).expect("a task")
}

fn project_with(tasks: &str) -> (TestDir, JsonGitStore) {
    let dir = TestDir::new();
    let folder = dir.path().join(TASK_DIR);
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("tasks.json"), tasks).unwrap();
    let store = JsonGitStore::new(paths::find_paths(dir.path()).unwrap());
    (dir, store)
}

#[test]
fn the_store_reads_tasks_and_the_archive_on_first_use() {
    let (dir, store) = project_with(r#"{"tasks": [{"id": "T-2"}]}"#);
    let folder = dir.path().join(TASK_DIR);
    std::fs::write(
        folder.join("tasks-archive.json"),
        r#"{"tasks": [{"id": "T-1"}]}"#,
    )
    .unwrap();
    assert_eq!(store.list_tasks().unwrap().len(), 1);
    assert!(store.get_task("T-2").unwrap().is_some());
    assert!(store.get_task("T-1").unwrap().is_none());
    assert!(store.get_archived_task("T-1").unwrap().is_some());
    assert_eq!(store.vocabulary().unwrap().default_priority, "P2");
    assert_eq!(store.paths().tasks, folder.join("tasks.json"));
}

#[test]
fn a_change_writes_what_changed_and_the_store_reads_it_again() {
    let (_dir, mut store) = project_with("{\"tasks\": [{\"id\": \"T-1\"}]}");
    assert_eq!(store.list_tasks().unwrap().len(), 1);
    store
        .change(&mut |work| {
            work.tasks().push(task(json!({"id": "T-2"})));
            work.claims_store
                .insert("claims".into(), json!({"T-2": {"task": "T-2"}}));
            Ok(())
        })
        .unwrap();
    assert_eq!(store.list_tasks().unwrap().len(), 2);
    let text = std::fs::read_to_string(&store.paths().tasks).unwrap();
    assert_eq!(
        text,
        "{\n  \"tasks\": [\n    {\n      \"id\": \"T-1\"\n    },\n    {\n      \"id\": \"T-2\"\n    }\n  ]\n}\n"
    );
    assert_eq!(
        claims::read_store(store.paths())["claims"]["T-2"]["task"],
        "T-2"
    );
    assert!(
        !store.paths().dir.join(".lock").exists(),
        "the lock is released"
    );
}

/// ATM-674, audit R9: a claims store that can't be read stops a change before anything is written
#[test]
fn a_change_with_an_unreadable_claims_store_fails_and_writes_nothing() {
    let tasks = "{\"tasks\":[{\"id\":\"T-1\"}]}";
    let (_dir, mut store) = project_with(tasks);
    let file = claims::claims_store_path(store.paths());
    std::fs::write(&file, "{\"claims\": {").unwrap();
    let mut ran = false;
    let result = store.change(&mut |work| {
        ran = true;
        work.tasks().push(task(json!({"id": "T-2"})));
        Ok(())
    });
    assert!(result.unwrap_err().to_string().contains("can't be read"));
    assert!(!ran, "the change never ran");
    assert_eq!(
        std::fs::read_to_string(&store.paths().tasks).unwrap(),
        tasks
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{\"claims\": {");
}

#[test]
fn a_change_that_changes_nothing_leaves_the_file_as_it_was() {
    let (_dir, mut store) = project_with("{\"tasks\":[{\"id\":\"T-1\"}]}");
    store.change(&mut |_| Ok(())).unwrap();
    assert_eq!(
        std::fs::read_to_string(&store.paths().tasks).unwrap(),
        "{\"tasks\":[{\"id\":\"T-1\"}]}"
    );
    assert!(
        !claims::claims_store_path(store.paths()).exists(),
        "an unchanged claims store isn't written"
    );
}

#[test]
fn a_failed_change_writes_nothing_and_a_deferred_error_comes_after_the_write() {
    let (_dir, mut store) = project_with("{\"tasks\": []}");
    let error = store
        .change(&mut |work| {
            work.tasks().push(task(json!({"id": "T-1"})));
            Err(Error::failed("no"))
        })
        .unwrap_err();
    assert_eq!(error, Error::failed("no"));
    assert_eq!(store.list_tasks().unwrap().len(), 0);
    let error = store
        .change(&mut |work| {
            work.tasks().push(task(json!({"id": "T-1"})));
            work.defer(Error::failed("later"));
            Ok(())
        })
        .unwrap_err();
    assert_eq!(error, Error::failed("later"));
    assert_eq!(store.list_tasks().unwrap().len(), 1);
}

#[test]
fn a_move_into_the_archive_writes_the_archive() {
    let (_dir, mut store) = project_with("{\"tasks\": [{\"id\": \"T-1\", \"status\": \"done\"}]}");
    store
        .change(&mut |work| {
            let task = work.tasks().remove(0);
            work.moving_into_archive();
            work.archive()?.tasks_mut().push(task);
            Ok(())
        })
        .unwrap();
    assert_eq!(store.list_tasks().unwrap().len(), 0);
    assert!(store.get_archived_task("T-1").unwrap().is_some());
}

/// ATM-759: the inbox is read only when a change asks for it and written only when it changed; an item moved into
/// its archive is written there first; a store reads either back
#[test]
fn the_inbox_and_its_archive_are_written_when_a_change_changed_them() {
    let (_dir, mut store) = project_with("{\"tasks\": []}");
    store
        .change(&mut |work| {
            work.tasks().push(task(json!({"id": "T-1"})));
            Ok(())
        })
        .unwrap();
    assert!(
        !store.paths().inbox().exists(),
        "a change that didn't touch it writes none"
    );
    assert_eq!(
        store.inbox(false).unwrap(),
        atm_common::inbox::empty_inbox()
    );
    store
        .change(&mut |work| {
            let inbox = work.inbox()?;
            inbox["items"] = json!([{"id": "IN-1", "state": "discarded", "text": "x"}]);
            inbox["next"] = json!(2);
            Ok(())
        })
        .unwrap();
    assert_eq!(store.inbox(false).unwrap()["items"][0]["id"], "IN-1");
    // Moved into the archive: in it, and out of the inbox
    store
        .change(&mut |work| {
            let item = work.inbox()?["items"]
                .as_array_mut()
                .expect("a list")
                .remove(0);
            work.moving_into_inbox_archive();
            work.inbox_archive()?["items"]
                .as_array_mut()
                .expect("a list")
                .push(item);
            Ok(())
        })
        .unwrap();
    assert_eq!(store.inbox(false).unwrap()["items"], json!([]));
    assert_eq!(store.inbox(true).unwrap()["items"][0]["id"], "IN-1");
    assert!(store.paths().inbox_archive().is_file());
}

#[test]
fn an_inbox_that_isnt_one_is_refused_and_a_change_that_asks_for_it_writes_nothing() {
    let (_dir, mut store) = project_with("{\"tasks\": []}");
    std::fs::write(
        store.paths().inbox(),
        "{\"items\": [{\"id\": \"T-1\", \"state\": \"created\"}]}",
    )
    .unwrap();
    assert!(
        store
            .inbox(false)
            .unwrap_err()
            .to_string()
            .contains("no item ID")
    );
    let error = store
        .change(&mut |work| {
            work.tasks().push(task(json!({"id": "T-9"})));
            work.inbox().map(|_| ())
        })
        .unwrap_err();
    assert!(error.to_string().contains("inbox.json"), "{error}");
    assert!(store.get_task("T-9").unwrap().is_none(), "nothing written");
    std::fs::write(store.paths().inbox(), "not json").unwrap();
    assert!(
        store
            .inbox(false)
            .unwrap_err()
            .to_string()
            .contains("not valid JSON")
    );
}

#[test]
fn an_error_reading_is_the_same_on_every_ask() {
    let dir = TestDir::new();
    let store = JsonGitStore::new(paths::find_paths(dir.path()).unwrap());
    let first = store.list_tasks().unwrap_err();
    assert_eq!(store.get_task("T-1").unwrap_err(), first);
}
