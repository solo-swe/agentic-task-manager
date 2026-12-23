//! `atm status`'s glance, on a project in memory: the active sprint (none, empty, with each kind of task), the
//! project's progress, and the lists, empty and full, a review's reviewers or its author when it names none.

use atm_db::MemoryStore;
use serde_json::{Value, json};

use super::*;
use crate::reviews::test_support::{
    AGENT, HAKAN, in_progress, new_review, project, round, tasks, with_status,
};
use crate::reviews::{Status, create};
use crate::runtime::MemoryRuntime;

/// A project of `tasks` with the meta `meta`, no claims
fn with_meta(meta: Value, list: Value) -> Project {
    let list: Vec<Task> = serde_json::from_value(list).unwrap();
    let Value::Object(meta) = meta else {
        panic!("a meta is an object: {meta}")
    };
    let store = MemoryStore::new(list, Vec::new(), &meta).unwrap();
    MemoryRuntime::of(store).open("p1")
}

fn shown(p: &Project) -> Value {
    json!(glance(p).unwrap())
}

/// No sprint, no task: nothing to show, each list empty
#[test]
fn a_project_with_no_sprint_and_no_task_shows_none_of_each() {
    let p = with_meta(json!({}), json!([]));
    assert_eq!(
        shown(&p),
        json!({"sprint": null, "project": {"done": 0, "tasks": 0, "skipped": 0},
            "in_progress": [], "in_review": [], "blocked": [], "unlistened": []})
    );
}

/// The active sprint, with its goal and due date and its tasks by where they stand; the project's progress counts
/// every task, the skipped apart
#[test]
fn the_active_sprint_and_the_project_are_counted_by_where_their_tasks_stand() {
    let p = with_meta(
        json!({"sprints": [{"id": "A", "state": "active", "goal": "Ship", "due": "2026-12-22"}, {"id": "B"}]}),
        json!([
            {"id": "T-1", "status": "done", "sprint": "A"},
            {"id": "T-2", "status": "skipped", "sprint": "A"},
            {"id": "T-3", "status": "todo", "sprint": "A"},
            {"id": "T-4", "status": "in_progress", "sprint": "A"},
            {"id": "T-5", "status": "in_review", "sprint": "A"},
            {"id": "T-6", "status": "blocked", "sprint": "A"},
            {"id": "T-7", "status": "done", "sprint": "B"},
            {"id": "T-8", "status": "todo"}
        ]),
    );
    let at = shown(&p);
    assert_eq!(
        at["sprint"],
        json!({"id": "A", "goal": "Ship", "due": "2026-12-22", "done": 1, "tasks": 5, "skipped": 1,
            "todo": 1, "in_progress": 1, "in_review": 1, "blocked": 1})
    );
    assert_eq!(at["project"], json!({"done": 2, "tasks": 7, "skipped": 1}));
}

/// An active sprint with no task: its counts are all none
#[test]
fn an_empty_active_sprint_counts_nothing() {
    let p = with_meta(
        json!({"sprints": [{"id": "A", "state": "active", "goal": ""}]}),
        json!([{"id": "T-1", "status": "todo"}]),
    );
    assert_eq!(
        shown(&p)["sprint"],
        json!({"id": "A", "done": 0, "tasks": 0, "skipped": 0, "todo": 0, "in_progress": 0, "in_review": 0,
            "blocked": 0})
    );
}

/// In progress with who has it; in review with its review and its reviewers; blocked on whom with its first question
#[test]
fn the_lists_name_who_has_each_task_its_review_and_what_it_waits_on() {
    let mut p = project(
        &tasks(&[
            in_progress("T-1"),
            in_progress("T-2"),
            json!({"id": "T-3", "name": "T-3", "type": "feature", "status": "blocked", "waiting_on": "user",
                "questions": ["Which one?", "And then?"]}),
            with_status("T-4", "todo"),
        ]),
        AGENT,
    );
    create(
        &mut p,
        new_review(&["T-2"], Status::Waiting, Some(AGENT)),
        &round(AGENT),
    )
    .unwrap();
    let at = shown(&p);
    assert_eq!(
        at["in_progress"],
        json!([{"id": "T-1", "name": "T-1", "by": AGENT}])
    );
    assert_eq!(
        at["in_review"],
        json!([{"id": "T-2", "name": "T-2", "review": "CR-1", "reviewers": [HAKAN], "author": AGENT}])
    );
    assert_eq!(
        at["blocked"],
        json!([{"id": "T-3", "name": "T-3", "waiting_on": "user", "question": "Which one?"}])
    );
}

/// A task in review whose review names no reviewer: its author, so the text says anyone but them; one with no review
/// recorded (a person put it in review): no review, no one named
#[test]
fn a_review_naming_no_reviewer_has_its_author_and_a_task_with_no_review_none() {
    let mut p = project(
        &tasks(&[in_progress("T-1"), with_status("T-2", "in_review")]),
        AGENT,
    );
    let mut open = new_review(&["T-1"], Status::Waiting, Some(AGENT));
    open.data.reviewers = Vec::new();
    create(&mut p, open, &round(AGENT)).unwrap();
    let in_review = shown(&p)["in_review"].clone();
    assert_eq!(
        in_review,
        json!([
            {"id": "T-1", "name": "T-1", "review": "CR-1", "reviewers": [], "author": AGENT},
            {"id": "T-2", "name": "T-2", "review": null, "reviewers": [], "author": null}
        ])
    );
}
