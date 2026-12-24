//! The sprints and releases routes on a project in memory: atm-lib's answers, a 304 until the task data changes, each
//! under a tag of its own; task data over the limit and a project that can't be opened their errors.

use atm_common::test_dir::TestDir;
use atm_lib::runtime::MemoryRuntime;
use atm_lib::workspaces::{MAX_SERVED_BYTES, StoreStamp};
use axum::http::{HeaderMap, StatusCode};
use serde_json::json;

use super::*;
use crate::routes::test_support::{
    add_task, answer, claim, having, plain, project_with, unopenable,
};

type PlanRoute = fn(&Member, &HeaderMap) -> Response;

/// A project with a sprint and a release, T-1 in the sprint and the release
fn fixture() -> MemoryRuntime {
    MemoryRuntime::of(project_with(
        &json!([
            {"id": "T-1", "name": "One", "status": "todo", "sprint": "S1", "release": "1.0"},
            {"id": "T-2", "name": "Two", "status": "todo"}
        ]),
        &json!({"project": "App", "sprints": [{"id": "S1"}], "releases": [{"id": "1.0"}]}),
    ))
}

#[test]
fn the_sprints_and_releases_are_atm_libs_tagged() {
    let member = fixture().member("p1");
    let sprints = answer(get_sprints(&member, &plain()));
    assert_eq!(sprints.status, StatusCode::OK);
    assert_ne!(sprints.tag(), "");
    assert_eq!(
        sprints.unstamped(),
        json!(member.sprints().expect("atm-lib's"))
    );
    assert_eq!(sprints.unstamped()["sprints"][0]["id"], json!("S1"));
    assert_eq!(sprints.unstamped()["backlog"], json!(1));
    let releases = answer(get_releases(&member, &plain()));
    assert_eq!(releases.status, StatusCode::OK);
    assert_eq!(
        releases.unstamped(),
        json!(member.releases().expect("atm-lib's"))
    );
    assert_eq!(releases.unstamped()["releases"][0]["id"], json!("1.0"));
    assert_eq!(releases.unstamped()["releases"][0]["total"], json!(1));
    assert_ne!(releases.tag(), sprints.tag(), "a tag of its own");
}

#[test]
fn each_is_a_304_until_the_task_data_changes() {
    let routes: [(&str, PlanRoute); 2] = [("sprints", get_sprints), ("releases", get_releases)];
    for (name, route) in routes {
        let fixture = fixture();
        let tag = answer(route(&fixture.member("p1"), &plain())).tag();
        let again = answer(route(&fixture.member("p1"), &having(&tag)));
        assert_eq!(again.status, StatusCode::NOT_MODIFIED, "{name}");
        assert_eq!(again.body, b"", "{name}");
        assert_eq!(again.tag(), tag, "{name}");
        // A claim isn't the task data: still unchanged
        claim(&fixture, "T-1", "claude:a", "/main", "2026-05-01T10:00:00Z");
        let claimed = answer(route(&fixture.member("p1"), &having(&tag)));
        assert_eq!(claimed.status, StatusCode::NOT_MODIFIED, "{name}");
        // A task written is
        add_task(
            &fixture,
            &json!({"id": "T-3", "name": "Three", "status": "todo", "sprint": "S1", "release": "1.0"}),
        );
        let changed = answer(route(&fixture.member("p1"), &having(&tag)));
        assert_eq!(changed.status, StatusCode::OK, "{name}");
        assert_ne!(changed.tag(), tag, "{name}");
    }
}

#[test]
fn task_data_too_large_or_a_project_that_cant_be_opened_is_its_error() {
    let routes: [(&str, PlanRoute); 2] = [("sprints", get_sprints), ("releases", get_releases)];
    for (name, route) in routes {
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
            answer(route(&over, &plain())).status,
            StatusCode::PAYLOAD_TOO_LARGE,
            "{name}"
        );
        let dir = TestDir::new();
        let broken = answer(route(&unopenable(&dir), &plain()));
        assert_ne!(broken.status, StatusCode::OK, "{name}");
        assert_ne!(broken.error(), "", "{name}");
    }
}
