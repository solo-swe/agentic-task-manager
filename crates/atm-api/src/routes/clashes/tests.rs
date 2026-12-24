//! Who settles a clash and how the store refuses one are atm-lib's and atm-db's tests'; the checks before a change
//! reaches the route are `serve_request`'s. Here, on fixtures: the read's answer, the paths the settlement takes, what
//! it settles and answers, and the status of each refusal, nothing settled.

use atm_common::TaskId;
use atm_common::clash::{ClashField, ClashId, ClashValue, FieldClash};
use atm_lib::runtime::MemoryRuntime;
use serde_json::{Value, json};

use super::super::test_support::{Answer, answer, project_with};
use super::*;

const SETTLEMENTS: &str = "/api/v2/workspaces/default/projects/p1/settlements";

fn clash(id: &str) -> FieldClash {
    FieldClash {
        id: ClashId::of(id),
        task: TaskId::parse("T-1").unwrap(),
        field: ClashField::of("name"),
        kept: Some(ClashValue::Text("kept".into())),
        sides: Vec::new(),
    }
}

fn fixture() -> MemoryRuntime {
    MemoryRuntime::of(
        project_with(
            &json!([{"id": "T-1", "name": "One", "status": "todo"}]),
            &json!({}),
        )
        .with_clashes(vec![clash("c1"), clash("c2")]),
    )
}

fn send_to(fixture: &MemoryRuntime, method: &Method, path: &str, body: Value) -> Answer {
    answer(serve_settlement(
        &Projects::of(fixture.workspaces()),
        method,
        path,
        &super::super::tests::body(body),
    ))
}

fn listed(fixture: &MemoryRuntime) -> Value {
    json!(
        fixture
            .member("p1")
            .clashes()
            .unwrap()
            .clashes
            .iter()
            .map(|c| c.id.as_str())
            .collect::<Vec<_>>()
    )
}

#[test]
fn the_clashes_are_atm_libs_untagged() {
    let fixture = fixture();
    let member = fixture.member("p1");
    let got = answer(get_clashes(&member));
    assert_eq!(got.status, StatusCode::OK);
    assert_eq!(got.tag(), "");
    assert_eq!(got.json(), json!(member.clashes().unwrap()));
    assert_eq!(got.json()["clashes"][0]["field"], "name");
}

#[test]
fn only_a_projects_settlements_take_one() {
    for (path, ok) in [
        (SETTLEMENTS, true),
        ("/api/v2/workspaces/w/projects/p/settlements", true),
        ("/api/v2/workspaces//projects/p1/settlements", false),
        (
            "/api/v2/workspaces/default/projects/p1/settlements/c1",
            false,
        ),
        ("/api/v1/projects/p1/settlements", false),
        ("/api/v2/workspaces/default/projects/p1/clashes", false),
    ] {
        assert_eq!(is_settlement_path(path), ok, "{path}");
    }
}

#[test]
fn a_settlement_settles_as_the_user_and_answers_the_clashes_left() {
    let fixture = fixture();
    let got = send_to(
        &fixture,
        &Method::POST,
        SETTLEMENTS,
        json!({"clash": "c1", "value": "agreed"}),
    );
    assert_eq!(got.status, StatusCode::OK, "{}", got.error());
    assert_eq!(got.json()["clashes"][0]["id"], "c2");
    assert_eq!(listed(&fixture), json!(["c2"]));
}

#[test]
fn what_is_refused_is_its_status_and_settles_nothing() {
    let fixture = fixture();
    for (method, path, body, status) in [
        (
            Method::PUT,
            SETTLEMENTS,
            json!({"clash": "c1"}),
            StatusCode::METHOD_NOT_ALLOWED,
        ),
        (
            Method::POST,
            "/api/v2/workspaces/default/projects/p1/nope",
            json!({"clash": "c1"}),
            StatusCode::NOT_FOUND,
        ),
        (
            Method::POST,
            "/api/v2/workspaces/default/projects/p9/settlements",
            json!({"clash": "c1"}),
            StatusCode::NOT_FOUND,
        ),
        (
            Method::POST,
            SETTLEMENTS,
            json!({"clash": "c1", "other": 1}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::POST,
            SETTLEMENTS,
            json!(["c1"]),
            StatusCode::BAD_REQUEST,
        ),
        // Settled already, or changed since: a conflict
        (
            Method::POST,
            SETTLEMENTS,
            json!({"clash": "c9"}),
            StatusCode::CONFLICT,
        ),
    ] {
        let got = send_to(&fixture, &method, path, body.clone());
        assert_eq!(got.status, status, "{method} {path} {body}");
        assert_ne!(got.error(), "");
    }
    assert_eq!(listed(&fixture), json!(["c1", "c2"]));
}
