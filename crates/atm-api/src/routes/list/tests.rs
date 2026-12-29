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
            {"id": "T-1", "status": "todo", "sprint": "S", "labels": ["ui"]},
            {"id": "T-2", "status": "done", "sprint": "S"},
            {"id": "T-3", "status": "todo"}
        ]),
        &json!({"project": "App", "key": "APP", "sprints": [{"id": "S", "state": "active"}]}),
    ))
}

fn group_ids(body: &serde_json::Value) -> Vec<(String, Vec<String>)> {
    body["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| {
            (
                g["key"].as_str().unwrap().to_owned(),
                g["tasks"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|t| t["task"]["id"].as_str().unwrap().to_owned())
                    .collect(),
            )
        })
        .collect()
}

fn group(key: &str, ids: &[&str]) -> (String, Vec<String>) {
    (
        key.to_owned(),
        ids.iter().map(ToString::to_string).collect(),
    )
}

#[test]
fn the_list_page_is_atm_libs_grouped_by_sprint_unless_the_query_says_by_what_untagged() {
    let member = fixture().member("p1");
    let page = answer(get_list(&member, &query("")));
    assert_eq!(page.status, StatusCode::OK);
    assert_eq!(page.tag(), "", "never cached, as the stats aren't");
    let body = page.json();
    assert_eq!(
        group_ids(&body),
        [group("S", &["T-1", "T-2"]), group(":backlog", &["T-3"])]
    );
    assert_eq!(body["heading"]["tally"]["working"]["tasks"], 3);
    assert!(body["generated_at"].is_string());
    let by_label = answer(get_list(&member, &query("by=label&status=todo"))).json();
    assert_eq!(
        group_ids(&by_label),
        [group("ui", &["T-1"]), group(":none", &["T-3"])]
    );
    let whole = answer(get_list(&member, &query("by=none&sort=priority"))).json();
    assert_eq!(group_ids(&whole)[0].0, "all");
    let asked = answer(get_list(&member, &query("group=%3Abacklog"))).json();
    assert_eq!(group_ids(&asked), [group(":backlog", &["T-3"])]);
}

#[test]
fn a_refresh_since_the_pages_cursor_is_atm_libs_changes_or_the_whole_page_tagged_as_which() {
    let member = fixture().member("p1");
    let page = answer(get_list(&member, &query("by=label"))).json();
    let cursor = page["cursor"].as_str().unwrap().to_owned();
    let refresh = answer(get_list(
        &member,
        &query(&format!("by=label&since={cursor}")),
    ))
    .json();
    assert_eq!(refresh["answer"], "changes", "{refresh}");
    assert_eq!(refresh["cursor"], json!(cursor));
    assert_eq!(refresh["groups"], json!([]));
    let other = answer(get_list(&member, &query("since=elsewhere"))).json();
    assert_eq!(other["answer"], "page");
    assert_eq!(
        group_ids(&other),
        [group("S", &["T-1", "T-2"]), group(":backlog", &["T-3"])]
    );
    let refused = answer(get_list(&member, &query("by=status&since=elsewhere")));
    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
}

#[test]
fn an_unknown_grouping_sprint_or_a_bad_filter_is_400() {
    let member = fixture().member("p1");
    for asked in ["by=status", "sprint=Nope", "only=not%20an%20id"] {
        let refused = answer(get_list(&member, &query(asked)));
        assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{asked}");
        assert_ne!(refused.error(), "");
    }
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
        answer(get_list(&over, &query(""))).status,
        StatusCode::PAYLOAD_TOO_LARGE
    );
    let dir = TestDir::new();
    let broken = answer(get_list(&unopenable(&dir), &query("")));
    assert_ne!(broken.status, StatusCode::OK);
    assert_ne!(broken.error(), "");
}
