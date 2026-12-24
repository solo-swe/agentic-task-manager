//! The sync route on a project in memory: atm-lib's answer untagged, its status when the store syncs and none when it
//! doesn't.

use atm_common::sync_status::{SyncStatus, SyncTime, WriteQueue};
use atm_lib::runtime::MemoryRuntime;
use axum::http::StatusCode;
use serde_json::json;

use super::*;
use crate::routes::test_support::{answer, project};

#[test]
fn a_store_that_doesnt_sync_answers_none() {
    let member = MemoryRuntime::of(project(&json!([]))).member("p1");
    let answered = answer(get_sync(&member));
    assert_eq!(answered.status, StatusCode::OK);
    assert_eq!(answered.tag(), "", "never cached: it moves with each sync");
    assert_eq!(answered.json(), json!({ "sync": null }));
}

#[test]
fn a_store_that_syncs_answers_its_status() {
    let status = SyncStatus::of(
        Some(SyncTime::from_unix_millis(60_000)),
        Some((SyncTime::from_unix_millis(120_000), "offline".into())),
        WriteQueue::Waiting,
    );
    let member = MemoryRuntime::of(project(&json!([])).with_sync_status(status)).member("p1");
    let answered = answer(get_sync(&member));
    assert_eq!(answered.status, StatusCode::OK);
    assert_eq!(
        answered.json(),
        json!({ "sync": {
            "state": "offline",
            "last_success": "1970-01-01T00:01:00Z",
            "last_failure": { "at": "1970-01-01T00:02:00Z", "message": "offline" },
            "writes": "waiting"
        }})
    );
}
