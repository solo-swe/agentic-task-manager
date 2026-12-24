//! The task commands called as the page calls them, from a mock app whose state is an atm of memory parts: a task
//! edited, an inbox item added and moved, each as the user and answered as atm-lib has it, and each refusal as
//! atm-lib's kind, nothing written. What a request may change, and who adds or moves an item, is atm-lib's
//! (`edit::request`, `inbox`).

use atm_lib::inbox::{self, Listing};
use atm_lib::runtime::MemoryRuntime;
use serde::Serialize;
use serde_json::{Value, json};
use tauri::Manager;
use tauri::async_runtime::block_on;

use super::super::tests::{app_on, as_json, project_id, tasks_with, workspace_id};
use super::*;

/// The kind of a refusal; a command that answered isn't one
fn kind<T: Serialize>(result: Result<T, AppError>) -> &'static str {
    match result {
        Ok(answer) => panic!("not refused: {}", as_json(&answer)),
        Err(AppError::NotFound(_)) => "not_found",
        Err(AppError::Invalid(_)) => "invalid",
        Err(AppError::Refused(_)) => "refused",
        Err(AppError::Conflict(_)) => "conflict",
        Err(AppError::TooLarge(_)) => "too_large",
        Err(AppError::Failed(_)) => "failed",
    }
}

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

/// ATM-1219: a clash settled as the user, answered with the clashes left; one settled already is a conflict, a body
/// that isn't a settlement invalid, nothing settled
#[test]
fn a_clash_is_settled_as_the_user_and_answered_with_the_clashes_left() {
    use atm_common::clash::{ClashField, ClashId, ClashValue, FieldClash};
    let clash = |id: &str| FieldClash {
        id: ClashId::of(id),
        task: atm_common::TaskId::parse("T-1").unwrap(),
        field: ClashField::of("name"),
        kept: Some(ClashValue::Text("One".into())),
        sides: Vec::new(),
    };
    let atm = MemoryRuntime::of(
        tasks_with(
            &json!([{"id": "T-1", "name": "One", "status": "todo"}]),
            &json!({}),
        )
        .with_clashes(vec![clash("c1"), clash("c2")]),
    );
    let app = app_on(&atm);
    let settle = |body: Value| {
        block_on(settle_clash(
            app.state(),
            WorkspaceId::default_workspace(),
            project_id("p1"),
            RequestBody::from_json(body),
        ))
    };
    let left = as_json(&settle(json!({"clash": "c1", "value": "agreed"})).expect("settled"));
    assert_eq!(left["clashes"][0]["id"], "c2");
    assert_eq!(kind(settle(json!({"clash": "c1"}))), "conflict");
    assert_eq!(kind(settle(json!({"clash": "c2", "other": 1}))), "invalid");
    assert_eq!(atm.member("p1").clashes().unwrap().clashes.len(), 1);
}

#[test]
fn a_task_is_edited_as_the_user_and_answered_with_what_changed() {
    let atm = fixture();
    let app = app_on(&atm);
    let edited = as_json(
        &block_on(edit_task(
            app.state(),
            WorkspaceId::default_workspace(),
            project_id("p1"),
            "T-1".into(),
            RequestBody::from_json(json!({
                "name": "One, better", "add_labels": ["api"], "remove_labels": ["ui"], "add_related": ["T-2"]
            })),
        ))
        .expect("edited"),
    );
    assert_eq!(edited["changed"], json!(["name", "labels", "related"]));
    assert_eq!(edited["task"]["name"], json!("One, better"));
    let task = stored(&atm);
    assert_eq!(
        (&task["labels"], &task["related"]),
        (&json!(["api"]), &json!(["T-2"]))
    );
    assert!(!atm_common::actor::is_agent(task["updated_by"].as_str()));
}

/// ATM-1246: an edit undone and made again as the user, each answered with the task and which change it was; nothing
/// left to undo is not found; the changes read says what an undo and a redo would do
#[test]
fn a_tasks_change_is_undone_and_redone_as_the_user() {
    let atm = fixture();
    let app = app_on(&atm);
    let edit = RequestBody::from_json(json!({"name": "Renamed"}));
    let w = WorkspaceId::default_workspace;
    block_on(edit_task(
        app.state(),
        w(),
        project_id("p1"),
        "T-1".into(),
        edit,
    ))
    .expect("edited");
    let changes = |app: &tauri::App<tauri::test::MockRuntime>| {
        as_json(
            &crate::commands::task_changes_of(
                &app.state::<AppState>().workspaces,
                &w(),
                &project_id("p1"),
                atm_common::Collection::Tasks,
                "T-1",
                None,
            )
            .expect("read"),
        )
    };
    assert_eq!(changes(&app)["undo"], json!({"kind": "edit"}));
    assert_eq!(
        changes(&app)["history"],
        json!(null),
        "the memory store keeps none"
    );
    let undone = as_json(
        &block_on(undo_task(app.state(), w(), project_id("p1"), "T-1".into())).expect("undone"),
    );
    assert_eq!(undone["change"], json!({"kind": "edit"}));
    assert_eq!(stored(&atm)["name"], json!("One"));
    assert_eq!(changes(&app)["redo"], json!({"kind": "edit"}));
    assert_eq!(
        kind(block_on(undo_task(
            app.state(),
            w(),
            project_id("p1"),
            "T-1".into()
        ))),
        "not_found"
    );
    block_on(redo_task(app.state(), w(), project_id("p1"), "T-1".into())).expect("redone");
    assert_eq!(stored(&atm)["name"], json!("Renamed"));
    assert!(!atm_common::actor::is_agent(
        stored(&atm)["updated_by"].as_str()
    ));
    let refused = crate::commands::task_changes_of(
        &app.state::<AppState>().workspaces,
        &w(),
        &project_id("p1"),
        atm_common::Collection::Tasks,
        "T-1",
        Some(0),
    );
    assert_eq!(kind(refused), "invalid");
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
            RequestBody::from_json(body),
        ))
    };
    let started = as_json(&comment(json!({"text": "Which one?", "issue": true})).expect("started"));
    let thread = started["thread"]["id"]
        .as_str()
        .expect("its id")
        .to_string();
    comment(json!({"text": "This one", "reply_to": thread})).expect("replied");
    let resolved = as_json(
        &block_on(resolve_task_thread(
            app.state(),
            WorkspaceId::default_workspace(),
            project_id("p1"),
            "T-1".into(),
            thread.clone(),
        ))
        .expect("resolved"),
    );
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
    let edit = |w: WorkspaceId, p: &str, key: &str, body: Value| {
        kind(block_on(edit_task(
            app.state::<AppState>(),
            w,
            project_id(p),
            key.into(),
            RequestBody::from_json(body),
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

/// The inbox's items of `p1`: `[id, text, state]` each
fn items(atm: &MemoryRuntime) -> Value {
    let page = inbox::list(&atm.member("p1").project().unwrap(), Listing::All, false).unwrap();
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

/// An inbox item added, discarded and restored, each as the user and answered with the item as it is now
#[test]
fn an_inbox_item_is_added_and_moved_as_the_user() {
    let atm = fixture();
    let app = app_on(&atm);
    let added = as_json(
        &block_on(add_task(
            app.state(),
            WorkspaceId::default_workspace(),
            project_id("p1"),
            RequestBody::from_json(json!({"collection": "inbox", "text": "Note"})),
        ))
        .expect("added"),
    );
    let id = added["item"]["id"].as_str().expect("its id").to_string();
    assert_eq!(items(&atm), json!([[id, "Note", "created"]]));
    for (body, state) in [
        (
            json!({"status": "discarded", "reason": "Done already"}),
            "discarded",
        ),
        (json!({"status": "created"}), "created"),
    ] {
        let moved = as_json(
            &block_on(move_task_status(
                app.state(),
                WorkspaceId::default_workspace(),
                project_id("p1"),
                id.clone(),
                RequestBody::from_json(body.clone()),
            ))
            .expect("moved"),
        );
        assert_eq!(moved["item"]["state"], json!(state), "{body}");
        assert_eq!(items(&atm), json!([[id, "Note", state]]), "{body}");
    }
}

/// What isn't a request, the tasks' collection, a move the page hasn't or atm-lib refuses, an item, project or workspace
/// there isn't: each refused as atm-lib's kind, and nothing written
#[test]
#[allow(clippy::too_many_lines)] // reason: one table, a row per case
fn an_addition_or_a_move_refused_is_atm_libs_kind_and_writes_nothing() {
    let atm = fixture();
    let app = app_on(&atm);
    let open = block_on(add_task(
        app.state(),
        WorkspaceId::default_workspace(),
        project_id("p1"),
        RequestBody::from_json(json!({"collection": "inbox", "text": "Open"})),
    ))
    .expect("added")
    .item
    .key();
    let before = (items(&atm), stored(&atm));
    let add = |w: WorkspaceId, p: &str, body: Value| {
        kind(block_on(add_task(
            app.state::<AppState>(),
            w,
            project_id(p),
            RequestBody::from_json(body),
        )))
    };
    let move_to = |key: &str, body: Value| {
        kind(block_on(move_task_status(
            app.state::<AppState>(),
            WorkspaceId::default_workspace(),
            project_id("p1"),
            key.into(),
            RequestBody::from_json(body),
        )))
    };
    let default = WorkspaceId::default_workspace;
    for (what, refused, expected) in [
        (
            "a list",
            add(default(), "p1", json!(["inbox", "x"])),
            "invalid",
        ),
        (
            "the tasks' collection",
            add(default(), "p1", json!({"collection": "tasks", "text": "x"})),
            "invalid",
        ),
        (
            "another author",
            add(
                default(),
                "p1",
                json!({"collection": "inbox", "text": "x", "by": "claude:a"}),
            ),
            "invalid",
        ),
        (
            "no such project",
            add(default(), "p9", json!({"collection": "inbox", "text": "x"})),
            "not_found",
        ),
        (
            "no such workspace",
            add(
                workspace_id("gone"),
                "p1",
                json!({"collection": "inbox", "text": "x"}),
            ),
            "not_found",
        ),
        (
            "a discard without why",
            move_to(&open, json!({"status": "discarded"})),
            "invalid",
        ),
        (
            "an open item restored",
            move_to(&open, json!({"status": "created"})),
            "refused",
        ),
        (
            "an injection",
            move_to(&open, json!({"status": "injected"})),
            "invalid",
        ),
        (
            "a task of the tasks",
            move_to("T-1", json!({"status": "discarded", "reason": "x"})),
            "invalid",
        ),
        (
            "no such item",
            move_to("IN-99", json!({"status": "discarded", "reason": "x"})),
            "not_found",
        ),
    ] {
        assert_eq!(refused, expected, "{what}");
    }
    assert_eq!((items(&atm), stored(&atm)), before);
}
