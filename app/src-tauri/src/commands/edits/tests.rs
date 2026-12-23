//! `edit_task` called as the page calls it, from a mock app whose state is an atm of memory parts: a task edited as
//! the user and answered as atm-lib has it, and each refusal as atm-lib's kind, nothing written. What a request may
//! change is atm-lib's (`edit::request`).

use atm_lib::runtime::MemoryRuntime;
use serde_json::{Value, json};
use tauri::Manager;
use tauri::async_runtime::block_on;

use super::super::tests::{app_on, project_id, tasks_with, workspace_id};
use super::*;

fn fixture() -> MemoryRuntime {
    MemoryRuntime::of(tasks_with(
        &json!([
            {"id": "T-1", "name": "One", "status": "todo", "labels": ["ui"]},
            {"id": "T-2", "name": "Two", "status": "todo"}
        ]),
        &json!({}),
    ))
}

fn stored(atm: &MemoryRuntime) -> Value {
    let project = atm.member("p1").project().unwrap();
    let task = project
        .store()
        .get_task(&atm_common::TaskId::parse("T-1").unwrap())
        .unwrap()
        .cloned()
        .unwrap();
    json!(task)
}

#[test]
fn a_task_is_edited_as_the_user_and_answered_with_what_changed() {
    let atm = fixture();
    let app = app_on(&atm);
    let edited = block_on(edit_task(
        app.state(),
        WorkspaceId::default_workspace(),
        project_id("p1"),
        "T-1".into(),
        ReviewRequest(json!({
            "name": "One, better", "add_labels": ["api"], "remove_labels": ["ui"], "add_related": ["T-2"]
        })),
    ))
    .expect("edited")
    .0;
    assert_eq!(edited["changed"], json!(["name", "labels", "related"]));
    assert_eq!(edited["task"]["name"], json!("One, better"));
    let task = stored(&atm);
    assert_eq!(
        (&task["labels"], &task["related"]),
        (&json!(["api"]), &json!(["T-2"]))
    );
    assert!(!atm_common::actor::is_agent(task["updated_by"].as_str()));
}

/// A thread started as an issue, a reply in it, and its resolution, each answered with the thread as it is now and
/// written as the user; a thread that isn't there, and a body with another field, refused
#[test]
fn a_tasks_conversation_is_written_as_the_user_and_answered_with_its_thread() {
    let atm = fixture();
    let app = app_on(&atm);
    let comment = |body: Value| {
        block_on(comment_on_task(
            app.state(),
            WorkspaceId::default_workspace(),
            project_id("p1"),
            "T-1".into(),
            ReviewRequest(body),
        ))
    };
    let started = comment(json!({"text": "Which one?", "issue": true}))
        .expect("started")
        .0;
    let thread = started["thread"]["id"]
        .as_str()
        .expect("its id")
        .to_string();
    comment(json!({"text": "This one", "reply_to": thread})).expect("replied");
    let resolved = block_on(resolve_task_thread(
        app.state(),
        WorkspaceId::default_workspace(),
        project_id("p1"),
        "T-1".into(),
        thread.clone(),
    ))
    .expect("resolved")
    .0;
    assert_eq!(resolved["thread"]["id"], json!(thread));
    let comments = stored(&atm)["comments"].clone();
    assert_eq!(comments.as_array().map(Vec::len), Some(3), "{comments}");
    assert!(!atm_common::actor::is_agent(comments[0]["by"].as_str()));
    assert!(matches!(
        comment(json!({"text": "x", "reply_to": "c9"})),
        Err(AppError::NotFound(_))
    ));
    assert!(matches!(
        comment(json!({"text": "x", "from_project": "other"})),
        Err(AppError::Invalid(_))
    ));
}

#[test]
fn what_is_refused_is_atm_libs_kind_and_writes_nothing() {
    let atm = fixture();
    let app = app_on(&atm);
    let before = stored(&atm);
    let kind = |result: Result<Json, AppError>| match result {
        Ok(answer) => panic!("not refused: {}", answer.0),
        Err(AppError::NotFound(_)) => "not_found",
        Err(AppError::Invalid(_)) => "invalid",
        Err(AppError::Refused(_)) => "refused",
        Err(AppError::Conflict(_)) => "conflict",
        Err(AppError::TooLarge(_)) => "too_large",
        Err(AppError::Failed(_)) => "failed",
    };
    let edit = |w: WorkspaceId, p: &str, key: &str, body: Value| {
        kind(block_on(edit_task(
            app.state::<AppState>(),
            w,
            project_id(p),
            key.into(),
            ReviewRequest(body),
        )))
    };
    let default = WorkspaceId::default_workspace;
    for (what, refused, expected) in [
        (
            "a list",
            edit(default(), "p1", "T-1", json!(["x"])),
            "invalid",
        ),
        (
            "its status",
            edit(default(), "p1", "T-1", json!({"status": "done"})),
            "invalid",
        ),
        (
            "a blank name",
            edit(default(), "p1", "T-1", json!({"name": " "})),
            "invalid",
        ),
        (
            "no such task",
            edit(default(), "p1", "T-9", json!({"name": "x"})),
            "not_found",
        ),
        (
            "no such project",
            edit(default(), "p9", "T-1", json!({"name": "x"})),
            "not_found",
        ),
        (
            "no such workspace",
            edit(workspace_id("gone"), "p1", "T-1", json!({"name": "x"})),
            "not_found",
        ),
    ] {
        assert_eq!(refused, expected, "{what}");
    }
    assert_eq!(stored(&atm), before);
}
