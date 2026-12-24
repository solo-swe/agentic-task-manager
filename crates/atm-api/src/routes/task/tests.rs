//! The one-task route on a project in memory: atm-lib's answer for the task the key names in the collection the query
//! names, untagged; a key that names no task, a collection atm doesn't know, task data over the limit and a project
//! that can't be opened their errors.

use atm_common::test_dir::TestDir;
use atm_lib::runtime::MemoryRuntime;
use atm_lib::workspaces::{MAX_SERVED_BYTES, StoreStamp};
use axum::http::StatusCode;
use serde_json::json;

use super::*;
use crate::routes::test_support::{answer, project_with, query, unopenable};

fn fixture() -> MemoryRuntime {
    MemoryRuntime::of(project_with(
        &json!([
            {"id": "T-1", "name": "One", "status": "todo", "dependencies": ["T-2"]},
            {"id": "T-2", "name": "Two", "status": "done"},
            {"id": "I-1", "name": "An idea", "status": "open", "collection": "inbox"}
        ]),
        &json!({"project": "App"}),
    ))
}

#[test]
fn the_task_is_atm_libs_with_the_tasks_it_links_untagged() {
    let member = fixture().member("p1");
    let one = answer(get_task(&member, "T-1", &query("")));
    assert_eq!(one.status, StatusCode::OK);
    assert_eq!(
        one.tag(),
        "",
        "never cached: the page asks again with each change"
    );
    let body = one.json();
    assert_eq!(body["task"]["name"], "One");
    assert_eq!(body["derived"]["linked"][0]["id"], "T-2");
    assert_eq!(body["derived"]["linked"][0]["status"], "done");
    let idea = answer(get_task(&member, "I-1", &query("collection=inbox"))).json();
    assert_eq!(idea["task"]["name"], "An idea");
}

#[test]
fn a_key_of_no_task_of_the_collection_is_404_and_an_unknown_collection_400() {
    let member = fixture().member("p1");
    for (key, q) in [("T-9", ""), ("I-1", ""), ("T-1", "collection=inbox")] {
        let refused = answer(get_task(&member, key, &query(q)));
        assert_eq!(refused.status, StatusCode::NOT_FOUND, "{key} {q}");
        assert_ne!(refused.error(), "");
    }
    let refused = answer(get_task(&member, "T-1", &query("collection=nope")));
    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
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
        answer(get_task(&over, "T-1", &query(""))).status,
        StatusCode::PAYLOAD_TOO_LARGE
    );
    let dir = TestDir::new();
    let broken = answer(get_task(&unopenable(&dir), "T-1", &query("")));
    assert_ne!(broken.status, StatusCode::OK);
    assert_ne!(broken.error(), "");
}
