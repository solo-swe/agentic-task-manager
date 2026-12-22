//! The conversation's rules (who writes, who resolves, what a thread is) are atm-common's and atm-lib's and their
//! tests'; the checks before a change reaches a route (Host, Origin, session token, JSON, its size) are
//! `serve_request`'s, as for reviews. Here, on fixtures: which route each method and resource reach, what each change
//! writes and the status it answers, and the refusals it maps.

use atm_lib::MemoryStore;
use atm_lib::runtime::MemoryRuntime;
use serde_json::{Value, json};

use super::super::test_support::{Answer, answer, project_with};
use super::*;

const TASK: &str = "/api/v2/workspaces/default/projects/p1/tasks/T-1/comments";

/// A project with the to-do task T-1
fn todo() -> MemoryStore {
    project_with(&json!([{"id": "T-1", "status": "todo"}]), &json!({}))
}

fn send_to(fixture: &MemoryRuntime, method: &Method, path: &str, body: Value) -> Answer {
    answer(serve_conversation_change(
        &Projects::of(fixture.workspaces()),
        method,
        path,
        &super::super::tests::body(body),
    ))
}

fn send(fixture: &MemoryRuntime, method: &Method, resource: &str, body: Value) -> Answer {
    send_to(fixture, method, &format!("{TASK}{resource}"), body)
}

/// T-1's conversation as stored
fn stored(fixture: &MemoryRuntime) -> Value {
    let project = fixture.member("p1").project().unwrap();
    let task = project
        .store()
        .get_task(&atm_common::TaskId::parse("T-1").unwrap())
        .unwrap()
        .cloned()
        .unwrap();
    json!(task)["comments"].clone()
}

#[test]
fn only_a_tasks_conversation_takes_changes() {
    for (path, ok) in [
        (
            "/api/v2/workspaces/w/projects/p1/tasks/ATM-3/comments",
            true,
        ),
        (
            "/api/v2/workspaces/w/projects/p1/tasks/ATM-3/comments/c1/resolution",
            true,
        ),
        ("/api/v2/workspaces/w/projects/p1/tasks/ATM-3", false),
        ("/api/v2/workspaces/w/projects/p1/tasks", false),
        ("/api/v2/workspaces/w/projects/p1/tasks//comments", false),
        (
            "/api/v2/workspaces//projects/p1/tasks/ATM-3/comments",
            false,
        ),
        ("/api/v1/projects/p1/tasks/ATM-3/comments", false),
        ("/api/v2/workspaces/w/projects/p1/inbox/IN-3/replies", false),
    ] {
        assert_eq!(is_conversation_path(path), ok, "{path}");
    }
}

/// A thread started, replied to and resolved, as the user at the machine: each 201 with the thread as it is now,
/// never kept
#[test]
fn a_thread_is_started_replied_to_and_resolved_by_the_user() {
    let fixture = MemoryRuntime::of(todo());
    let started = send(
        &fixture,
        &Method::POST,
        "",
        json!({"text": "Which way?", "issue": true}),
    );
    assert_eq!(started.status, StatusCode::CREATED);
    assert_eq!(started.header("cache-control"), "no-store");
    let thread = started.unstamped()["thread"].clone();
    assert_eq!(
        (&thread["id"], &thread["open"]),
        (&json!("c1"), &json!(true))
    );
    let replied = send(
        &fixture,
        &Method::POST,
        "",
        json!({"text": "This way", "reply_to": "c1"}),
    );
    assert_eq!(replied.status, StatusCode::CREATED);
    assert_eq!(
        replied.unstamped()["thread"]["comments"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
    let resolved = send(&fixture, &Method::POST, "/c1/resolution", json!({}));
    assert_eq!(resolved.status, StatusCode::CREATED);
    assert_eq!(resolved.unstamped()["thread"]["open"], json!(false));
    let comments = stored(&fixture);
    assert_eq!(comments.as_array().map(Vec::len), Some(3));
    assert_eq!(comments[2]["resolved"], json!(true));
    assert!(
        !atm_common::actor::is_agent(comments[0]["by"].as_str()),
        "the user, never an agent"
    );
}

#[test]
fn a_task_is_named_by_its_key_too() {
    let keyed = project_with(
        &json!([{"id": "01a00000-0000-7000-8000-000000000001", "number": 3, "status": "todo"}]),
        &json!({"format": 2, "key": "APP", "next_number": 4}),
    );
    let fixture = MemoryRuntime::of(keyed);
    let got = send_to(
        &fixture,
        &Method::POST,
        "/api/v2/workspaces/default/projects/p1/tasks/APP-3/comments",
        json!({"text": "Hello"}),
    );
    assert_eq!(got.status, StatusCode::CREATED, "{:?}", got.unstamped());
}

/// A resource no route has, a method it isn't for, a body it doesn't take, and what atm-lib refuses: each its status,
/// and nothing written
#[test]
fn what_is_refused_is_its_status_and_writes_nothing() {
    let fixture = MemoryRuntime::of(todo());
    send(&fixture, &Method::POST, "", json!({"text": "Discussion"}));
    let before = stored(&fixture);
    for (method, resource, body, status) in [
        (Method::GET, "", json!({}), StatusCode::METHOD_NOT_ALLOWED),
        (
            Method::PATCH,
            "/c1/resolution",
            json!({}),
            StatusCode::METHOD_NOT_ALLOWED,
        ),
        (Method::POST, "/c1", json!({}), StatusCode::NOT_FOUND),
        (
            Method::POST,
            "/c1/resolution/x",
            json!({}),
            StatusCode::NOT_FOUND,
        ),
        (
            Method::POST,
            "//resolution",
            json!({}),
            StatusCode::NOT_FOUND,
        ),
        (
            Method::POST,
            "",
            json!({"text": "x", "by": "claude:a"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::POST,
            "",
            json!({"text": "  "}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::POST,
            "",
            json!({"text": "x", "reply_to": "c9"}),
            StatusCode::NOT_FOUND,
        ),
        (
            Method::POST,
            "/c1/resolution",
            json!({"why": 1}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::POST,
            "/c1/resolution",
            json!({}),
            StatusCode::FORBIDDEN,
        ),
        (
            Method::POST,
            "/c7/resolution",
            json!({}),
            StatusCode::NOT_FOUND,
        ),
    ] {
        let got = send(&fixture, &method, resource, body.clone());
        assert_eq!(got.status, status, "{method} {resource} {body}");
    }
    let unknown = send_to(
        &fixture,
        &Method::POST,
        "/api/v2/workspaces/default/projects/p1/tasks/T-9/comments",
        json!({"text": "x"}),
    );
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    for (path, status) in [
        (
            "/api/v2/workspaces/nowhere/projects/p1/tasks/T-1/comments",
            StatusCode::NOT_FOUND,
        ),
        (
            "/api/v2/workspaces/default/projects/p9/tasks/T-1/comments",
            StatusCode::NOT_FOUND,
        ),
        (
            "/api/v1/projects/p1/tasks/T-1/comments",
            StatusCode::NOT_FOUND,
        ),
    ] {
        assert_eq!(
            send_to(&fixture, &Method::POST, path, json!({"text": "x"})).status,
            status,
            "{path}"
        );
    }
    assert_eq!(stored(&fixture), before);
}
