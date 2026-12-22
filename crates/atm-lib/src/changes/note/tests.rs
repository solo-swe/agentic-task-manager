//! A note on a task: on any task as the project's actor, and what is refused.

use serde_json::json;

use super::super::test_support::{field, project_with, tid};
use super::add_task_note;
use crate::project::Project;

/// T-1 done, T-0 archived, worked on by claude:a
fn noted_project() -> Project {
    project_with(
        &json!([{"id": "T-1", "status": "done"}]),
        &json!([{"id": "T-0", "status": "done"}]),
        &json!({}),
        &json!({}),
        "claude:a",
        "main",
    )
}

#[test]
fn a_note_goes_on_any_task_as_the_projects_actor() {
    let mut p = noted_project();
    let t = serde_json::to_value(add_task_note(&mut p, &tid("T-1"), "hello").unwrap()).unwrap();
    assert_eq!(t["notes"][0]["text"], json!("hello"));
    assert_eq!(t["notes"][0]["by"], json!("claude:a"));
    assert_eq!(t["updated_at"], json!("2026-05-01T08:00:00Z"));
    assert_eq!(field(&p, "T-1", "notes"), t["notes"]);
}

#[test]
fn a_note_on_an_unknown_or_archived_task_or_too_long_is_refused() {
    let mut p = noted_project();
    assert_eq!(
        add_task_note(&mut p, &tid("T-2"), "x")
            .unwrap_err()
            .to_string(),
        "no task T-2"
    );
    let archived = add_task_note(&mut p, &tid("T-0"), "x")
        .unwrap_err()
        .to_string();
    assert!(archived.contains("archive"), "{archived}");
    let limit = atm_common::task::MAX_NOTE;
    assert!(add_task_note(&mut p, &tid("T-1"), &"x".repeat(limit)).is_ok());
    assert!(add_task_note(&mut p, &tid("T-1"), &"x".repeat(limit + 1)).is_err());
}
