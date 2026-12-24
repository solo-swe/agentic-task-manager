//! The history route on a project in memory: atm-lib's answer, untagged; task data over the limit and a project that
//! can't be opened their errors.

use atm_common::test_dir::TestDir;
use atm_lib::runtime::MemoryRuntime;
use atm_lib::workspaces::{MAX_SERVED_BYTES, StoreStamp};
use axum::http::StatusCode;
use serde_json::json;

use super::*;
use crate::routes::test_support::{answer, project_with, unopenable};

fn fixture() -> MemoryRuntime {
    MemoryRuntime::of(project_with(
        &json!([
            {"id": "T-1", "name": "One", "status": "done", "created_at": "2026-01-01T09:00:00Z",
             "completed_at": "2026-01-01T10:30:00Z"},
            {"id": "T-2", "name": "Two", "status": "todo"}
        ]),
        &json!({"project": "App"}),
    ))
}

#[test]
fn the_history_is_atm_libs_untagged() {
    let member = fixture().member("p1");
    let got = answer(get_history(&member));
    assert_eq!(got.status, StatusCode::OK);
    assert_eq!(
        got.tag(),
        "",
        "never cached: the page asks again with each change"
    );
    assert_eq!(got.json(), json!(member.history().expect("atm-lib's")));
    assert_eq!(
        got.json()["working"][0]["completed_at"],
        "2026-01-01T10:30:00Z"
    );
}

#[test]
fn task_data_too_large_or_a_project_that_cant_be_opened_is_its_error() {
    let found = fixture().member("p1");
    let over = Member {
        entry: found.entry.clone(),
        stamp: StoreStamp {
            size: MAX_SERVED_BYTES.next(),
            ..found.stamp.clone()
        },
        runtime: found.runtime.clone(),
    };
    assert_eq!(
        answer(get_history(&over)).status,
        StatusCode::PAYLOAD_TOO_LARGE
    );
    let dir = TestDir::new();
    let broken = answer(get_history(&unopenable(&dir)));
    assert_ne!(broken.status, StatusCode::OK);
    assert_ne!(broken.error(), "");
}
