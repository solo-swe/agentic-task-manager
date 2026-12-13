//! `atm loop next`: the loop's next task shown or claimed, in which worktree, and why there is none.

use atm_common::Task;
use atm_db::MemoryStore;
use serde_json::{Map, json};

use super::super::test_support::{held, project, project_in, project_with, records, sid, tid};
use super::next_task_for;
use crate::loop_rules::Selection;
use crate::runtime::MemoryRuntime;

#[test]
fn next_shows_or_claims_the_loops_next_task_and_says_why_there_is_none() {
    let mut p = project(
        &json!([
            {"id": "T-1", "status": "todo", "dependencies": ["T-2"]},
            {"id": "T-2", "status": "todo"}
        ]),
        "claude:a",
    );
    let sel = Selection::default();
    let shown = next_task_for(&mut p, &sel, false, false, None).unwrap();
    assert_eq!(shown.task.unwrap().id(), Some(&tid("T-2")));
    assert!(shown.claim.is_none());
    assert!(records(&p, "claims").is_empty(), "shown, not claimed");
    let claimed = next_task_for(&mut p, &sel, false, true, None).unwrap();
    assert_eq!(
        claimed.task.as_ref().unwrap().status(),
        Some(&sid("in_progress"))
    );
    assert_eq!(
        claimed.claim.unwrap().agent(),
        Some(&atm_common::Actor::named("claude:a"))
    );
    assert!(records(&p, "claims").contains_key("T-2"));
    let none = next_task_for(&mut p, &sel, false, false, None).unwrap();
    assert!(none.task.is_none());
    assert!(none.reason.is_some());
    // A selection that can't be: refused
    let unknown = Selection {
        tasks: vec![tid("T-9")],
        ..Selection::default()
    };
    let refused = next_task_for(&mut p, &unknown, false, false, None).unwrap_err();
    assert_eq!(refused.to_string(), "--tasks: no task T-9");
}

/// ATM-900: the loop's start records the working copy's user as the person; a task only shown records no one
#[test]
fn a_claim_records_the_working_copys_user_as_the_person_who_started_it() {
    use super::super::test_support::{field, project_of_user};
    let ana = atm_common::Person::of("Ana Lima", Some("ana@example.com"));
    let tasks = json!([{"id": "T-1", "status": "todo"}]);
    let mut p = project_of_user(&tasks, "claude:a", ana.clone());
    let sel = Selection::default();
    let shown = next_task_for(&mut p, &sel, false, false, None).unwrap();
    assert_eq!(shown.task.unwrap().started_by_person(), None);
    let claimed = next_task_for(&mut p, &sel, false, true, None).unwrap();
    assert_eq!(claimed.task.unwrap().started_by_person(), ana.as_ref());
    assert_eq!(
        field(&p, "T-1", "started_by_person"),
        json!({"name": "Ana Lima", "email": "ana@example.com"})
    );
    let mut nobody = project_of_user(&tasks, "claude:a", None);
    let claimed = next_task_for(&mut nobody, &sel, false, true, None).unwrap();
    assert_eq!(claimed.task.unwrap().started_by_person(), None);
}

#[test]
fn a_claim_starts_the_task_in_the_status_asked_for() {
    let meta = json!({"statuses": [
        {"id": "todo", "label": "To Do", "kind": "todo"},
        {"id": "coding", "label": "Coding", "kind": "active"},
        {"id": "testing", "label": "Testing", "kind": "active"},
        {"id": "done", "label": "Done", "kind": "done"}
    ]});
    let mut p = project_with(
        &json!([{"id": "T-1", "status": "todo"}]),
        &json!([]),
        &meta,
        &json!({}),
        "claude:a",
        "main",
    );
    let next = next_task_for(&mut p, &Selection::default(), false, true, Some("testing")).unwrap();
    assert_eq!(next.task.unwrap().status(), Some(&sid("testing")));
}

#[test]
fn a_dependency_on_an_archived_task_that_is_done_is_met() {
    let mut p = project_with(
        &json!([{"id": "T-1", "status": "todo", "dependencies": ["T-0"]}]),
        &json!([{"id": "T-0", "status": "done"}]),
        &json!({}),
        &json!({}),
        "claude:a",
        "main",
    );
    let next = next_task_for(&mut p, &Selection::default(), false, false, None).unwrap();
    assert_eq!(next.task.unwrap().id(), Some(&tid("T-1")));
}

#[test]
fn a_task_claimed_in_another_worktree_is_passed_over_for_the_next_free_one() {
    let tasks = json!([{"id": "T-1", "status": "todo"}, {"id": "T-2", "status": "todo"}]);
    let claims = json!({"T-1": held("T-1", "alice", "main", 600)});
    let mut bob = project_in(&tasks, "bob", "agent-2", &claims);
    let next = next_task_for(&mut bob, &Selection::default(), false, true, None).unwrap();
    assert_eq!(next.task.unwrap().id(), Some(&tid("T-2")));
    assert_eq!(
        next.claim.unwrap().branch(),
        Some(&atm_common::BranchName::parse("agent-2").unwrap())
    );
    let held_now = records(&bob, "claims");
    assert_eq!(held_now["T-1"]["worktree"], json!("/wt/main"));
    assert_eq!(held_now["T-2"]["worktree"], json!("/wt/agent-2"));
}

#[test]
fn an_expired_claim_is_taken_over_and_reported() {
    let tasks = json!([{"id": "T-1", "status": "in_progress"}]);
    let claims = json!({"T-1": held("T-1", "alice", "main", -10)});
    let mut carol = project_in(&tasks, "carol", "main", &claims);
    let next = next_task_for(&mut carol, &Selection::default(), false, true, None).unwrap();
    assert_eq!(next.task.unwrap().id(), Some(&tid("T-1")));
    assert_eq!(
        next.claim.unwrap().agent(),
        Some(&atm_common::Actor::named("carol"))
    );
    assert_eq!(next.expired.len(), 1);
}

#[test]
fn a_task_done_in_another_worktree_is_not_handed_out_here_before_the_branches_merge() {
    let task = serde_json::from_value::<Task>(json!({"id": "T-1", "status": "todo"})).unwrap();
    let store = MemoryStore::new(vec![task], Vec::new(), &Map::new())
        .unwrap()
        .with_claims(
            json!({
                "claims": {}, "waiting": {}, "resolved": {}, "hints": {},
                "completed": {"T-1": {"task": "T-1", "agent": "alice", "branch": "main", "worktree": "/wt/main",
                                      "completed_at": "2026-11-17T10:00:00Z"}}
            })
            .as_object()
            .unwrap(),
        )
        .with_here("/wt/agent-2", "agent-2");
    let mut bob = MemoryRuntime::of(store)
        .open("p1")
        .with_actor(Some("bob".into()));
    let next = next_task_for(&mut bob, &Selection::default(), false, true, None).unwrap();
    assert!(next.task.is_none());
    assert!(
        next.reason
            .unwrap()
            .contains("done in another worktree, not merged yet: T-1")
    );
}
