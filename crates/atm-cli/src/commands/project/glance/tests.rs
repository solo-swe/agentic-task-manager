//! `atm status` on a project in memory: its lines, with and without a sprint, each list `none` when empty, and its
//! `--json`. The counts and the lists are atm-lib's to test; here, how they are shown.

use serde_json::json;

use super::super::super::test_project::{JSON, TEXT, folder, printed, printed_json};
use super::glance;

#[test]
fn a_project_with_no_sprint_and_nothing_going_on_says_none_of_each() {
    let mut f = folder(
        json!([{"id": "T-1", "status": "todo", "name": "One"}]),
        json!([]),
        json!({}),
    );
    glance(TEXT, &mut f).unwrap();
    assert_eq!(
        printed(),
        "Sprint: none active\nProject: 0 of 1 done\n\nIn progress\n  none\n\nIn review\n  none\n\nBlocked\n  none\n"
    );
}

#[test]
fn the_sprint_its_progress_and_each_task_in_progress_in_review_and_blocked_are_shown() {
    let mut f = folder(
        json!([
            {"id": "T-1", "status": "done", "sprint": "S", "name": "Shipped"},
            {"id": "T-2", "status": "skipped", "sprint": "S", "name": "Dropped"},
            {"id": "T-3", "status": "in_progress", "sprint": "S", "name": "Working", "started_by": "ana"},
            {"id": "T-4", "status": "in_review", "sprint": "S", "name": "Looking"},
            {"id": "T-5", "status": "blocked", "sprint": "S", "name": "Stuck", "waiting_on": "user",
                "questions": ["Which one?"]},
            {"id": "T-6", "status": "todo", "name": "Later"}
        ]),
        json!([]),
        json!({"sprints": [{"id": "S", "state": "active", "goal": "ship it", "due": "2026-02-01"}]}),
    );
    glance(TEXT, &mut f).unwrap();
    let lines: Vec<String> = printed().lines().map(String::from).collect();
    assert_eq!(
        lines,
        [
            "S · due 2026-02-01 · 1 of 4 done (1 skipped)",
            "  ship it",
            "  to do 0 · in progress 1 · in review 1 · blocked 1",
            "Project: 1 of 5 done (1 skipped)",
            "",
            "In progress",
            "  T-3  Working  ana",
            "",
            "In review",
            "  T-4  Looking  no review, waiting on anyone",
            "",
            "Blocked",
            "  T-5  Stuck  on user: Which one?",
        ]
    );
}

#[test]
fn its_json_is_the_glance() {
    let mut f = folder(
        json!([{"id": "T-1", "status": "in_progress", "name": "Working", "started_by": "ana"}]),
        json!([]),
        json!({}),
    );
    glance(JSON, &mut f).unwrap();
    assert_eq!(
        printed_json(),
        json!({"sprint": null, "project": {"done": 0, "tasks": 1, "skipped": 0},
            "in_progress": [{"id": "T-1", "name": "Working", "by": "ana"}], "in_review": [], "blocked": []})
    );
}
