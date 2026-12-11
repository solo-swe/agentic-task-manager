//! The inbox's commands (docs/inbox-design.md §7, ATM-761), each the REST route of the same name, acting as the user:
//! the items, an item added, its text changed, a person's decision (discarded or restored), and a reply on it
//! (ATM-811). No command injects an item: an agent records that with `atm inbox inject`.

use atm_common::{ProjectId, WorkspaceId};
use atm_lib::inbox;
use atm_lib::review_requests::request_from;
use serde_json::{Value, json};
use tauri::State;

use super::reviews::{ReviewRequest, as_user};
use super::state::{AppError, AppState, Json};

/// A request's body: an object, as the routes take it (a list would fill a request's fields in order)
pub(super) fn object(body: ReviewRequest) -> Result<Value, AppError> {
    if body.0.is_object() {
        Ok(body.0)
    } else {
        Err(atm_common::Error::Invalid("not this request: the body is an object".into()).into())
    }
}

/// `GET …/inbox?state=&archived=`: the items `state` names (the open ones when none), of the archive with `archived`.
///
/// # Errors
/// No such workspace or project; a state that isn't one; an inbox that can't be read.
#[tauri::command]
#[specta::specta]
pub async fn project_inbox(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    which: Option<String>,
    archived: bool,
) -> Result<Json, AppError> {
    let project = state
        .workspaces
        .workspace(&workspace)?
        .member(&project)?
        .project()?;
    let listed = inbox::list(&project, inbox::listing_of(which.as_deref())?, archived)?;
    Ok(Json(json!(listed)))
}

/// `GET …/inbox/asked` (ATM-814): *Asked of you*, the open items this project left in the user's other registered
/// projects with a question waiting on it, each with the project it is in. Read only.
///
/// # Errors
/// No such workspace or project; a project with no name to be known by elsewhere.
#[tauri::command]
#[specta::specta]
pub async fn inbox_asked(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
) -> Result<Json, AppError> {
    let project = state
        .workspaces
        .workspace(&workspace)?
        .member(&project)?
        .project()?;
    Ok(Json(json!({ "asked": inbox::asked_of(&project)? })))
}

/// `POST …/inbox`: an item added, as the user.
///
/// # Errors
/// No such workspace or project; a body that isn't one; what the inbox's rules refuse.
#[tauri::command]
#[specta::specta]
pub async fn add_inbox_item(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    item: ReviewRequest,
) -> Result<Json, AppError> {
    let mut project = as_user(&state.workspaces, &workspace, &project)?;
    let item: inbox::NewItem = request_from(object(item)?)?;
    Ok(Json(
        json!({ "item": inbox::add(&mut project, &item.text, None)? }),
    ))
}

/// `PATCH …/inbox/<IN>`: an open item's text, as the user.
///
/// # Errors
/// As [`add_inbox_item`].
#[tauri::command]
#[specta::specta]
pub async fn edit_inbox_item(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    id: String,
    edit: ReviewRequest,
) -> Result<Json, AppError> {
    let mut project = as_user(&state.workspaces, &workspace, &project)?;
    let edit: inbox::ItemEdit = request_from(object(edit)?)?;
    Ok(Json(
        json!({ "item": inbox::edit(&mut project, &inbox::item_reference(&id)?, &edit.text)? }),
    ))
}

/// `POST …/inbox/<IN>/decisions`: a person's decision, discarded (with a reason) or restored.
///
/// # Errors
/// As [`add_inbox_item`].
#[tauri::command]
#[specta::specta]
pub async fn decide_inbox_item(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    id: String,
    decision: ReviewRequest,
) -> Result<Json, AppError> {
    let mut project = as_user(&state.workspaces, &workspace, &project)?;
    let decision: inbox::ItemDecision = request_from(object(decision)?)?;
    Ok(Json(
        json!({ "item": inbox::decide(&mut project, &inbox::item_reference(&id)?, &decision)? }),
    ))
}

/// `POST …/inbox/<IN>/replies` (ATM-811): a reply, a note, a question or an answer, as the user of this project.
///
/// # Errors
/// As [`add_inbox_item`].
#[tauri::command]
#[specta::specta]
pub async fn reply_inbox_item(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    id: String,
    reply: ReviewRequest,
) -> Result<Json, AppError> {
    let mut project = as_user(&state.workspaces, &workspace, &project)?;
    let reply: inbox::ItemReply = request_from(object(reply)?)?;
    Ok(Json(
        json!({ "reply": inbox::reply_to(&mut project, &inbox::item_reference(&id)?, &reply)? }),
    ))
}

#[cfg(test)]
mod tests;
