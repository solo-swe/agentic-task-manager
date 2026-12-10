//! The claims and worktrees routes on a project in memory: the claims held now, each as atm-lib gives it, tagged by
//! the claims store and which are held; the worktrees tagged by the working copies and the claims.

use std::sync::Arc;

use atm_common::FixedClock;
use axum::http::StatusCode;
use serde_json::{Value, json};

use super::*;
use atm_lib::runtime::MemoryRuntime;

use crate::routes::test_support::{NOW, add_task, answer, claim, having, plain, project};

/// Held until well after the fixtures' time
const HELD: &str = "2026-05-01T12:00:00Z";

fn three_tasks() -> atm_lib::schemes::MemoryProject {
    project(&json!([
        {"id": "T-1", "name": "One", "status": "in_progress"},
        {"id": "T-2", "name": "Two", "status": "in_progress"},
        {"id": "T-3", "name": "Three", "status": "in_progress"}
    ]))
}

/// Each claim's task, agent and worktree, as the body lists them
fn held(body: &Value) -> Vec<(String, String, String)> {
    body["claims"]
        .as_array()
        .expect("claims")
        .iter()
        .map(|c| {
            let text = |k: &str| c[k].as_str().unwrap_or_default().to_string();
            (text("task"), text("agent"), text("worktree"))
        })
        .collect()
}

#[test]
fn the_claims_are_those_held_none_one_or_several_from_any_worktree() {
    let shared = three_tasks();
    let fixture = MemoryRuntime::of(shared.clone());
    let none = answer(get_claims(&fixture.member("p1"), &plain()));
    assert_eq!(none.status, StatusCode::OK);
    assert_eq!(none.header("content-type"), "application/json");
    assert_eq!(none.unstamped(), json!({"claims": []}));
    claim(&shared, "T-1", "claude:a", "/main", HELD);
    let one = answer(get_claims(&fixture.member("p1"), &plain()));
    assert_eq!(
        held(&one.unstamped()),
        [("T-1".into(), "claude:a".into(), "/main".into())]
    );
    claim(&shared, "T-2", "claude:b", "/wt", HELD);
    claim(&shared, "T-3", "codex:c", "/wt", HELD);
    let several = answer(get_claims(&fixture.member("p1"), &plain()));
    assert_eq!(held(&several.unstamped()).len(), 3);
}

#[test]
fn the_claims_are_a_304_until_the_claims_store_changes() {
    let shared = three_tasks();
    let fixture = MemoryRuntime::of(shared.clone());
    let tag = answer(get_claims(&fixture.member("p1"), &plain())).tag();
    let again = answer(get_claims(&fixture.member("p1"), &having(&tag)));
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
    assert_eq!(again.tag(), tag);
    assert_eq!(again.body, b"");
    // Another version the client has: the claims again
    assert_eq!(
        answer(get_claims(&fixture.member("p1"), &having("\"other\""))).status,
        StatusCode::OK
    );
    // The task data alone isn't the claims
    add_task(&shared, &json!({"id": "T-4", "name": "Four"}));
    assert_eq!(
        answer(get_claims(&fixture.member("p1"), &having(&tag))).status,
        StatusCode::NOT_MODIFIED
    );
    // A claim made is a new version
    claim(&shared, "T-1", "claude:a", "/wt", HELD);
    let after = answer(get_claims(&fixture.member("p1"), &having(&tag)));
    assert_eq!(after.status, StatusCode::OK);
    assert_ne!(after.tag(), tag);
}

/// ATM-724: which claims are held moves with the clock, not only with the store
#[test]
fn a_lease_running_out_is_a_new_version_though_the_store_is_unchanged() {
    let shared = three_tasks();
    let fixture = MemoryRuntime::of(shared.clone());
    claim(&shared, "T-1", "claude:a", "/main", "2026-05-01T09:00:00Z");
    let tag = answer(get_claims(&fixture.member("p1"), &plain())).tag();
    let mut later = fixture.member("p1");
    later.runtime = later.runtime.clone().with_clock(Arc::new(FixedClock::at(
        NOW + std::time::Duration::from_secs(3_600),
    )));
    let after = answer(get_claims(&later, &having(&tag)));
    assert_eq!(after.status, StatusCode::OK);
    assert_eq!(held(&after.json()), []);
}

#[test]
fn the_worktrees_are_a_304_until_the_copies_or_the_claims_change() {
    let shared = three_tasks();
    let fixture = MemoryRuntime::of(shared.clone());
    let first = answer(get_worktrees(&fixture.member("p1"), &plain()));
    assert_eq!(first.status, StatusCode::OK);
    // Outside version control, atm-lib lists no working copy
    assert_eq!(first.unstamped(), json!({"worktrees": []}));
    let tag = first.tag();
    assert_eq!(
        answer(get_worktrees(&fixture.member("p1"), &having(&tag))).status,
        StatusCode::NOT_MODIFIED
    );
    // The claims decide which copy of a task is stale: a claim made is a new version
    claim(&shared, "T-1", "claude:a", "/main", HELD);
    assert_eq!(
        answer(get_worktrees(&fixture.member("p1"), &having(&tag))).status,
        StatusCode::OK
    );
}

#[test]
fn the_claims_and_the_worktrees_are_tagged_apart() {
    let member = MemoryRuntime::of(three_tasks()).member("p1");
    let claims = answer(get_claims(&member, &plain())).tag();
    let worktrees = answer(get_worktrees(&member, &plain())).tag();
    assert_ne!(claims, worktrees);
    assert_eq!(
        answer(get_worktrees(&member, &having(&claims))).status,
        StatusCode::OK
    );
}
