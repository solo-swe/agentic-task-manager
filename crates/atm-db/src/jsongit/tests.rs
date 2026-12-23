//! The JSON-in-git store's own cases, in a test's own task folder (outside git): its files (read on first use, a
//! change written as it changed, the inbox's files written when a change changed them), its lock, a claims store or
//! inbox it can't read, and a read error the same on every ask. What every store promises is `interface::tests`.

use atm_common::TASK_DIR;
use serde_json::json;

use super::{JsonGitStore, paths};
use crate::Store;
use crate::interface::Problems;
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
    let store = JsonGitStore::new(paths::paths_at(dir.path(), &outside_git()).unwrap());
    (dir, store)
}

#[test]
fn a_stored_value_is_quoted_when_a_text_and_its_json_otherwise() {
    for (value, shown) in [
        (json!("soon"), "'soon'"),
        (json!(5), "5"),
        (json!(0.5), "0.5"),
        (json!(null), "null"),
        (json!(true), "true"),
        (json!({"number": "x"}), r#"{"number":"x"}"#),
    ] {
        assert_eq!(super::quoted_value(&value), shown, "{value}");
    }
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
    assert_eq!(raw.record, None);
    assert_eq!((raw.archive.len(), raw.archive_error), (0, None));
    std::fs::write(dir.path().join(TASK_DIR).join("tasks-archive.json"), "{").unwrap();
    // Its vocabularies as they are, though they can't work: the doctor's to name
    std::fs::write(
        &store.paths().tasks,
        r#"{"meta": {"types": []}, "tasks": [{"id": "T-1"}]}"#,
    )
    .unwrap();
    let raw = store.raw().expect("read");
    assert_eq!(
        raw.record.map(|r| json!(r)),
        Some(json!({"meta": {"types": []}, "tasks": [{"id": "T-1"}]}))
    );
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
            Ok(())
        })
        .unwrap();
    assert_eq!(store.list_tasks().unwrap().len(), 2);
    let text = std::fs::read_to_string(&store.paths().tasks).unwrap();
    assert_eq!(
        text,
        "{\n  \"tasks\": [\n    {\n      \"id\": \"T-1\"\n    },\n    {\n      \"id\": \"T-2\"\n    }\n  ]\n}\n"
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

/// ATM-1085: a start writes its worker to `tasks.json`, never its heartbeat (one written by hand goes at the next
/// write), and a change that only beats writes nothing: `json-git` keeps a worker's heartbeat in its claim, on the
/// machine
#[test]
fn tasks_json_never_holds_a_heartbeat() {
    let (_dir, mut store) = project_with(
        "{\"tasks\": [{\"id\": \"T-1\", \"status\": \"todo\", \"heartbeat\": {\"at\": \"2026-05-01T07:00:00Z\", \"from\": \"watch\"}}]}",
    );
    let at = atm_common::Instant::parse("2026-05-01T08:00:00Z").unwrap();
    store
        .change(&mut |work| {
            work.tasks()[0].start(at, Some(&atm_common::Actor::named("claude:a")));
            Ok(())
        })
        .unwrap();
    let written = std::fs::read_to_string(&store.paths().tasks).unwrap();
    assert!(written.contains("\"worker\""), "{written}");
    assert!(!written.contains("heartbeat"), "{written}");
    assert_eq!(store.list_tasks().unwrap()[0].heartbeat(), None);
    let time = std::fs::metadata(&store.paths().tasks)
        .unwrap()
        .modified()
        .unwrap();
    store
        .change(&mut |work| {
            let beat =
                atm_common::task::Heartbeat::new(at, atm_common::task::HeartbeatSource::Command);
            work.tasks()[0].beat(beat);
            Ok(())
        })
        .unwrap();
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

/// A malformed file is read as far as it can be, to show it (T-377): its tasks, and what is wrong with them
#[test]
fn a_malformed_file_is_read_with_what_is_wrong_with_it() {
    let (_dir, store) =
        project_with("{\"tasks\": [{\"id\": \"T-1\"}, {\"id\": \"T-2\", \"dependencies\": 3}]}");
    assert_eq!(store.list_tasks().unwrap().len(), 2);
    let problems = store.problems().unwrap();
    assert_eq!(problems.tasks.keys().cloned().collect::<Vec<_>>(), ["T-2"]);
    // A well-formed file has nothing wrong
    let (_dir, sound) = project_with("{\"tasks\": [{\"id\": \"T-1\"}]}");
    assert_eq!(sound.problems().unwrap(), Problems::default());
}

/// A file the strict read refused, read as far as it can be with no problem found, is still said to be wrong: the
/// refusal is its problem, never silent
#[test]
fn a_refusal_with_no_problem_found_is_the_files_problem() {
    let (_dir, store) = project_with("{\"tasks\": [{\"id\": \"T-1\"}]}");
    let snapshot = store
        .read_as_far_as_it_can_be(&atm_common::Error::failed("refused"))
        .unwrap();
    assert_eq!(snapshot.problems.file, ["refused"]);
    assert!(snapshot.text.is_none());
}

/// A change to a malformed file is refused with what is wrong, and writes nothing; once the file is put right it
/// changes, and nothing is wrong
#[test]
fn a_change_to_a_malformed_file_is_refused_and_writes_nothing() {
    let malformed = "{\"tasks\": [{\"id\": \"T-1\", \"dependencies\": 3}]}";
    let (_dir, mut store) = project_with(malformed);
    assert_eq!(store.problems().unwrap().tasks.len(), 1);
    let refused = store.change(&mut |work| {
        work.tasks().push(task(json!({"id": "T-2"})));
        Ok(())
    });
    assert!(refused.is_err());
    assert_eq!(
        std::fs::read_to_string(&store.paths().tasks).unwrap(),
        malformed
    );
    assert_eq!(store.list_tasks().unwrap().len(), 1);
    std::fs::write(&store.paths().tasks, "{\"tasks\": [{\"id\": \"T-1\"}]}").unwrap();
    store
        .change(&mut |work| {
            work.tasks().push(task(json!({"id": "T-2"})));
            Ok(())
        })
        .unwrap();
    assert_eq!(store.list_tasks().unwrap().len(), 2);
    assert_eq!(store.problems().unwrap(), Problems::default());
}

#[test]
fn a_change_that_changes_nothing_leaves_the_file_as_it_was() {
    let (_dir, mut store) = project_with("{\"tasks\":[{\"id\":\"T-1\"}]}");
    store.change(&mut |_| Ok(())).unwrap();
    assert_eq!(
        std::fs::read_to_string(&store.paths().tasks).unwrap(),
        "{\"tasks\":[{\"id\":\"T-1\"}]}"
    );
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

const TASKS_WITH_KEY: &str = r#"{"meta": {"format": 2, "key": "ATM"}, "tasks": []}"#;

const ITEM: &str = "01a29606-e8d7-74f6-b361-01bd5144f87c";

/// The inbox's items are kept in files of their own beside the tasks': `inbox.json` and `inbox-archive.json`
#[test]
fn the_inbox_collection_is_its_own_files() {
    let (dir, store) = project_with(TASKS_WITH_KEY);
    let inbox = store.paths().of_collection(atm_common::Collection::Inbox);
    let folder = dir.path().join(TASK_DIR);
    assert_eq!(inbox.tasks, folder.join("inbox.json"));
    assert_eq!(inbox.archive(), folder.join("inbox-archive.json"));
    assert_eq!(store.paths().tasks, folder.join("tasks.json"));
    assert_eq!(store.paths().archive(), folder.join("tasks-archive.json"));
}

/// ADR-020: the store holds both files' items, the inbox's saying so. No `inbox.json` yet: no inbox items; the first
/// one written goes into it, as a task file saying its collection with the item as it was given (no `collection` of
/// its own), numbered from the inbox's own counter, and `tasks.json` is left alone
#[test]
fn the_inbox_items_are_read_from_and_written_to_their_own_file() {
    let (dir, mut store) = project_with(TASKS_WITH_KEY);
    assert_eq!(store.list_tasks().unwrap().len(), 0);
    store
        .change(&mut |work| {
            work.tasks().push(task(
                json!({"id": ITEM, "number": 1, "status": "created", "collection": "inbox"}),
            ));
            Ok(())
        })
        .unwrap();
    let inbox = store.paths().of_collection(atm_common::Collection::Inbox);
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&inbox.tasks).unwrap()).unwrap();
    assert_eq!(written["meta"]["collection"], "inbox");
    assert_eq!(written["meta"]["next_number"], 2);
    assert_eq!(
        written["tasks"],
        json!([{"id": ITEM, "number": 1, "status": "created"}])
    );
    let read = store.list_tasks().unwrap();
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].collection(), atm_common::Collection::Inbox);
    assert_eq!(
        std::fs::read_to_string(dir.path().join(TASK_DIR).join("tasks.json")).unwrap(),
        TASKS_WITH_KEY
    );
}

/// `inbox.json` in the inbox's own shape (until it is migrated): read as no items, said to be migrated (`atm doctor`),
/// never written over; the tasks are still written
#[test]
fn an_inbox_file_of_the_old_shape_reads_as_empty_and_is_never_written_over() {
    let (dir, mut store) = project_with(TASKS_WITH_KEY);
    let file = dir.path().join(TASK_DIR).join("inbox.json");
    let old = r#"{"version": 1, "next": 2, "items": [{"number": 1, "text": "x"}]}"#;
    std::fs::write(&file, old).unwrap();
    assert_eq!(store.list_tasks().unwrap().len(), 0);
    let problems = store.problems().unwrap().file;
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].contains("atm db migrate rewrites it"),
        "{problems:?}"
    );
    store
        .change(&mut |work| {
            work.tasks().push(task(
                json!({"id": "01a29606-e8d7-74f6-b361-01bd5144f870", "number": 1}),
            ));
            Ok(())
        })
        .unwrap();
    let error = store
        .change(&mut |work| {
            work.tasks().push(task(
                json!({"id": ITEM, "number": 1, "collection": "inbox"}),
            ));
            Ok(())
        })
        .unwrap_err();
    assert!(
        error.to_string().contains("still the inbox's own file"),
        "{error}"
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), old);
    assert_eq!(store.list_tasks().unwrap().len(), 1, "the tasks written");
}

/// The inbox's archive is `inbox-archive.json`: its items read as the inbox's archived ones, and an item moved into the
/// archive written there as it was given, `inbox.json` numbering past it and the tasks' archive left alone; an
/// `inbox-archive.json` that isn't an archive refuses the move, nothing written
#[test]
fn the_inbox_items_are_archived_in_their_own_archive() {
    const ARCHIVED: &str = "01a29606-e8d7-74f6-b361-01bd5144f871";
    let (dir, mut store) = project_with(TASKS_WITH_KEY);
    let folder = dir.path().join(TASK_DIR);
    let inbox = folder.join("inbox.json");
    let inbox_archive = folder.join("inbox-archive.json");
    std::fs::write(
        &inbox,
        json!({"meta": {"collection": "inbox", "format": 2, "key": "ATM", "next_number": 2},
               "tasks": [{"id": ITEM, "number": 1, "status": "discarded"}]})
        .to_string(),
    )
    .unwrap();
    std::fs::write(
        &inbox_archive,
        json!({"tasks": [{"id": ARCHIVED, "number": 7, "status": "injected"}]}).to_string(),
    )
    .unwrap();
    let archived = store.list_archived().unwrap();
    assert_eq!(archived.len(), 1);
    assert_eq!(archived[0].collection(), atm_common::Collection::Inbox);
    let mut archive_it = |work: &mut crate::working::ChangeData| {
        let moving = std::mem::take(work.tasks());
        work.moving_into_archive();
        work.archive()?.tasks_mut().extend(moving);
        Ok(())
    };
    let before = std::fs::read_to_string(&inbox).unwrap();
    std::fs::write(&inbox_archive, "[]").unwrap();
    let mut unarchivable = JsonGitStore::new(store.paths().clone());
    let refusal = unarchivable
        .change(&mut archive_it)
        .unwrap_err()
        .to_string();
    assert!(refusal.contains("is not a valid archive"), "{refusal}");
    assert_eq!(
        std::fs::read_to_string(&inbox).unwrap(),
        before,
        "nothing written"
    );
    std::fs::write(
        &inbox_archive,
        json!({"tasks": [{"id": ARCHIVED, "number": 7, "status": "injected"}]}).to_string(),
    )
    .unwrap();
    store.change(&mut archive_it).unwrap();
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&inbox_archive).unwrap()).unwrap();
    assert_eq!(
        written["tasks"],
        json!([
            {"id": ARCHIVED, "number": 7, "status": "injected"},
            {"id": ITEM, "number": 1, "status": "discarded"}
        ])
    );
    let items: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&inbox).unwrap()).unwrap();
    assert_eq!(items["tasks"], json!([]));
    assert_eq!(items["meta"]["next_number"], 8, "past the archived items");
    assert!(
        !folder.join("tasks-archive.json").exists(),
        "the tasks' archive left alone"
    );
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
    let (dir2, _) = project_with(TASKS_WITH_KEY);
    std::fs::write(
        dir2.path().join(TASK_DIR).join("inbox.json"),
        r#"{"tasks": []}"#,
    )
    .unwrap();
    let paths = paths::paths_at(dir2.path(), &outside_git()).unwrap();
    let error = JsonGitStore::new(paths)
        .list_tasks()
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("holds the collection 'tasks' where 'inbox' belongs"),
        "{error}"
    );
    drop(dir);
}

#[test]
fn an_error_reading_is_the_same_on_every_ask() {
    let dir = TestDir::new();
    let store = JsonGitStore::new(paths::paths_at(dir.path(), &outside_git()).unwrap());
    let first = store.list_tasks().unwrap_err();
    assert_eq!(store.get_task(&tid("T-1")).unwrap_err(), first);
}

/// Opened from a configuration, its git given by its opener: every item, an `inbox.json` it
/// hasn't yet read as no items (ADR-020); and its local record the clone's claims store, empty while there is none;
/// refused for a configuration that says no root
#[test]
fn the_store_opens_from_its_configuration() {
    use super::local::JsonGitLocalRecord;
    use crate::LocalRecord;
    use atm_common::{CoordinationRecord, ProjectConfig};
    let (dir, _) = project_with(r#"{"tasks": [{"id": "T-1"}]}"#);
    let config = ProjectConfig::default().at(dir.path());
    let store = JsonGitStore::open(&config, &outside_git()).unwrap();
    assert_eq!(store.list_tasks().unwrap().len(), 1);
    let local = JsonGitLocalRecord::open(&config, &outside_git()).unwrap();
    assert_eq!(local.read(), CoordinationRecord::default());
    // Refused before git is asked anything
    let nowhere = ProjectConfig::default();
    let no_root = "the configuration of a store `json-git` says no root";
    assert_eq!(
        JsonGitStore::open(&nowhere, &outside_git())
            .unwrap_err()
            .to_string(),
        no_root
    );
    assert_eq!(
        JsonGitLocalRecord::open(&nowhere, &outside_git())
            .unwrap_err()
            .to_string(),
        no_root
    );
}
