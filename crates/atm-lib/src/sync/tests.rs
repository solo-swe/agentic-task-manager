use atm_common::sync_status::{SyncOutcome, SyncUrgency};
use atm_db::MemoryStore;
use serde_json::json;

use super::sync;
use crate::runtime::MemoryRuntime;

#[test]
fn each_store_answers_what_it_did_now_or_when_due() {
    let store = MemoryStore::new(Vec::new(), Vec::new(), json!({}).as_object().unwrap()).unwrap();
    let project = MemoryRuntime::of(store).open("p1");
    for urgency in [SyncUrgency::Now, SyncUrgency::WhenDue] {
        let report = sync(&project, urgency).unwrap();
        assert!(matches!(report.tasks, SyncOutcome::NothingToSync(_)));
        assert!(matches!(report.reviews, SyncOutcome::NothingToSync(_)));
        assert_eq!(
            serde_json::to_value(report).unwrap()["tasks"]["outcome"],
            json!("nothing_to_sync")
        );
    }
}
