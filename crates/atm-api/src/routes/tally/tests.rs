//! The tally route on a project in memory: atm-lib's answer for the collection the query names, untagged; a collection
//! atm doesn't know, task data over the limit and a project that can't be opened their errors.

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
            {"id": "T-1", "status": "todo", "labels": ["ui"]},
            {"id": "T-2", "status": "done"},
            {"id": "I-1", "name": "An idea", "status": "open", "collection": "inbox"}
        ]),
        &json!({"project": "App", "key": "APP"}),
    ))
}

#[test]
fn the_tally_is_atm_libs_for_the_collection_named_untagged() {
    let member = fixture().member("p1");
    let tasks = answer(get_tally(&member, &query("")));
    assert_eq!(tasks.status, StatusCode::OK);
    assert_eq!(tasks.tag(), "", "never cached, as the stats aren't");
    let body = tasks.json();
    assert_eq!(body["working"]["tasks"], 2);
    assert_eq!(
        body["working"]["values"]["label"],
        json!([{"value": "ui", "tasks": 1}])
    );
    assert_eq!(body["archived"]["tasks"], 0);
    let inbox = answer(get_tally(&member, &query("collection=inbox"))).json();
    assert_eq!(inbox["working"]["tasks"], 1);
    assert_eq!(
        inbox["working"]["values"]["status"],
        json!([{"value": "open", "tasks": 1}])
    );
}

/// The query's filters, the tasks route's, give the facets (ATM-1234): each group's values among the tasks the others
/// keep; the totals stay the list's
#[test]
fn the_querys_filters_give_the_facets() {
    let member = fixture().member("p1");
    let body = answer(get_tally(&member, &query("status=todo&label=ui&label=api"))).json();
    assert_eq!(body["working"]["tasks"], 2);
    // T-2, done, has no label: the labels drop it from the status's facet
    assert_eq!(
        body["working"]["facets"]["status"],
        json!({"tasks": 1, "values": [{"value": "todo", "tasks": 1}], "none": 0})
    );
    let body = answer(get_tally(&member, &query("status=todo"))).json();
    assert_eq!(
        body["working"]["facets"]["status"],
        json!({"tasks": 2, "values": [{"value": "done", "tasks": 1}, {"value": "todo", "tasks": 1}], "none": 0})
    );
    assert_eq!(
        body["working"]["facets"]["label"],
        json!({"tasks": 1, "values": [{"value": "ui", "tasks": 1}], "none": 0})
    );
    assert_eq!(body["working"]["facets"]["matching"], 1);
    // `:none` (ATM-1237): the tasks with no label, T-2, which the label facet counts as its none
    let body = answer(get_tally(&member, &query("label=%3Anone"))).json();
    assert_eq!(body["working"]["facets"]["matching"], 1);
    assert_eq!(body["working"]["facets"]["label"]["none"], 1);
}

#[test]
fn an_unknown_collection_or_sprint_is_400() {
    let unknown = answer(get_tally(&fixture().member("p1"), &query("sprint=Nope")));
    assert_eq!(unknown.status, StatusCode::BAD_REQUEST);
    let refused = answer(get_tally(
        &fixture().member("p1"),
        &query("collection=nope"),
    ));
    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
    assert_ne!(refused.error(), "");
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
        answer(get_tally(&over, &query(""))).status,
        StatusCode::PAYLOAD_TOO_LARGE
    );
    let dir = TestDir::new();
    let broken = answer(get_tally(&unopenable(&dir), &query("")));
    assert_ne!(broken.status, StatusCode::OK);
    assert_ne!(broken.error(), "");
}
