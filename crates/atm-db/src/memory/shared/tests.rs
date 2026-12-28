use std::sync::mpsc;

use atm_common::{Revision, Task};
use serde_json::{Map, json};

use super::{MemoryStoreOpening, SharedMemoryStore};
use crate::MemoryStore;
use crate::interface::Store;
use crate::task_store::TaskStore;
use crate::test_support::{change, held_tasks};

fn task(id: &str) -> Task {
    serde_json::from_value(json!({"id": id})).expect("a task")
}

fn shared() -> SharedMemoryStore {
    SharedMemoryStore::new(MemoryStore::new(vec![task("T-1")], Vec::new(), &Map::new()).unwrap())
}

fn opened(data: &SharedMemoryStore) -> MemoryStoreOpening {
    match data.open() {
        TaskStore::Memory(opening) => *opening,
        _ => panic!("the memory store opens as itself"),
    }
}

fn add(store: &mut MemoryStoreOpening, id: &str) {
    change(store, &mut |work| {
        work.tasks().push(task(id));
        Ok(())
    })
    .unwrap();
}

fn ids(store: &MemoryStoreOpening) -> Vec<String> {
    held_tasks(store)
        .iter()
        .filter_map(|t| t.id().map(ToString::to_string))
        .collect()
}

#[test]
fn what_one_open_writes_every_open_reads() {
    let data = shared();
    let mut first = opened(&data);
    let earlier = opened(&data);
    add(&mut first, "T-2");
    assert_eq!(ids(&first), ["T-1", "T-2"], "it reads what it wrote");
    assert_eq!(
        ids(&opened(&data)),
        ["T-1", "T-2"],
        "the next open reads it"
    );
    assert_eq!(
        ids(&earlier),
        ["T-1", "T-2"],
        "an earlier open reads the data as it is"
    );
}

#[test]
fn a_change_is_made_on_the_data_as_it_is_then_not_as_the_open_read_it() {
    let data = shared();
    let (mut one, mut other) = (opened(&data), opened(&data));
    add(&mut one, "T-2");
    add(&mut other, "T-3");
    assert_eq!(ids(&other), ["T-1", "T-2", "T-3"], "nothing lost");
    assert_eq!(ids(&opened(&data)), ["T-1", "T-2", "T-3"]);
}

#[test]
fn a_refused_change_writes_nothing_and_says_why() {
    let data = shared();
    let mut open = opened(&data);
    let refused = change(&mut open, &mut |work| {
        work.tasks().push(task("T-2"));
        Err(atm_common::Error::Invalid("no".into()))
    });
    assert_eq!(refused.unwrap_err().to_string(), "no");
    assert_eq!(ids(&opened(&data)), ["T-1"]);
}

#[test]
fn the_stamp_is_the_datas_now_and_moves_with_any_opens_write() {
    let data = shared();
    let reader = opened(&data);
    assert_eq!(reader.stamp().tasks, Some(Revision::counted(0)));
    add(&mut opened(&data), "T-2");
    assert_eq!(reader.stamp().tasks, Some(Revision::counted(1)));
}

#[test]
fn an_open_keeps_a_replica_only_when_its_store_syncs_or_has_clashes() {
    use atm_common::sync_status::{SyncOutcome, SyncState, SyncUrgency};

    use crate::ReplicaSupport;

    let open = opened(&shared());
    let ReplicaSupport::NotKept(why) = open.replica() else {
        panic!("no replica without syncing");
    };
    assert_eq!(why, "this store keeps nothing to sync");
    assert_eq!(
        open.replica().sync(SyncUrgency::Now).unwrap(),
        SyncOutcome::NothingToSync(why)
    );
    assert_eq!(open.replica().clashes().unwrap(), []);

    let syncing = SharedMemoryStore::new(MemoryStore::without_data().with_clashes(Vec::new()));
    let open = opened(&syncing);
    let ReplicaSupport::Kept(replica) = open.replica() else {
        panic!("a replica with clashes");
    };
    assert_eq!(replica.sync(SyncUrgency::Now).unwrap(), SyncOutcome::Synced);
    assert_eq!(replica.sync_status().unwrap().state, SyncState::NeverSynced);
    assert_eq!(replica.clashes().unwrap(), []);
}

#[test]
fn an_open_says_what_its_store_does_of_an_archive_and_task_branches() {
    let open = opened(&shared());
    assert_eq!(
        open.capabilities(),
        crate::StoreCapabilities {
            task_branches: crate::TaskBranchSupport::Supported,
            archive: crate::ArchiveSupport::Kept,
            status_ids: crate::StatusIdSupport::Changeable,
        }
    );
    let none = MemoryStore::without_data()
        .with_archive_support(crate::ArchiveSupport::NotNeeded("none"))
        .with_task_branches(crate::TaskBranchSupport::SharedOnly("shared only"))
        .with_status_ids(crate::StatusIdSupport::Fixed("fixed"));
    let open = opened(&SharedMemoryStore::new(none));
    assert_eq!(
        open.capabilities(),
        crate::StoreCapabilities {
            task_branches: crate::TaskBranchSupport::SharedOnly("shared only"),
            archive: crate::ArchiveSupport::NotNeeded("none"),
            status_ids: crate::StatusIdSupport::Fixed("fixed"),
        }
    );
}

#[test]
fn data_created_through_one_open_exists_for_the_next() {
    let data = SharedMemoryStore::new(MemoryStore::without_data());
    assert!(!opened(&data).exists());
    opened(&data)
        .create(&atm_common::ProjectRecord::of(
            atm_common::Project::default(),
            vec![task("T-1")],
        ))
        .unwrap();
    let next = opened(&data);
    assert!(next.exists());
    assert_eq!(ids(&next), ["T-1"]);
}

#[test]
fn a_write_through_a_dao_reaches_the_shared_data_and_its_listeners() {
    use crate::interface::Dao;
    let data = shared();
    let (sender, received) = mpsc::channel();
    let _subscription = opened(&data)
        .subscribe(std::sync::Arc::new(move || sender.send(()).unwrap()))
        .unwrap();
    let open = opened(&data);
    let made = open.task_dao().unwrap().create(&task("T-2")).unwrap();
    assert_eq!(made, task("T-2"));
    assert_eq!(received.try_recv(), Ok(()), "told of the task");
    assert_eq!(ids(&opened(&data)), ["T-1", "T-2"]);
    let project: atm_common::Project =
        serde_json::from_value(json!({"id": "p1", "project": "Named"})).unwrap();
    let mut projects = open.project_dao().unwrap();
    assert_eq!(
        projects.update(&project).unwrap_err().to_string(),
        "no project p1"
    );
    assert_eq!(projects.create(&project).unwrap(), project);
    assert_eq!(received.try_recv(), Ok(()), "told of the project");
    assert_eq!(
        crate::test_support::held_settings(&opened(&data))
            .unwrap()
            .project_name(),
        Some("Named")
    );
}

#[test]
fn every_subscription_is_told_of_any_opens_writes_and_may_open_it_again() {
    let data = shared();
    let (sender, received) = mpsc::channel();
    let reopening = data.clone();
    let subscription = opened(&data)
        .subscribe(std::sync::Arc::new(move || {
            let tasks = ids(&opened(&reopening)).len();
            sender.send(tasks).unwrap();
        }))
        .unwrap();
    add(&mut opened(&data), "T-2");
    assert_eq!(
        received.try_recv(),
        Ok(2),
        "told, after the write, by another open"
    );
    drop(subscription);
    add(&mut opened(&data), "T-3");
    assert!(received.try_recv().is_err(), "nothing once dropped");
}
