//! What every [`Store`] promises, each case run on each store (the JSON store in a test's own task folder, outside
//! git; a memory store; an open of a shared memory store), so they can't drift apart. How a store tells of a change is
//! its own (the JSON store watches its files, an integration test's business; the memory stores are told by their own
//! writes, `memory::tests` and `memory::shared::tests`), as are the JSON store's files, lock and tolerant reads
//! (`jsongit::tests`).

use atm_common::inbox::InboxItem;
use atm_common::{Claim, Error, TASK_DIR, Task, TaskId};
use serde_json::{Value, json};

use super::Store;
use crate::jsongit::paths;
use crate::test_support::outside_git;
use crate::{JsonGitStore, MemoryStore};
use atm_common::test_dir::TestDir;

/// The data each store holds at first: two working tasks, one archived, and settings of its own.
fn held() -> Value {
    json!({
        "meta": {"project": "Contract", "default_priority": "P1"},
        "tasks": [{"id": "T-1", "status": "done"}, {"id": "T-2"}]
    })
}

fn archived() -> Value {
    json!({"tasks": [{"id": "T-0"}]})
}

fn task(id: &str) -> Task {
    serde_json::from_value(json!({ "id": id })).expect("a task")
}

/// The JSON store in `dir`, its files holding `held` and `archived`.
fn in_files(dir: &TestDir) -> JsonGitStore {
    let folder = dir.path().join(TASK_DIR);
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("tasks.json"), held().to_string()).unwrap();
    std::fs::write(folder.join("tasks-archive.json"), archived().to_string()).unwrap();
    without_files(dir)
}

/// The JSON store in `dir`, which has no task data yet.
fn without_files(dir: &TestDir) -> JsonGitStore {
    JsonGitStore::new(paths::find_paths(dir.path(), &outside_git()).unwrap())
}

fn in_memory() -> MemoryStore {
    let tasks = |data: Value| -> Vec<Task> {
        data["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| serde_json::from_value::<Task>(t.clone()).unwrap())
            .collect()
    };
    let meta = held()["meta"].as_object().unwrap().clone();
    MemoryStore::new(tasks(held()), tasks(archived()), &meta).unwrap()
}

fn ids(tasks: &[&Task]) -> Vec<String> {
    tasks
        .iter()
        .filter_map(|t| t.id().map(ToString::to_string))
        .collect()
}

fn tid(id: &str) -> TaskId {
    TaskId::parse(id).unwrap()
}

fn listed(store: &dyn Store) -> Vec<String> {
    ids(&store.list_tasks().unwrap())
}

fn claimed(store: &dyn Store) -> Vec<String> {
    store
        .read_coordination()
        .claimed()
        .map(|id| id.to_string())
        .collect()
}

fn inbox_ids(store: &dyn Store, archived: bool) -> Vec<String> {
    let inbox = store.inbox(archived).unwrap();
    inbox
        .items()
        .iter()
        .filter_map(|i| i.id().map(ToString::to_string))
        .collect()
}

/// A discarded item, so it may be moved into the inbox's archive.
fn discarded(number: u64) -> InboxItem {
    let at = atm_common::Instant::parse("2026-12-09T10:00:00Z").unwrap();
    let ada = atm_common::Actor::named("Ada");
    let mut item = InboxItem::new(number, "x", &ada, at, None);
    item.discard("no", &ada, at);
    item
}

/// Each case, on each store holding the same data (`held`); and each `empty` case on each store without data yet.
macro_rules! on_every_store {
    (held: [$($case:ident),* $(,)?], empty: [$($first:ident),* $(,)?] $(,)?) => {
        mod files {
            use atm_common::test_dir::TestDir;
            $(#[test] fn $case() {
                let dir = TestDir::new();
                super::$case(&mut super::in_files(&dir));
            })*
            $(#[test] fn $first() {
                let dir = TestDir::new();
                super::$first(&mut super::without_files(&dir));
            })*
        }
        mod memory {
            use crate::MemoryStore;
            $(#[test] fn $case() { super::$case(&mut super::in_memory()); })*
            $(#[test] fn $first() { super::$first(&mut MemoryStore::without_data()); })*
        }
        mod shared {
            use crate::{MemoryStore, SharedMemoryStore};
            $(#[test] fn $case() { super::$case(&mut *SharedMemoryStore::new(super::in_memory()).open()); })*
            $(#[test] fn $first() {
                super::$first(&mut *SharedMemoryStore::new(MemoryStore::without_data()).open());
            })*
        }
    };
}

on_every_store!(
    held: [
        it_reads_the_tasks_the_archive_and_the_settings_it_holds,
        a_change_is_kept_and_read_back,
        a_failed_change_keeps_nothing,
        a_deferred_error_comes_after_the_write,
        a_change_that_changes_nothing_moves_no_part,
        each_parts_revision_moves_with_its_own_writes_only,
        a_task_moved_into_the_archive_is_read_there,
        the_inbox_and_its_archive_are_kept_and_read_back,
        a_store_with_data_is_not_created_again,
    ],
    empty: [the_first_data_is_created_once],
);

fn it_reads_the_tasks_the_archive_and_the_settings_it_holds(store: &mut dyn Store) {
    assert!(store.exists());
    assert_eq!(listed(store), ["T-1", "T-2"], "in their order");
    assert!(store.get_task(&tid("T-2")).unwrap().is_some());
    assert!(
        store.get_task(&tid("T-0")).unwrap().is_none(),
        "an archived task isn't a working one"
    );
    assert!(store.get_task(&tid("T-9")).unwrap().is_none());
    assert_eq!(ids(&store.list_archived().unwrap()), ["T-0"]);
    assert!(store.get_archived_task(&tid("T-0")).unwrap().is_some());
    assert!(store.get_archived_task(&tid("T-1")).unwrap().is_none());
    assert_eq!(store.vocabulary().unwrap().default_priority, "P1");
    assert_eq!(store.record().unwrap().project_name(), Some("Contract"));
    assert_eq!(store.record().unwrap().tasks().len(), 2);
    assert_eq!(claimed(store), Vec::<String>::new());
    assert_eq!(inbox_ids(store, false), Vec::<String>::new());
    assert_eq!(inbox_ids(store, true), Vec::<String>::new());
}

fn a_change_is_kept_and_read_back(store: &mut dyn Store) {
    store
        .change(&mut |work| {
            work.tasks().push(task("T-3"));
            work.coordination.set_claim(
                &atm_common::TaskId::parse("T-3").unwrap(),
                &Claim::default(),
            );
            Ok(())
        })
        .unwrap();
    assert_eq!(listed(store), ["T-1", "T-2", "T-3"]);
    assert!(store.get_task(&tid("T-3")).unwrap().is_some());
    assert_eq!(store.record().unwrap().tasks().len(), 3);
    assert_eq!(claimed(store), ["T-3"]);
}

fn a_failed_change_keeps_nothing(store: &mut dyn Store) {
    let before = store.stamp();
    let error = store
        .change(&mut |work| {
            work.tasks().push(task("T-3"));
            work.coordination.set_claim(
                &atm_common::TaskId::parse("T-3").unwrap(),
                &Claim::default(),
            );
            work.inbox()?.add(discarded(1));
            Err(Error::failed("no"))
        })
        .unwrap_err();
    assert_eq!(error, Error::failed("no"));
    assert_eq!(listed(store), ["T-1", "T-2"]);
    assert_eq!(claimed(store), Vec::<String>::new());
    assert_eq!(inbox_ids(store, false), Vec::<String>::new());
    assert_eq!(store.stamp(), before, "nothing written");
}

/// An error a change defers is the change's answer, after what it changed is written
fn a_deferred_error_comes_after_the_write(store: &mut dyn Store) {
    let error = store
        .change(&mut |work| {
            work.tasks().push(task("T-3"));
            work.defer(Error::failed("later"));
            Ok(())
        })
        .unwrap_err();
    assert_eq!(error, Error::failed("later"));
    assert_eq!(listed(store), ["T-1", "T-2", "T-3"]);
}

fn a_change_that_changes_nothing_moves_no_part(store: &mut dyn Store) {
    let before = store.stamp();
    store.change(&mut |_| Ok(())).unwrap();
    assert_eq!(store.stamp(), before);
    assert_eq!(listed(store), ["T-1", "T-2"]);
}

/// What depends on one part (the claims' `ETag`, a page's tasks) isn't moved by another's write
fn each_parts_revision_moves_with_its_own_writes_only(store: &mut dyn Store) {
    let first = store.stamp();
    assert!(first.has_tasks());
    store
        .change(&mut |work| {
            work.coordination.set_claim(
                &atm_common::TaskId::parse("T-2").unwrap(),
                &Claim::default(),
            );
            Ok(())
        })
        .unwrap();
    let claimed = store.stamp();
    assert_ne!(claimed.claims, first.claims, "a claim moves the claims");
    assert_eq!(
        (&claimed.tasks, &claimed.archive, &claimed.inbox),
        (&first.tasks, &first.archive, &first.inbox),
        "and nothing else"
    );
    store
        .change(&mut |work| {
            work.tasks().push(task("T-3"));
            Ok(())
        })
        .unwrap();
    let added = store.stamp();
    assert_ne!(added.tasks, claimed.tasks, "a task moves the tasks");
    assert!(added.size > claimed.size, "and the size");
    assert_eq!(
        (&added.claims, &added.archive, &added.inbox),
        (&claimed.claims, &claimed.archive, &claimed.inbox)
    );
    store
        .change(&mut |work| {
            work.inbox()?.add(discarded(1));
            Ok(())
        })
        .unwrap();
    let noted = store.stamp();
    assert_ne!(noted.inbox, added.inbox, "an inbox item moves the inbox");
    assert_eq!(
        (&noted.tasks, &noted.claims, &noted.archive),
        (&added.tasks, &added.claims, &added.archive)
    );
}

fn a_task_moved_into_the_archive_is_read_there(store: &mut dyn Store) {
    let before = store.stamp();
    store
        .change(&mut |work| {
            let done = work.tasks().remove(0);
            work.moving_into_archive();
            work.archive()?.tasks_mut().push(done);
            Ok(())
        })
        .unwrap();
    assert_eq!(listed(store), ["T-2"]);
    assert!(store.get_task(&tid("T-1")).unwrap().is_none());
    assert_eq!(ids(&store.list_archived().unwrap()), ["T-0", "T-1"]);
    assert!(store.get_archived_task(&tid("T-1")).unwrap().is_some());
    let after = store.stamp();
    assert_ne!(after.archive, before.archive);
    assert_ne!(after.tasks, before.tasks);
}

fn the_inbox_and_its_archive_are_kept_and_read_back(store: &mut dyn Store) {
    store
        .change(&mut |work| {
            work.inbox()?.add(discarded(1));
            work.inbox()?.add(discarded(2));
            Ok(())
        })
        .unwrap();
    assert_eq!(inbox_ids(store, false), ["IN-1", "IN-2"]);
    // Moved into the archive: in it, and out of the inbox
    store
        .change(&mut |work| {
            let moving = work.inbox()?.take(|item| item.number() == 1);
            work.moving_into_inbox_archive();
            work.inbox_archive()?.take_in(moving);
            Ok(())
        })
        .unwrap();
    assert_eq!(inbox_ids(store, false), ["IN-2"]);
    assert_eq!(inbox_ids(store, true), ["IN-1"]);
}

fn a_store_with_data_is_not_created_again(store: &mut dyn Store) {
    assert!(store.create(&json!({"tasks": [{"id": "X-1"}]})).is_err());
    assert_eq!(listed(store), ["T-1", "T-2"]);
}

/// A project's store before `atm db init`: nothing in it, until its first data, written once
fn the_first_data_is_created_once(store: &mut dyn Store) {
    assert!(!store.exists());
    assert!(!store.stamp().has_tasks(), "no data, no stamp");
    store.create(&held()).unwrap();
    assert!(store.exists());
    assert_eq!(listed(store), ["T-1", "T-2"]);
    assert_eq!(store.vocabulary().unwrap().default_priority, "P1");
    assert!(store.stamp().has_tasks());
    assert!(store.create(&json!({"tasks": []})).is_err(), "once");
    assert_eq!(listed(store), ["T-1", "T-2"]);
}
