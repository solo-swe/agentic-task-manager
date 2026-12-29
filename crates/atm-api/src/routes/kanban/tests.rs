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
            {"id": "T-1", "status": "todo", "sprint": "S"},
            {"id": "T-2", "status": "done", "sprint": "S"},
            {"id": "T-3", "status": "todo"}
        ]),
        &json!({"project": "App", "key": "APP", "sprints": [{"id": "S", "state": "active"}]}),
    ))
}

fn column_ids(body: &serde_json::Value, status: &str) -> Vec<String> {
    body["columns"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["statuses"] == json!([status]))
        .unwrap()["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["task"]["id"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn the_kanban_page_is_atm_libs_for_the_querys_filters_untagged() {
    let member = fixture().member("p1");
    let page = answer(get_kanban(&member, &query("sprint=%3Aactive")));
    assert_eq!(page.status, StatusCode::OK);
    assert_eq!(page.tag(), "", "never cached, as the stats aren't");
    let body = page.json();
    assert_eq!(column_ids(&body, "todo"), ["T-1"]);
    assert_eq!(column_ids(&body, "done"), ["T-2"]);
    assert_eq!(body["heading"]["tally"]["working"]["tasks"], 3);
    assert_eq!(
        body["heading"]["facets"]["working"]["facets"]["matching"],
        2
    );
    assert_eq!(body["heading"]["facts"]["meta"]["key"], "APP");
    assert!(body["generated_at"].is_string());
    let backlog = answer(get_kanban(&member, &query("sprint=%3Abacklog"))).json();
    assert_eq!(column_ids(&backlog, "todo"), ["T-3"]);
}

#[test]
fn a_refresh_since_the_pages_cursor_is_atm_libs_changes_or_the_whole_page_tagged_as_which() {
    let member = fixture().member("p1");
    let page = answer(get_kanban(&member, &query("sprint=%3Aactive"))).json();
    let cursor = page["cursor"].as_str().unwrap().to_owned();
    let since = format!("sprint=%3Aactive&since={cursor}");
    let refresh = answer(get_kanban(&member, &query(&since)));
    assert_eq!(refresh.status, StatusCode::OK);
    let body = refresh.json();
    assert_eq!(body["answer"], "changes", "{body}");
    assert_eq!(body["cursor"], json!(cursor));
    assert_eq!(body["columns"], json!([]));
    assert!(body["generated_at"].is_string());
    let other = answer(get_kanban(&member, &query("since=elsewhere"))).json();
    assert_eq!(other["answer"], "page");
    assert_eq!(column_ids(&other, "todo"), ["T-1", "T-3"]);
}

#[test]
fn an_unknown_sprint_or_a_bad_filter_is_400() {
    let member = fixture().member("p1");
    assert_eq!(
        answer(get_kanban(&member, &query("sprint=Nope"))).status,
        StatusCode::BAD_REQUEST
    );
    let refused = answer(get_kanban(&member, &query("only=not%20an%20id")));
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
        answer(get_kanban(&over, &query(""))).status,
        StatusCode::PAYLOAD_TOO_LARGE
    );
    let dir = TestDir::new();
    let broken = answer(get_kanban(&unopenable(&dir), &query("")));
    assert_ne!(broken.status, StatusCode::OK);
    assert_ne!(broken.error(), "");
}
