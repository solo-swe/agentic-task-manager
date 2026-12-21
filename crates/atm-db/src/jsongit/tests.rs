//! The JSON-in-git store's own cases, in a test's own task folder (outside git): its files (read on first use, a
//! change written as it changed, the inbox's files written when a change changed them), its lock, a claims store or
//! inbox it can't read, and a read error the same on every ask. What every store promises is `interface::tests`.

use atm_common::TASK_DIR;
use atm_common::inbox::{Inbox, InboxItem};
use serde_json::json;

use super::{JsonGitStore, claims, paths};
use crate::Store;
use crate::test_support::outside_git;
use atm_common::test_dir::TestDir;

fn tid(id: &str) -> atm_common::TaskId {
    atm_common::TaskId::parse(id).unwrap()
}

fn task(stored: serde_json::Value) -> atm_common::Task {
    serde_json::from_value(stored).expect("a task")
}

fn project_with(tasks: &str) -> (TestDir, JsonGitStore) {
    let dir = TestDir::new();
    let folder = dir.path().join(TASK_DIR);
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("tasks.json"), tasks).unwrap();
    let store = JsonGitStore::new(paths::find_paths(dir.path(), &outside_git()).unwrap());
    (dir, store)
}

#[test]
fn its_tasks_are_worked_on_the_shared_branch_only_saying_why() {
    let (_dir, store) = project_with(r#"{"tasks": []}"#);
    let crate::TaskBranchSupport::SharedOnly(why) = store.task_branches() else {
        panic!("a branch per task refused (ATM-1132)");
    };
    assert!(why.contains("committed with the work"), "{why}");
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
    assert!(store.get_task(&tid("T-2")).unwrap().is_some());
    assert!(store.get_task(&tid("T-1")).unwrap().is_none());
    assert!(store.get_archived_task(&tid("T-1")).unwrap().is_some());
    assert_eq!(store.vocabulary().unwrap().default_priority, "P2");
    assert_eq!(store.paths().tasks, folder.join("tasks.json"));
}

/// Another working copy's tasks are read from its own task file: each task with an ID, none when it has no file or
/// no list of tasks; its store is opened, tolerant, on its folder
#[test]
fn another_working_copys_tasks_and_store_are_its_own() {
    let (_dir, store) = project_with(r#"{"tasks": [{"id": "T-1"}]}"#);
    let (other, _) = project_with(
        r#"{"tasks": [{"id": "T-7"}, {"name": "no ID"}, "not a task", {"id": "T-8"}]}"#,
    );
    let folder = other.path().to_str().expect("a folder");
    let ids: Vec<String> = store
        .copy_tasks(folder)
        .iter()
        .filter_map(|t| t.id().map(ToString::to_string))
        .collect();
    assert_eq!(ids, ["T-7", "T-8"]);
    let opened = store.copy_store(folder).expect("its store");
    assert!(opened.get_task(&tid("T-7")).unwrap().is_some());
    assert!(opened.get_task(&tid("T-1")).unwrap().is_none());
    let empty = TestDir::new();
    let nowhere = empty.path().to_str().expect("a folder");
    assert_eq!(store.copy_tasks(nowhere).len(), 0, "no task file");
    std::fs::write(other.path().join(TASK_DIR).join("tasks.json"), "{}").unwrap();
    assert_eq!(store.copy_tasks(folder).len(), 0, "no list of tasks");
}

/// The stored data as it is: no task file is refused; a document that isn't task data reads as none; an archive that
/// can't be read is said, its tasks none
#[test]
fn the_stored_data_is_read_as_it_is() {
    let (dir, store) = project_with("[]");
    let raw = store.raw().expect("read");
    assert_eq!(raw.document, None);
    assert_eq!((raw.archive.len(), raw.archive_error), (0, None));
    std::fs::write(dir.path().join(TASK_DIR).join("tasks-archive.json"), "{").unwrap();
    std::fs::write(&store.paths().tasks, r#"{"tasks": []}"#).unwrap();
    let raw = store.raw().expect("read");
    assert_eq!(raw.document, Some(json!({"tasks": []})));
    assert!(raw.archive_error.is_some());
    std::fs::remove_file(&store.paths().tasks).unwrap();
    assert!(
        store
            .raw()
            .unwrap_err()
            .to_string()
            .contains("Run /atm-create-tasks first")
    );
}

/// Its stored size is its two files', each apart: no archive is none, and an archive that is a folder is none too
#[test]
fn the_stored_size_is_its_two_files() {
    use crate::StoredSize;
    use atm_common::ByteCount;
    let tasks = r#"{"tasks": [{"id": "T-2"}]}"#;
    let (dir, store) = project_with(tasks);
    let working = ByteCount::new(tasks.len() as u64);
    assert_eq!(
        store.stored_size(),
        StoredSize {
            working,
            archive: ByteCount::new(0)
        }
    );
    let archive = dir.path().join(TASK_DIR).join("tasks-archive.json");
    std::fs::write(&archive, "{\"tasks\": []}\n").unwrap();
    assert_eq!(store.stored_size().archive, ByteCount::new(14));
    std::fs::remove_file(&archive).unwrap();
    std::fs::create_dir(&archive).unwrap();
    assert_eq!(store.stored_size().archive, ByteCount::new(0));
    assert_eq!(store.stored_size().working, working);
}

/// The folders watched: the task folder and the claims store's, each once and only when it is there
#[test]
fn the_folders_watched_are_the_task_folders_there() {
    let (_dir, store) = project_with(r#"{"tasks": []}"#);
    let folders = store.watched_folders();
    assert!(folders.contains(&store.paths().dir), "{folders:?}");
    assert!(folders.iter().all(|f| f.is_dir()), "{folders:?}");
    let mut deduped = folders.clone();
    deduped.dedup();
    assert_eq!(deduped, folders);
}

/// In a repository (its `.git` folder, as the worktrees are read from it), each working copy's task file is in the
/// store's stamp and its task folder watched
#[test]
fn each_working_copy_is_stamped_and_watched() {
    let (dir, store) = project_with(r#"{"tasks": []}"#);
    dir.with_file(".git/HEAD", "ref: refs/heads/main\n");
    let copies = store.stamp().copies;
    assert_eq!(copies.len(), 1, "the main working copy");
    assert!(copies[0].1.is_some(), "its task file's revision");
    let folders = store.watched_folders();
    assert!(
        folders.iter().filter(|f| **f == store.paths().dir).count() >= 1,
        "{folders:?}"
    );
    // Subscribed by watching them, stopped when dropped; what it is told is the integration tests'
    drop(store.subscribe(std::sync::Arc::new(|| {})).unwrap());
}

#[test]
fn a_change_writes_what_changed_and_the_store_reads_it_again() {
    let (_dir, mut store) = project_with("{\"tasks\": [{\"id\": \"T-1\"}]}");
    assert_eq!(store.list_tasks().unwrap().len(), 1);
    store
        .change(&mut |work| {
            work.tasks().push(task(json!({"id": "T-2"})));
            work.coordination.set_claim(
                &atm_common::TaskId::parse("T-2").unwrap(),
                &serde_json::from_value(json!({"task": "T-2"})).unwrap(),
            );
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
        claims::read_store(store.paths())
            .claim(&atm_common::TaskId::parse("T-2").unwrap())
            .and_then(|c| c.task().map(ToString::to_string)),
        Some("T-2".to_string())
    );
    assert!(
        !store.paths().dir.join(".lock").exists(),
        "the lock is released"
    );
}

/// ATM-986: a change starts from the command's snapshot only while the file is still the text it was read from;
/// changed since (another command, a merge), it starts from the file as it is under the lock
#[test]
fn a_change_starts_from_the_file_as_it_is_under_the_lock() {
    let (_dir, mut store) = project_with("{\"tasks\": [{\"id\": \"T-1\"}]}");
    assert_eq!(store.list_tasks().unwrap().len(), 1, "the snapshot read");
    std::fs::write(
        &store.paths().tasks,
        "{\"tasks\": [{\"id\": \"T-1\"}, {\"id\": \"T-3\"}]}",
    )
    .unwrap();
    let mut seen = Vec::new();
    store
        .change(&mut |work| {
            seen = work
                .record
                .tasks()
                .iter()
                .filter_map(|t| t.id().map(ToString::to_string))
                .collect();
            work.tasks().push(task(json!({"id": "T-2"})));
            Ok(())
        })
        .unwrap();
    assert_eq!(seen, ["T-1", "T-3"]);
    let ids: Vec<String> = store
        .list_tasks()
        .unwrap()
        .iter()
        .filter_map(|t| t.id().map(ToString::to_string))
        .collect();
    assert_eq!(ids, ["T-1", "T-3", "T-2"]);
}

/// After a change the store reads what it wrote; a second change starts from it, and one that changes nothing then
/// leaves the file alone
#[test]
fn changes_in_a_row_each_start_from_what_the_last_wrote() {
    let (_dir, mut store) = project_with("{\"tasks\": []}");
    for id in ["T-1", "T-2"] {
        store
            .change(&mut |work| {
                work.tasks().push(task(json!({"id": id})));
                Ok(())
            })
            .unwrap();
    }
    assert_eq!(store.list_tasks().unwrap().len(), 2);
    let written = std::fs::read_to_string(&store.paths().tasks).unwrap();
    assert!(
        written.contains("T-1") && written.contains("T-2"),
        "{written}"
    );
    let time = std::fs::metadata(&store.paths().tasks)
        .unwrap()
        .modified()
        .unwrap();
    store.change(&mut |_| Ok(())).unwrap();
    assert_eq!(
        std::fs::read_to_string(&store.paths().tasks).unwrap(),
        written
    );
    assert_eq!(
        std::fs::metadata(&store.paths().tasks)
            .unwrap()
            .modified()
            .unwrap(),
        time,
        "not written again"
    );
}

/// A change that fails writes nothing, and the store still reads the file
#[test]
fn after_a_failed_change_the_store_reads_the_file_again() {
    let tasks = "{\"tasks\": [{\"id\": \"T-1\"}]}";
    let (_dir, mut store) = project_with(tasks);
    assert_eq!(store.list_tasks().unwrap().len(), 1);
    let refused = store.change(&mut |work| {
        work.tasks().push(task(json!({"id": "T-2"})));
        Err(atm_common::Error::failed("refused"))
    });
    assert_eq!(refused.unwrap_err().to_string(), "refused");
    assert_eq!(
        std::fs::read_to_string(&store.paths().tasks).unwrap(),
        tasks
    );
    assert_eq!(store.list_tasks().unwrap().len(), 1);
}

/// A tolerant store reads the file again after a change, to say what is wrong with it
#[test]
fn a_tolerant_store_reads_its_problems_again_after_a_change() {
    let (dir, _) = project_with("{\"tasks\": [{\"id\": \"T-1\", \"dependencies\": 3}]}");
    let mut store = JsonGitStore::tolerant(paths::find_paths(dir.path(), &outside_git()).unwrap());
    assert_eq!(store.problems().unwrap().tasks.len(), 1);
    std::fs::write(
        &store.paths().tasks,
        "{\"tasks\": [{\"id\": \"T-1\"}, {\"id\": \"T-2\", \"dependencies\": 3}]}",
    )
    .unwrap();
    // The change itself is strict: it refuses the file, and the problems are read from it as it is
    assert!(store.change(&mut |_| Ok(())).is_err());
    let problems = store.problems().unwrap();
    assert_eq!(problems.tasks.keys().cloned().collect::<Vec<_>>(), ["T-2"]);
    std::fs::write(&store.paths().tasks, "{\"tasks\": [{\"id\": \"T-1\"}]}").unwrap();
    store
        .change(&mut |work| {
            work.tasks().push(task(json!({"id": "T-2"})));
            Ok(())
        })
        .unwrap();
    assert_eq!(store.list_tasks().unwrap().len(), 2);
    assert!(store.problems().unwrap().tasks.is_empty());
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
    assert_eq!(store.inbox(false).unwrap(), Inbox::empty());
    store
        .change(&mut |work| {
            let at = atm_common::Instant::parse("2026-12-09T10:00:00Z").unwrap();
            let ada = atm_common::Actor::named("Ada");
            let mut item = InboxItem::new(1, "x", &ada, at, None);
            item.discard("no", &ada, at);
            work.inbox()?.add(item);
            Ok(())
        })
        .unwrap();
    assert_eq!(store.inbox(false).unwrap().items()[0].number(), 1);
    // Moved into the archive: in it, and out of the inbox
    store
        .change(&mut |work| {
            let moving = work.inbox()?.take(|_| true);
            work.moving_into_inbox_archive();
            work.inbox_archive()?.take_in(moving);
            Ok(())
        })
        .unwrap();
    assert_eq!(store.inbox(false).unwrap().items(), []);
    assert_eq!(store.inbox(true).unwrap().items()[0].number(), 1);
    assert!(store.paths().inbox_archive().is_file());
}

/// DM-5.2: a task moved into the archive is written there first, one moved out of it into the tasks first; either
/// way each file holds it where it now is
#[test]
fn a_task_moves_into_the_archive_and_back() {
    let (_dir, mut store) = project_with("{\"tasks\": [{\"id\": \"T-1\"}]}");
    store
        .change(&mut |work| {
            let moving = std::mem::take(work.tasks());
            work.moving_into_archive();
            work.archive()?.tasks_mut().extend(moving);
            Ok(())
        })
        .unwrap();
    assert!(store.get_task(&tid("T-1")).unwrap().is_none());
    assert!(store.get_archived_task(&tid("T-1")).unwrap().is_some());
    store
        .change(&mut |work| {
            let back = std::mem::take(work.archive()?.tasks_mut());
            work.tasks().extend(back);
            Ok(())
        })
        .unwrap();
    assert!(store.get_task(&tid("T-1")).unwrap().is_some());
    assert!(store.get_archived_task(&tid("T-1")).unwrap().is_none());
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
    assert!(
        store.get_task(&tid("T-9")).unwrap().is_none(),
        "nothing written"
    );
    std::fs::write(store.paths().inbox(), "not json").unwrap();
    assert!(
        store
            .inbox(false)
            .unwrap_err()
            .to_string()
            .contains("not valid JSON")
    );
}

/// The project's store opened on the inbox collection (ADR-019): its files, `inbox.json` and `inbox-archive.json`
fn inbox_of(dir: &TestDir) -> JsonGitStore {
    let paths = paths::find_paths(dir.path(), &outside_git()).unwrap();
    JsonGitStore::new(paths.of_collection(atm_common::Collection::Inbox))
}

const TASKS_WITH_KEY: &str = r#"{"meta": {"format": 2, "key": "ATM"}, "tasks": []}"#;

const ITEM: &str = "01a29606-e8d7-74f6-b361-01bd5144f87c";

#[test]
fn the_inbox_collection_is_its_own_files() {
    let (dir, _store) = project_with(TASKS_WITH_KEY);
    let inbox = inbox_of(&dir);
    let folder = dir.path().join(TASK_DIR);
    assert_eq!(inbox.paths().tasks, folder.join("inbox.json"));
    assert_eq!(inbox.paths().archive(), folder.join("inbox-archive.json"));
    let tasks = inbox.paths().of_collection(atm_common::Collection::Tasks);
    assert_eq!(tasks.tasks, folder.join("tasks.json"));
    assert_eq!(tasks.archive(), folder.join("tasks-archive.json"));
}

/// No `inbox.json` yet: an empty collection with the inbox's statuses and the project's key; its first change writes
/// it as a task file, and leaves `tasks.json` alone
#[test]
fn without_an_inbox_file_the_inbox_is_empty_and_its_first_change_writes_it_as_a_task_file() {
    let (dir, _store) = project_with(TASKS_WITH_KEY);
    let mut inbox = inbox_of(&dir);
    assert_eq!(inbox.list_tasks().unwrap().len(), 0);
    let vocabulary = inbox.vocabulary().unwrap();
    assert_eq!(vocabulary.collection, atm_common::Collection::Inbox);
    assert_eq!(vocabulary.statuses[0].id, "created");
    assert_eq!(inbox.record().unwrap().key().unwrap().as_str(), "ATM");
    inbox
        .change(&mut |work| {
            work.tasks()
                .push(task(json!({"id": ITEM, "number": 1, "status": "created"})));
            Ok(())
        })
        .unwrap();
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&inbox.paths().tasks).unwrap()).unwrap();
    assert_eq!(written["meta"]["collection"], "inbox");
    assert_eq!(written["tasks"][0]["id"], ITEM);
    assert_eq!(inbox.list_tasks().unwrap().len(), 1);
    assert_eq!(
        std::fs::read_to_string(dir.path().join(TASK_DIR).join("tasks.json")).unwrap(),
        TASKS_WITH_KEY
    );
}

/// `inbox.json` in the inbox's own shape (until it is migrated): read as an empty collection, never written over
#[test]
fn an_inbox_file_of_the_old_shape_reads_as_empty_and_is_never_written_over() {
    let (dir, _store) = project_with(TASKS_WITH_KEY);
    let file = dir.path().join(TASK_DIR).join("inbox.json");
    let old = r#"{"version": 1, "next": 2, "items": [{"number": 1, "text": "x"}]}"#;
    std::fs::write(&file, old).unwrap();
    let mut inbox = inbox_of(&dir);
    assert_eq!(inbox.list_tasks().unwrap().len(), 0);
    inbox.change(&mut |_| Ok(())).unwrap();
    let error = inbox
        .change(&mut |work| {
            work.tasks().push(task(json!({"id": ITEM, "number": 1})));
            Ok(())
        })
        .unwrap_err();
    assert!(
        error.to_string().contains("still the inbox's own file"),
        "{error}"
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), old);
}

/// Each file holds its own collection: `tasks.json` the tasks, `inbox.json` the inbox
#[test]
fn a_file_holding_another_collection_is_refused() {
    let (dir, store) = project_with(r#"{"meta": {"collection": "inbox"}, "tasks": []}"#);
    let error = store.list_tasks().unwrap_err().to_string();
    assert!(
        error.contains("holds the collection 'inbox' where 'tasks' belongs"),
        "{error}"
    );
    std::fs::write(
        dir.path().join(TASK_DIR).join("inbox.json"),
        r#"{"tasks": []}"#,
    )
    .unwrap();
    let error = inbox_of(&dir).list_tasks().unwrap_err().to_string();
    assert!(
        error.contains("holds the collection 'tasks' where 'inbox' belongs"),
        "{error}"
    );
    let tolerant = JsonGitStore::tolerant(inbox_of(&dir).paths().clone());
    assert!(tolerant.list_tasks().is_err(), "read tolerantly too");
}

#[test]
fn an_error_reading_is_the_same_on_every_ask() {
    let dir = TestDir::new();
    let store = JsonGitStore::new(paths::find_paths(dir.path(), &outside_git()).unwrap());
    let first = store.list_tasks().unwrap_err();
    assert_eq!(store.get_task(&tid("T-1")).unwrap_err(), first);
}
