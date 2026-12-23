//! A project's task data shared by every open of it: what one open writes the next reads, a change is made on the data
//! as it is then, and every subscription is told, free to open the project again.

use std::sync::mpsc;

use atm_common::{Revision, Task};
use serde_json::{Map, json};

use super::SharedMemoryStore;
use crate::MemoryStore;
use crate::interface::Store;

fn task(id: &str) -> Task {
    serde_json::from_value(json!({"id": id})).expect("a task")
}

fn shared() -> SharedMemoryStore {
    SharedMemoryStore::new(MemoryStore::new(vec![task("T-1")], Vec::new(), &Map::new()).unwrap())
}

fn add(store: &mut dyn Store, id: &str) {
    store
        .change(&mut |work| {
            work.tasks().push(task(id));
            Ok(())
        })
        .unwrap();
}

fn ids(store: &dyn Store) -> Vec<String> {
    store
        .list_tasks()
        .unwrap()
        .iter()
        .filter_map(|t| t.id().map(ToString::to_string))
        .collect()
}

#[test]
fn what_one_open_writes_the_next_reads_and_an_earlier_one_reads_it_once_it_writes() {
    let data = shared();
    let mut first = data.open();
    let earlier = data.open();
    add(first.as_mut(), "T-2");
    assert_eq!(
        ids(first.as_ref()),
        ["T-1", "T-2"],
        "it reads what it wrote"
    );
    assert_eq!(
        ids(data.open().as_ref()),
        ["T-1", "T-2"],
        "the next open reads it"
    );
    assert_eq!(
        ids(earlier.as_ref()),
        ["T-1"],
        "an open reads the data as it was when it opened, as a file store reads its files once"
    );
}

#[test]
fn a_change_is_made_on_the_data_as_it_is_then_not_as_the_open_read_it() {
    let data = shared();
    let (mut one, mut other) = (data.open(), data.open());
    add(one.as_mut(), "T-2");
    add(other.as_mut(), "T-3");
    assert_eq!(ids(other.as_ref()), ["T-1", "T-2", "T-3"], "nothing lost");
    assert_eq!(ids(data.open().as_ref()), ["T-1", "T-2", "T-3"]);
}

#[test]
fn a_refused_change_writes_nothing_and_says_why() {
    let data = shared();
    let mut open = data.open();
    let refused = open.change(&mut |work| {
        work.tasks().push(task("T-2"));
        Err(atm_common::Error::Invalid("no".into()))
    });
    assert_eq!(refused.unwrap_err().to_string(), "no");
    assert_eq!(ids(data.open().as_ref()), ["T-1"]);
}

#[test]
fn the_stamp_is_the_datas_now_and_moves_with_any_opens_write() {
    let data = shared();
    let reader = data.open();
    assert_eq!(reader.stamp().tasks, Some(Revision::counted(0)));
    add(data.open().as_mut(), "T-2");
    assert_eq!(reader.stamp().tasks, Some(Revision::counted(1)));
}

/// What an open says of an archive and task branches is the store's it opens (ATM-1083)
#[test]
fn an_open_says_what_its_store_does_of_an_archive_and_task_branches() {
    let open = shared().open();
    assert_eq!(open.archive_support(), crate::ArchiveSupport::Kept);
    assert_eq!(open.task_branches(), crate::TaskBranchSupport::Supported);
    let none = MemoryStore::without_data()
        .with_archive_support(crate::ArchiveSupport::NotNeeded("none"))
        .with_task_branches(crate::TaskBranchSupport::SharedOnly("shared only"));
    let open = SharedMemoryStore::new(none).open();
    assert_eq!(
        open.archive_support(),
        crate::ArchiveSupport::NotNeeded("none")
    );
    assert_eq!(
        open.task_branches(),
        crate::TaskBranchSupport::SharedOnly("shared only")
    );
}

#[test]
fn data_created_through_one_open_exists_for_the_next() {
    let data = SharedMemoryStore::new(MemoryStore::without_data());
    assert!(!data.open().exists());
    data.open()
        .create(&atm_common::ProjectRecord::of(
            atm_common::ProjectInfo::default(),
            vec![task("T-1")],
        ))
        .unwrap();
    let next = data.open();
    assert!(next.exists());
    assert_eq!(ids(next.as_ref()), ["T-1"]);
}

/// A subscriber is told of any open's write once the data is let go, so it may open the project again (the app's
/// check of what a page shows does); a dropped subscription is told nothing
#[test]
fn every_subscription_is_told_of_any_opens_writes_and_may_open_it_again() {
    let data = shared();
    let (sender, received) = mpsc::channel();
    let reopening = data.clone();
    let subscription = data
        .open()
        .subscribe(std::sync::Arc::new(move || {
            let tasks = ids(reopening.open().as_ref()).len();
            sender.send(tasks).unwrap();
        }))
        .unwrap();
    add(data.open().as_mut(), "T-2");
    assert_eq!(
        received.try_recv(),
        Ok(2),
        "told, after the write, by another open"
    );
    drop(subscription);
    add(data.open().as_mut(), "T-3");
    assert!(received.try_recv().is_err(), "nothing once dropped");
}
