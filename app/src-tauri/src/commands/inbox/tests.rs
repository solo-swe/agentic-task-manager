//! The inbox's commands, each called as the page calls it from a mock app whose state is an atm of memory parts (a
//! project keyed `APP`): an item added, edited, discarded, restored and replied to as the user, each answered as
//! atm-lib has it, the listing by state, and each refusal as atm-lib's kind, nothing written. The inbox's rules are
//! atm-lib's.

use atm_lib::inbox;
use atm_lib::runtime::MemoryRuntime;
use serde_json::{Value, json};
use tauri::Manager;
use tauri::async_runtime::block_on;
use tauri::test::MockRuntime;

use super::super::tests::{app_on, project_id, tasks_with, workspace_id};
use super::*;

fn fixture() -> MemoryRuntime {
    MemoryRuntime::of(tasks_with(
        &json!([]),
        &json!({"project": "App", "key": "APP"}),
    ))
}

fn default() -> WorkspaceId {
    WorkspaceId::default_workspace()
}

fn p1() -> ProjectId {
    project_id("p1")
}

fn request(body: Value) -> ReviewRequest {
    ReviewRequest(body)
}

/// The open items, `[id, text, state]` each, as the command lists them
fn items(app: &tauri::App<MockRuntime>, which: Option<&str>, archived: bool) -> Value {
    let listed = block_on(project_inbox(
        app.state(),
        default(),
        p1(),
        which.map(String::from),
        archived,
    ))
    .expect("the items")
    .0;
    json!(
        listed["items"]
            .as_array()
            .expect("its items")
            .iter()
            .map(|i| json!([i["id"], i["text"], i["state"]]))
            .collect::<Vec<_>>()
    )
}

/// `app` with the item `Note` added; its ID
fn with_note(app: &tauri::App<MockRuntime>) -> String {
    let added = block_on(add_inbox_item(
        app.state(),
        default(),
        p1(),
        request(json!({"text": "Note"})),
    ))
    .expect("added");
    added.0["item"]["id"].as_str().expect("its ID").to_owned()
}

/// An item added, edited, discarded and restored, each answering the item as it is now; the listing atm-lib's for the
/// state asked
#[test]
fn an_item_is_added_edited_discarded_and_restored() {
    let atm = fixture();
    let app = app_on(&atm);
    assert_eq!(items(&app, None, false), json!([]));
    let id = with_note(&app);
    assert_eq!(items(&app, None, false), json!([[id, "Note", "created"]]));
    let edited = block_on(edit_inbox_item(
        app.state(),
        default(),
        p1(),
        id.clone(),
        request(json!({"text": "Better"})),
    ))
    .expect("edited");
    assert_eq!(edited.0["item"]["text"], "Better");
    let discarded = block_on(decide_inbox_item(
        app.state(),
        default(),
        p1(),
        id.clone(),
        request(json!({"decision": "discarded", "reason": "Done already"})),
    ))
    .expect("discarded");
    assert_eq!(discarded.0["item"]["state"], "discarded");
    assert_eq!(items(&app, None, false), json!([]));
    assert_eq!(
        items(&app, Some("discarded"), false),
        json!([[id, "Better", "discarded"]])
    );
    let restored = block_on(decide_inbox_item(
        app.state(),
        default(),
        p1(),
        id.clone(),
        request(json!({"decision": "restored"})),
    ))
    .expect("restored");
    assert_eq!(restored.0["item"]["state"], "created");
    // The whole listing is atm-lib's
    let project = atm.open("p1");
    assert_eq!(
        block_on(project_inbox(app.state(), default(), p1(), None, false)),
        Ok(Json(json!(
            inbox::list(&project, inbox::listing_of(None).expect("open"), false).expect("listed")
        )))
    );
}

/// A question on an item, then its answer, each answered as the reply made
#[test]
fn a_reply_is_answered_as_made() {
    let atm = fixture();
    let app = app_on(&atm);
    let id = with_note(&app);
    let asked = block_on(reply_inbox_item(
        app.state(),
        default(),
        p1(),
        id.clone(),
        request(json!({"kind": "question", "body": "Which one?"})),
    ))
    .expect("a question");
    assert_eq!(asked.0["reply"]["body"], "Which one?");
    let answered = block_on(reply_inbox_item(
        app.state(),
        default(),
        p1(),
        id,
        request(json!({"kind": "answer", "body": "The first.", "answers": asked.0["reply"]["id"]})),
    ))
    .expect("an answer");
    assert_eq!(answered.0["reply"]["body"], "The first.");
}

/// Asked of you: none here, for a project known by its name
#[test]
fn nothing_is_asked_of_a_project_alone() {
    let atm = fixture();
    let app = app_on(&atm);
    assert_eq!(
        block_on(inbox_asked(app.state(), default(), p1())),
        Ok(Json(json!({"asked": []})))
    );
}

/// What isn't a request (a list, a field of the wrong type), a state or item that isn't one, a workspace or project
/// that isn't: each refused as atm-lib's kind, and nothing written
#[test]
#[allow(clippy::too_many_lines)] // reason: one table, a row per case
fn a_change_atm_lib_refuses_is_its_kind_and_writes_nothing() {
    let atm = fixture();
    let app = app_on(&atm);
    let id = with_note(&app);
    let before = items(&app, Some("all"), false);
    let state = || app.state::<AppState>();
    let kind = |result: Result<Json, AppError>| match result {
        Ok(answer) => panic!("not refused: {}", answer.0),
        Err(AppError::NotFound(_)) => "not_found",
        Err(AppError::Invalid(_)) => "invalid",
        Err(AppError::Refused(_)) => "refused",
        Err(AppError::Conflict(_)) => "conflict",
        Err(AppError::TooLarge(_)) => "too_large",
        Err(AppError::Failed(_)) => "failed",
    };
    for (what, refused, expected) in [
        (
            "a list for a body",
            kind(block_on(add_inbox_item(
                state(),
                default(),
                p1(),
                request(json!(["x"])),
            ))),
            "invalid",
        ),
        (
            "an empty text",
            kind(block_on(add_inbox_item(
                state(),
                default(),
                p1(),
                request(json!({"text": "  "})),
            ))),
            "invalid",
        ),
        (
            "a text that isn't one",
            kind(block_on(edit_inbox_item(
                state(),
                default(),
                p1(),
                id.clone(),
                request(json!({"text": 3})),
            ))),
            "invalid",
        ),
        (
            "an item that isn't an ID",
            kind(block_on(edit_inbox_item(
                state(),
                default(),
                p1(),
                "nope".into(),
                request(json!({"text": "x"})),
            ))),
            "invalid",
        ),
        (
            "no such item",
            kind(block_on(decide_inbox_item(
                state(),
                default(),
                p1(),
                "APP-IN-99".into(),
                request(json!({"decision": "restored"})),
            ))),
            "not_found",
        ),
        (
            "a decision that isn't the user's",
            kind(block_on(decide_inbox_item(
                state(),
                default(),
                p1(),
                id.clone(),
                request(json!({"decision": "injected", "tasks": ["APP-1"]})),
            ))),
            "invalid",
        ),
        (
            "a reply of no kind",
            kind(block_on(reply_inbox_item(
                state(),
                default(),
                p1(),
                id.clone(),
                request(json!({"kind": "shout", "body": "x"})),
            ))),
            "invalid",
        ),
        (
            "a listing of no such state",
            kind(block_on(project_inbox(
                state(),
                default(),
                p1(),
                Some("lost".into()),
                false,
            ))),
            "invalid",
        ),
        (
            "no such workspace",
            kind(block_on(inbox_asked(state(), workspace_id("gone"), p1()))),
            "not_found",
        ),
        (
            "no such project",
            kind(block_on(add_inbox_item(
                state(),
                default(),
                project_id("p9"),
                request(json!({"text": "x"})),
            ))),
            "not_found",
        ),
    ] {
        assert_eq!(refused, expected, "{what}");
    }
    assert_eq!(items(&app, Some("all"), false), before);
}
