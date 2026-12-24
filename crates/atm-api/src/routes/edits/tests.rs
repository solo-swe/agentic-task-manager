use atm_lib::MemoryStore;
use atm_lib::inbox::{self, Listing};
use atm_lib::runtime::MemoryRuntime;
use serde_json::{Value, json};

use super::super::test_support::{Answer, answer, project_with};
use super::*;

const TASKS: &str = "/api/v2/workspaces/default/projects/p1/tasks";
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
    answer(serve_task_change(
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
fn only_a_projects_tasks_a_task_and_its_status_take_changes() {
    for (path, ok) in [
        ("/api/v2/workspaces/w/projects/p1/tasks", true),
        ("/api/v2/workspaces/w/projects/p1/tasks/ATM-3", true),
        ("/api/v2/workspaces/w/projects/p1/tasks/ATM-IN-3", true),
        (
            "/api/v2/workspaces/w/projects/p1/tasks/ATM-IN-3/status",
            true,
        ),
        ("/api/v2/workspaces/w/projects/p1/tasks/", false),
        ("/api/v2/workspaces/w/projects/p1/tasks/ATM-3/", false),
        (
            "/api/v2/workspaces/w/projects/p1/tasks/ATM-3/comments",
            false,
        ),
        (
            "/api/v2/workspaces/w/projects/p1/tasks/ATM-3/status/x",
            false,
        ),
        ("/api/v2/workspaces/w/projects/p1/tasks/ATM-3/undo", true),
        ("/api/v2/workspaces/w/projects/p1/tasks/ATM-3/redo", true),
        (
            "/api/v2/workspaces/w/projects/p1/tasks/ATM-3/changes",
            false,
        ),
        ("/api/v2/workspaces//projects/p1/tasks/ATM-3", false),
        ("/api/v2/workspaces/w/projects//tasks/ATM-3", false),
        ("/api/v2/workspaces/w/projects/p1/inbox", false),
        ("/api/v1/projects/p1/tasks/ATM-3", false),
    ] {
        assert_eq!(is_task_path(path), ok, "{path}");
    }
}

#[test]
fn a_method_and_resource_reach_their_route() {
    for (method, resource, routed) in [
        (Method::POST, vec![], Ok(Route::Add)),
        (Method::PATCH, vec!["T-1"], Ok(Route::Edit("T-1"))),
        (
            Method::PUT,
            vec!["IN-1", "status"],
            Ok(Route::MoveStatus("IN-1")),
        ),
        (Method::POST, vec!["T-1", "undo"], Ok(Route::Undo("T-1"))),
        (Method::POST, vec!["T-1", "redo"], Ok(Route::Redo("T-1"))),
        (
            Method::GET,
            vec!["T-1", "undo"],
            Err(StatusCode::METHOD_NOT_ALLOWED),
        ),
        (Method::GET, vec![], Err(StatusCode::METHOD_NOT_ALLOWED)),
        (Method::PATCH, vec![], Err(StatusCode::METHOD_NOT_ALLOWED)),
        (
            Method::POST,
            vec!["T-1"],
            Err(StatusCode::METHOD_NOT_ALLOWED),
        ),
        (
            Method::DELETE,
            vec!["T-1"],
            Err(StatusCode::METHOD_NOT_ALLOWED),
        ),
        (
            Method::POST,
            vec!["IN-1", "status"],
            Err(StatusCode::METHOD_NOT_ALLOWED),
        ),
        (
            Method::PATCH,
            vec!["IN-1", "status"],
            Err(StatusCode::METHOD_NOT_ALLOWED),
        ),
        (
            Method::PUT,
            vec!["IN-1", "state"],
            Err(StatusCode::NOT_FOUND),
        ),
        (
            Method::PUT,
            vec!["IN-1", "status", "x"],
            Err(StatusCode::NOT_FOUND),
        ),
    ] {
        assert_eq!(
            route(&method, &resource).map_err(|(status, _)| status),
            routed,
            "{method} {resource:?}"
        );
    }
}

fn app() -> MemoryStore {
    project_with(
        &json!([{"id": "T-1", "name": "One", "status": "todo"}]),
        &json!({"project": "App", "key": "APP"}),
    )
}

fn items(fixture: &MemoryRuntime) -> Value {
    let page = inbox::list(
        &fixture.member("p1").project().unwrap(),
        Listing::All,
        false,
    )
    .unwrap();
    let page = serde_json::to_value(&page).unwrap();
    json!(
        page["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| json!([i["id"], i["text"], i["state"]]))
            .collect::<Vec<_>>()
    )
}

#[test]
fn an_inbox_item_is_added_and_moved_as_the_user() {
    let fixture = MemoryRuntime::of(app());
    let added = send_to(
        &fixture,
        &Method::POST,
        TASKS,
        json!({"collection": "inbox", "text": "Note"}),
    );
    assert_eq!(added.status, StatusCode::CREATED, "{:?}", added.unstamped());
    assert_eq!(added.header("cache-control"), "no-store");
    let id = added.unstamped()["item"]["id"].as_str().unwrap().to_owned();
    assert_eq!(items(&fixture), json!([[id, "Note", "created"]]));
    let status = format!("{TASKS}/APP-{id}/status");
    for (body, state) in [
        (
            json!({"status": "discarded", "reason": "Done already"}),
            "discarded",
        ),
        (json!({"status": "created"}), "created"),
    ] {
        let got = send_to(&fixture, &Method::PUT, &status, body.clone());
        assert_eq!(got.status, StatusCode::OK, "{body}");
        assert_eq!(got.header("cache-control"), "no-store");
        assert_eq!(got.unstamped()["item"]["id"], id.as_str());
        assert_eq!(items(&fixture), json!([[id, "Note", state]]), "{body}");
    }
}

#[test]
#[allow(clippy::too_many_lines, reason = "one table, a row per case")]
fn an_addition_or_a_move_refused_is_its_status_and_writes_nothing() {
    let fixture = MemoryRuntime::of(app());
    let open = send_to(
        &fixture,
        &Method::POST,
        TASKS,
        json!({"collection": "inbox", "text": "Open"}),
    );
    let open = open.unstamped()["item"]["id"].as_str().unwrap().to_owned();
    let before = (items(&fixture), stored(&fixture));
    let status = |key: &str| format!("{TASKS}/{key}/status");
    for (method, path, body, refused) in [
        (
            Method::POST,
            TASKS.to_string(),
            json!({"collection": "tasks", "text": "x"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::POST,
            TASKS.to_string(),
            json!({"collection": "inbox", "text": "  "}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::POST,
            TASKS.to_string(),
            json!({"collection": "sprints", "text": "x"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::POST,
            TASKS.to_string(),
            json!({"collection": "inbox", "text": "x", "by": "claude:a"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::POST,
            TASKS.to_string(),
            json!({"text": "x"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::POST,
            TASKS.to_string(),
            json!(["inbox", "x"]),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::PUT,
            status(&open),
            json!({"status": "discarded"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::PUT,
            status(&open),
            json!({"status": "discarded", "why": "x"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::PUT,
            status(&open),
            json!({"status": "created"}),
            StatusCode::FORBIDDEN,
        ),
        (
            Method::PUT,
            status(&open),
            json!({"status": "created", "reason": "x"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::PUT,
            status(&open),
            json!({"status": "injected"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::PUT,
            status(&open),
            json!({"status": "done"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::PUT,
            status("T-1"),
            json!({"status": "discarded", "reason": "x"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::PUT,
            status("APP-IN-99"),
            json!({"status": "discarded", "reason": "x"}),
            StatusCode::NOT_FOUND,
        ),
        (
            Method::PUT,
            status("LFB-IN-1"),
            json!({"status": "discarded", "reason": "x"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::DELETE,
            status(&open),
            json!({}),
            StatusCode::METHOD_NOT_ALLOWED,
        ),
        (
            Method::POST,
            "/api/v2/workspaces/default/projects/p9/tasks".to_string(),
            json!({"collection": "inbox", "text": "x"}),
            StatusCode::NOT_FOUND,
        ),
    ] {
        let got = send_to(&fixture, &method, &path, body.clone());
        assert_eq!(got.status, refused, "{method} {path} {body}");
        assert_ne!(got.error(), "", "{method} {path} {body}");
        assert_eq!(
            (items(&fixture), stored(&fixture)),
            before,
            "{method} {path} {body}"
        );
    }
}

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

#[test]
fn an_undo_and_a_redo_answer_the_task_and_the_change() {
    let fixture = MemoryRuntime::of(project());
    send_to(&fixture, &Method::PATCH, T1, json!({"name": "Renamed"}));
    let undo = format!("{T1}/undo");
    let redo = format!("{T1}/redo");
    let got = send_to(&fixture, &Method::POST, &undo, json!({}));
    assert_eq!(got.status, StatusCode::OK, "{:?}", got.unstamped());
    assert_eq!(got.header("cache-control"), "no-store");
    assert_eq!(got.unstamped()["change"], json!({"kind": "edit"}));
    assert_eq!(got.unstamped()["task"]["name"], json!("One"));
    assert_eq!(stored(&fixture)["name"], json!("One"));
    assert_eq!(
        send_to(&fixture, &Method::POST, &undo, json!({})).status,
        StatusCode::NOT_FOUND
    );
    let refused = send_to(&fixture, &Method::POST, &redo, json!({"extra": 1}));
    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
    assert_eq!(stored(&fixture)["name"], json!("One"));
    let again = send_to(&fixture, &Method::POST, &redo, json!({}));
    assert_eq!(again.status, StatusCode::OK);
    assert_eq!(stored(&fixture)["name"], json!("Renamed"));
}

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
