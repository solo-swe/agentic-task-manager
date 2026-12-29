use atm_common::test_dir::TestDir;
use atm_common::{FakeProcesses, TASK_DIR};
use serde_json::{Value, json};

use super::{item_uuid, rewrite_inbox};
use crate::jsongit::files::read_json;
use crate::jsongit::migrate::{describe_migration, migrate};
use crate::jsongit::paths::{Paths, paths_at};
use crate::test_support::outside_git;

const TASKS: &str = r#"{"meta": {"format": 2, "key": "ATM", "id": "p-1"}, "tasks": []}"#;

fn project(tasks: &str) -> (TestDir, Paths) {
    let dir = TestDir::new();
    std::fs::create_dir(dir.path().join(TASK_DIR)).unwrap();
    std::fs::write(dir.path().join(TASK_DIR).join("tasks.json"), tasks).unwrap();
    let paths = paths_at(dir.path(), &outside_git()).unwrap();
    (dir, paths)
}

fn write(dir: &TestDir, file: &str, value: &Value) {
    std::fs::write(dir.path().join(TASK_DIR).join(file), value.to_string()).unwrap();
}

fn read(dir: &TestDir, file: &str) -> Value {
    read_json(&dir.path().join(TASK_DIR).join(file)).unwrap()
}

fn item(id: &str, state: &str) -> Value {
    json!({"id": id, "text": format!("{id}'s text"), "state": state, "created_at": "2026-11-24T09:00:00Z",
           "created_by": "Ana", "decided_at": "2026-11-25T09:00:00Z", "reason": "Not now"})
}

#[test]
fn the_inbox_and_its_archive_become_the_collections_task_files() {
    let (dir, paths) = project(TASKS);
    write(
        &dir,
        "inbox.json",
        &json!({"version": 1, "next": 4, "items": [item("IN-3", "created")]}),
    );
    write(
        &dir,
        "inbox-archive.json",
        &json!({"version": 1, "next": 6, "items": [item("IN-5", "discarded")]}),
    );
    let (files, count) = rewrite_inbox(&paths).unwrap().expect("rewritten");
    assert_eq!(count, 2);
    assert_eq!(files.len(), 2);
    let working = read(&dir, "inbox.json");
    assert_eq!(
        working["meta"],
        json!({"collection": "inbox", "format": 2, "next_number": 6, "key": "ATM"})
    );
    assert_eq!(working["tasks"][0]["id"], item_uuid("p-1", "IN-3"));
    assert_eq!(working["tasks"][0]["number"], 3);
    assert_eq!(working["tasks"][0]["status"], "created");
    let archive = read(&dir, "inbox-archive.json");
    assert_eq!(archive["meta"], json!({"collection": "inbox"}));
    assert_eq!(archive["tasks"][0]["number"], 5);
    assert_eq!(archive["tasks"][0]["status"], "discarded");
    assert_eq!(archive["tasks"][0]["notes"][0]["text"], "Not now");
    assert_eq!(rewrite_inbox(&paths).unwrap(), None);
}

#[test]
fn a_project_without_keys_gets_an_inbox_without_them() {
    let (dir, paths) = project(r#"{"tasks": []}"#);
    write(
        &dir,
        "inbox.json",
        &json!({"version": 1, "next": 2, "items": [item("IN-1", "created")]}),
    );
    rewrite_inbox(&paths).unwrap().expect("rewritten");
    let working = read(&dir, "inbox.json");
    assert_eq!(
        working["meta"],
        json!({"collection": "inbox", "next_number": 2})
    );
    assert_eq!(working["tasks"][0]["number"], 1);
}

#[test]
fn without_inbox_files_there_is_nothing_to_rewrite() {
    let (dir, paths) = project(TASKS);
    assert_eq!(rewrite_inbox(&paths).unwrap(), None);
    assert!(!dir.path().join(TASK_DIR).join("inbox.json").exists());
}

#[test]
fn a_file_already_rewritten_is_kept_and_the_other_rewritten() {
    let (dir, paths) = project(TASKS);
    let rewritten = json!({"meta": {"collection": "inbox", "format": 2}, "tasks": []});
    write(&dir, "inbox.json", &rewritten);
    write(
        &dir,
        "inbox-archive.json",
        &json!({"version": 1, "next": 2, "items": [item("IN-1", "injected")]}),
    );
    let (files, count) = rewrite_inbox(&paths).unwrap().expect("rewritten");
    assert_eq!((files.len(), count), (1, 1));
    assert_eq!(read(&dir, "inbox.json"), rewritten);
    assert_eq!(
        read(&dir, "inbox-archive.json")["tasks"][0]["status"],
        "injected"
    );
}

#[test]
fn an_inbox_that_cant_be_read_is_refused_and_nothing_written() {
    let (dir, paths) = project(TASKS);
    let broken = json!({"version": 1, "items": [{"text": "no ID", "state": "created"}]});
    write(&dir, "inbox.json", &broken);
    assert!(rewrite_inbox(&paths).is_err());
    assert_eq!(read(&dir, "inbox.json"), broken);
}

#[test]
fn an_items_uuid_is_the_same_in_every_clone() {
    assert_eq!(item_uuid("p-1", "IN-3"), item_uuid("p-1", "IN-3"));
    assert_ne!(item_uuid("p-1", "IN-3"), item_uuid("p-1", "IN-4"));
    assert_ne!(item_uuid("p-1", "IN-3"), item_uuid("p-2", "IN-3"));
    assert!(atm_common::ids::valid_task_uuid(&item_uuid("p-1", "IN-3")));
}

#[test]
fn migrate_rewrites_the_inbox_and_says_so_once() {
    let (dir, paths) = project(TASKS);
    write(
        &dir,
        "inbox.json",
        &json!({"version": 1, "next": 2, "items": [item("IN-1", "created")]}),
    );
    let none = FakeProcesses::default();
    let result = migrate(&paths, atm_common::Instant::now(), &none).unwrap();
    assert_eq!(result["inbox_rewritten"], 1);
    assert!(
        describe_migration(&result, &paths).contains(
            &"The inbox is the inbox collection's tasks now: rewrote inbox.json and its archive, 1 item, numbers \
              kept (staged, not committed)."
                .to_string()
        ),
        "{:?}",
        describe_migration(&result, &paths)
    );
    let again = migrate(&paths, atm_common::Instant::now(), &none).unwrap();
    assert_eq!(again["inbox_rewritten"], Value::Null);
}
