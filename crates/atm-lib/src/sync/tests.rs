use atm_common::sync_status::SyncOutcome;
use atm_db::MemoryStore;
use serde_json::json;

use super::{sync, sync_if_due};
use crate::runtime::MemoryRuntime;

#[test]
fn a_due_sync_asks_each_store_and_each_answers_what_it_did() {
    let store = MemoryStore::new(Vec::new(), Vec::new(), json!({}).as_object().unwrap()).unwrap();
    let project = MemoryRuntime::of(store).open("p1");
    let report = sync_if_due(&project).unwrap();
    assert!(matches!(report.tasks, SyncOutcome::NothingToSync(_)));
    assert!(matches!(report.reviews, SyncOutcome::NothingToSync(_)));
}

#[test]
fn each_store_answers_what_it_did() {
    let store = MemoryStore::new(Vec::new(), Vec::new(), json!({}).as_object().unwrap()).unwrap();
    let project = MemoryRuntime::of(store).open("p1");
    let report = sync(&project).unwrap();
    assert!(matches!(report.tasks, SyncOutcome::NothingToSync(_)));
    assert!(matches!(report.reviews, SyncOutcome::NothingToSync(_)));
    assert_eq!(
        serde_json::to_value(report).unwrap()["tasks"]["outcome"],
        json!("nothing_to_sync")
    );
}
