use atm_common::sync_status::{SyncState, SyncStatus, SyncTime, WriteQueue};
use atm_db::MemoryStore;
use serde_json::{Map, json};

use super::sync_answer;
use crate::runtime::MemoryRuntime;

fn store() -> MemoryStore {
    MemoryStore::new(Vec::new(), Vec::new(), &Map::new()).unwrap()
}

/// ATM-1215: a store that doesn't sync has no status, and the page no sync line
#[test]
fn a_project_whose_store_doesnt_sync_has_none() {
    let p = MemoryRuntime::of(store()).open("p1");
    assert_eq!(json!(sync_answer(&p).unwrap()), json!({ "sync": null }));
}

/// One that syncs answers its store's status, as recorded
#[test]
fn a_project_whose_store_syncs_answers_its_status() {
    let status = SyncStatus::of(
        Some(SyncTime::from_unix_millis(1_000)),
        Some((SyncTime::from_unix_millis(2_000), "offline".into())),
        WriteQueue::Waiting,
    );
    let p = MemoryRuntime::of(store().with_sync_status(status.clone())).open("p1");
    let answer = sync_answer(&p).unwrap();
    assert_eq!(
        answer.sync.as_ref().map(|s| s.state),
        Some(SyncState::Offline)
    );
    assert_eq!(answer.sync, Some(status));
}
