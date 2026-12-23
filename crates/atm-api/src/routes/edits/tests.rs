//! What a form may change, and by whom, is atm-lib's and its tests' (`edit::form`); the checks before a change reaches
//! the route (Host, Origin, session token, JSON, its size) are `serve_request`'s. Here, on fixtures: the path the route
//! takes, what it writes as the user and answers, and the status of each refusal, nothing written.

use atm_lib::MemoryStore;
use atm_lib::runtime::MemoryRuntime;
use serde_json::{Value, json};

use super::super::test_support::{Answer, answer, project_with};
use super::*;

const T1: &str = "/api/v2/workspaces/default/projects/p1/tasks/T-1";

fn project() -> MemoryStore {
    project_with(
        &json!([
            {"id": "T-1", "name": "One", "status": "todo", "type": "feature", "labels": ["ui"]},
            {"id": "T-2", "name": "Two", "status": "todo"}
        ]),
        &json!({}),
    )
}

fn send_to(fixture: &MemoryRuntime, method: &Method, path: &str, body: Value) -> Answer {
    answer(serve_task_edit(
        &Projects::of(fixture.workspaces()),
        method,
        path,
        &super::super::tests::body(body),
    ))
}

fn stored(fixture: &MemoryRuntime) -> Value {
    let project = fixture.member("p1").project().unwrap();
    let task = project
        .store()
        .get_task(&atm_common::TaskId::parse("T-1").unwrap())
        .unwrap()
        .cloned()
        .unwrap();
    json!(task)
}

#[test]
fn only_one_tasks_path_takes_an_edit() {
    for (path, ok) in [
        ("/api/v2/workspaces/w/projects/p1/tasks/ATM-3", true),
        ("/api/v2/workspaces/w/projects/p1/tasks/ATM-IN-3", true),
        ("/api/v2/workspaces/w/projects/p1/tasks", false),
        ("/api/v2/workspaces/w/projects/p1/tasks/", false),
        (
            "/api/v2/workspaces/w/projects/p1/tasks/ATM-3/comments",
            false,
        ),
        ("/api/v2/workspaces//projects/p1/tasks/ATM-3", false),
        ("/api/v2/workspaces/w/projects//tasks/ATM-3", false),
        ("/api/v1/projects/p1/tasks/ATM-3", false),
    ] {
        assert_eq!(is_task_path(path), ok, "{path}");
    }
}

/// As the user at the machine: 200 with the task as edited and what changed, never kept
#[test]
fn an_edit_writes_as_the_user_and_answers_the_task() {
    let fixture = MemoryRuntime::of(project());
    let got = send_to(
        &fixture,
        &Method::PATCH,
        T1,
        json!({"name": "One, better", "add_labels": ["api"], "add_dependencies": ["T-2"]}),
    );
    assert_eq!(got.status, StatusCode::OK, "{:?}", got.unstamped());
    assert_eq!(got.header("cache-control"), "no-store");
    let body = got.unstamped();
    assert_eq!(body["changed"], json!(["name", "labels", "dependencies"]));
    assert_eq!(body["task"]["name"], json!("One, better"));
    let task = stored(&fixture);
    assert_eq!(task["labels"], json!(["ui", "api"]));
    assert_eq!(task["dependencies"], json!(["T-2"]));
    assert!(
        !atm_common::actor::is_agent(task["updated_by"].as_str()),
        "the user, never an agent"
    );
    let unchanged = send_to(&fixture, &Method::PATCH, T1, json!({"name": "One, better"}));
    assert_eq!(unchanged.status, StatusCode::OK);
    assert_eq!(unchanged.unstamped()["changed"], json!([]));
}

/// A method the path doesn't take, a body it doesn't, what atm-lib refuses, a task or project there isn't: each its
/// status, and nothing written
#[test]
fn what_is_refused_is_its_status_and_writes_nothing() {
    let fixture = MemoryRuntime::of(project());
    let before = stored(&fixture);
    for (method, path, body, status) in [
        (
            Method::POST,
            T1,
            json!({"name": "x"}),
            StatusCode::METHOD_NOT_ALLOWED,
        ),
        (
            Method::PUT,
            T1,
            json!({"name": "x"}),
            StatusCode::METHOD_NOT_ALLOWED,
        ),
        (
            Method::PATCH,
            T1,
            json!({"status": "done"}),
            StatusCode::BAD_REQUEST,
        ),
        (Method::PATCH, T1, json!(["x"]), StatusCode::BAD_REQUEST),
        (
            Method::PATCH,
            T1,
            json!({"name": " "}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::PATCH,
            T1,
            json!({"type": "nope"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::PATCH,
            T1,
            json!({"add_dependencies": ["T-9"]}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::PATCH,
            "/api/v2/workspaces/default/projects/p1/tasks/T-9",
            json!({"name": "x"}),
            StatusCode::NOT_FOUND,
        ),
        (
            Method::PATCH,
            "/api/v2/workspaces/nowhere/projects/p1/tasks/T-1",
            json!({"name": "x"}),
            StatusCode::NOT_FOUND,
        ),
        (
            Method::PATCH,
            "/api/v2/workspaces/default/projects/p9/tasks/T-1",
            json!({"name": "x"}),
            StatusCode::NOT_FOUND,
        ),
        (
            Method::PATCH,
            "/api/v1/projects/p1/tasks/T-1",
            json!({"name": "x"}),
            StatusCode::NOT_FOUND,
        ),
    ] {
        let got = send_to(&fixture, &method, path, body.clone());
        assert_eq!(got.status, status, "{method} {path} {body}");
    }
    assert_eq!(stored(&fixture), before);
}

/// An inbox item is edited by its key through the same route (ADR-020), under the inbox's policy: a decided item is
/// refused (403), an open one edited
#[test]
fn an_inbox_item_is_edited_while_open() {
    let items = project_with(
        &json!([
            {"id": "IN-1", "name": "Open", "status": "created", "collection": "inbox"},
            {"id": "IN-2", "name": "Decided", "status": "discarded", "collection": "inbox"}
        ]),
        &json!({}),
    );
    let fixture = MemoryRuntime::of(items);
    let decided = send_to(
        &fixture,
        &Method::PATCH,
        "/api/v2/workspaces/default/projects/p1/tasks/IN-2",
        json!({"name": "x"}),
    );
    assert_eq!(decided.status, StatusCode::FORBIDDEN);
    assert_eq!(
        decided.error(),
        "a task of the inbox is edited only while it is open"
    );
    let open = send_to(
        &fixture,
        &Method::PATCH,
        "/api/v2/workspaces/default/projects/p1/tasks/IN-1",
        json!({"name": "Open, renamed"}),
    );
    assert_eq!(open.status, StatusCode::OK, "{:?}", open.unstamped());
}
