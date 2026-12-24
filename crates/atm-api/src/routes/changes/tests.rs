//! A workspace's changes, waited for: answered as soon as the project changes, after the wait with none, and refused
//! for a project the workspace hasn't.

use std::time::{Duration, Instant};

use atm_lib::runtime::MemoryRuntime;
use axum::http::StatusCode;
use serde_json::json;

use super::*;
use crate::routes::test_support::{add_task, answer, project, query, workspace_named};

/// A workspace `default` listing `p1`, with no tasks
fn fixture() -> MemoryRuntime {
    MemoryRuntime::of(project(&json!([])))
}

/// A task written to `p1` while its changes are waited for: answered at once, long before the wait is over
#[test]
fn a_change_to_the_project_is_answered_at_once() {
    let atm = fixture();
    let workspace = atm.workspaces().get(&workspace_named("default")).unwrap();
    let started = Instant::now();
    let answered = std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(100));
            add_task(&atm, &json!({"id": "T-1", "name": "New", "status": "todo"}));
        });
        answer(wait_for_changes(
            &workspace,
            &query("project=p1"),
            Duration::from_secs(30),
        ))
    });
    assert_eq!(answered.status, StatusCode::NO_CONTENT);
    assert_eq!(answered.body, b"");
    assert!(
        started.elapsed() < Duration::from_secs(20),
        "{:?}",
        started.elapsed()
    );
}

/// With no change, the request is answered when the wait is over, the same way: the page reads again all the same
#[test]
fn with_no_change_it_is_answered_when_the_wait_is_over() {
    let atm = fixture();
    let workspace = atm.workspaces().get(&workspace_named("default")).unwrap();
    for asked in ["", "project=p1"] {
        let started = Instant::now();
        let answered = answer(wait_for_changes(
            &workspace,
            &query(asked),
            Duration::from_millis(50),
        ));
        assert_eq!(answered.status, StatusCode::NO_CONTENT, "{asked}");
        assert!(started.elapsed() >= Duration::from_millis(50), "{asked}");
    }
    assert!(
        QUIET_WAIT < Duration::from_secs(30),
        "under what a browser waits"
    );
}

/// A project the workspace doesn't list, a path among them, is not found, at once
#[test]
fn a_project_it_hasnt_is_refused_at_once() {
    let atm = fixture();
    let workspace = atm.workspaces().get(&workspace_named("default")).unwrap();
    for asked in ["project=p9", "project=..%2Fp1"] {
        let started = Instant::now();
        let answered = answer(wait_for_changes(
            &workspace,
            &query(asked),
            Duration::from_secs(30),
        ));
        assert_eq!(
            answered.status,
            StatusCode::NOT_FOUND,
            "{asked}: {}",
            answered.error()
        );
        assert!(started.elapsed() < Duration::from_secs(20), "{asked}");
    }
}

/// `…/<w>/changes` is the route: its refusal is the route's own, not the dispatch's "not found"
#[test]
fn the_workspaces_changes_path_reaches_it() {
    let atm = fixture();
    let projects = crate::routes::Projects::of(atm.workspaces());
    let answered = answer(crate::routes::serve(
        &projects,
        "/api/v2/workspaces/default/changes",
        crate::routes::QueryString("project=p9"),
        &crate::routes::test_support::plain(),
    ));
    assert_eq!(answered.status, StatusCode::NOT_FOUND);
    assert_ne!(answered.error(), "not found");
}
