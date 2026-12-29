use atm_common::test_dir::TestDir;
use atm_lib::runtime::MemoryRuntime;
use atm_lib::workspaces::{MAX_SERVED_BYTES, StoreStamp};
use axum::http::StatusCode;
use axum::response::Response;
use serde_json::json;

use super::*;
use crate::routes::test_support::{answer, project_with, query, unopenable};

type Route = fn(&Member, &Query) -> Response;

const ROUTES: [(&str, Route); 2] = [("graph", get_graph_page), ("progress", get_progress_page)];

fn fixture() -> MemoryRuntime {
    MemoryRuntime::of(project_with(
        &json!([
            {"id": "T-1", "status": "todo", "sprint": "S", "dependencies": ["T-2"]},
            {"id": "T-2", "status": "done", "sprint": "S", "completed_at": "2026-05-01T00:00:00Z"},
            {"id": "T-3", "status": "todo"}
        ]),
        &json!({
            "project": "App",
            "key": "APP",
            "sprints": [{"id": "S", "state": "active"}],
            "releases": [{"id": "R"}]
        }),
    ))
}

#[test]
fn the_graph_page_is_the_heading_and_the_graph_untagged() {
    let member = fixture().member("p1");
    let page = answer(get_graph_page(&member, &query("sprint=%3Aactive")));
    assert_eq!(page.status, StatusCode::OK);
    assert_eq!(page.tag(), "", "never cached, as the stats aren't");
    let body = page.json();
    assert_eq!(body["heading"]["tally"]["working"]["tasks"], 3);
    assert_eq!(body["graph"], json!(member.graph().unwrap()));
    assert!(body["generated_at"].is_string());
}

#[test]
fn the_progress_page_is_the_heading_with_the_release_notes_and_the_history_untagged() {
    let member = fixture().member("p1");
    let page = answer(get_progress_page(&member, &query("")));
    assert_eq!(page.status, StatusCode::OK);
    assert_eq!(page.tag(), "");
    let body = page.json();
    assert!(body["heading"]["releases"]["releases"][0]["notes"].is_object());
    assert_eq!(body["history"], json!(member.history().unwrap()));
    assert!(body["generated_at"].is_string());
}

#[test]
fn a_refresh_since_the_pages_cursor_is_atm_libs_changes_or_the_whole_page_tagged_as_which() {
    let member = fixture().member("p1");
    for (name, route) in ROUTES {
        let page = answer(route(&member, &query(""))).json();
        let cursor = page["cursor"].as_str().unwrap().to_owned();
        let refresh = answer(route(&member, &query(&format!("since={cursor}")))).json();
        assert_eq!(refresh["answer"], "changes", "{name}: {refresh}");
        assert_eq!(refresh["cursor"], json!(cursor), "{name}");
        assert_eq!(refresh["removed"], json!([]), "{name}");
        let other = answer(route(&member, &query("since=elsewhere"))).json();
        assert_eq!(other["answer"], "page", "{name}");
        assert!(other["heading"]["facts"].is_object(), "{name}");
    }
}

#[test]
fn an_unknown_sprint_or_a_bad_filter_is_400() {
    let member = fixture().member("p1");
    for (name, route) in ROUTES {
        for asked in ["sprint=Nope", "only=not%20an%20id"] {
            let refused = answer(route(&member, &query(asked)));
            assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{name} {asked}");
            assert_ne!(refused.error(), "");
        }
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
    let dir = TestDir::new();
    let unopened = unopenable(&dir);
    for (name, route) in ROUTES {
        assert_eq!(
            answer(route(&over, &query(""))).status,
            StatusCode::PAYLOAD_TOO_LARGE,
            "{name}"
        );
        let broken = answer(route(&unopened, &query("")));
        assert_ne!(broken.status, StatusCode::OK, "{name}");
        assert_ne!(broken.error(), "");
    }
}
