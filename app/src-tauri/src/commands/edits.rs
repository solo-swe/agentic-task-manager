//! A project's tasks changed from the page, as the user: an inbox item added (`POST …/tasks`, ATM-1182), a task's
//! definition from the Edit mode (`PATCH …/tasks/<key>`, ATM-1171), an inbox item's status (`PUT …/tasks/<key>/status`,
//! ATM-1182), and a task's conversation (ATM-1172), the routes `POST …/tasks/<key>/comments` and its resolution; each
//! the REST route of the same work as a command, through the same atm-lib call, the request read with only its fields.

use atm_common::task::CommentId;
use atm_common::{ProjectId, WorkspaceId};
use atm_lib::changes::{self, CommentRequest};
use atm_lib::edit::{TaskEditRequest, edit_by_request};
use atm_lib::inbox::{NewTask, StatusMove, add_from_page, move_status};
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

/// `POST …/tasks`: an inbox item added (`{collection: "inbox", text}`), as the user. Answers the item.
///
/// # Errors
/// No such workspace or project; a body that isn't one; the tasks' collection; what the inbox's rules refuse.
#[tauri::command]
#[specta::specta]
pub async fn add_task(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    task: ReviewRequest,
) -> Result<Json, AppError> {
    let mut project = as_user(&state.workspaces, &workspace, &project)?;
    let new: NewTask = request_from(object(task)?)?;
    Ok(Json(json!({ "item": add_from_page(&mut project, &new)? })))
}

/// `PUT …/tasks/<key>/status`: an inbox item discarded, with why, or restored, as the user. Answers the item.
///
/// # Errors
/// No such workspace, project or item; a body that isn't a move; what the inbox's rules refuse.
#[tauri::command]
#[specta::specta]
pub async fn move_task_status(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    key: String,
    status: ReviewRequest,
) -> Result<Json, AppError> {
    let mut project = as_user(&state.workspaces, &workspace, &project)?;
    let move_to: StatusMove = request_from(object(status)?)?;
    Ok(Json(
        json!({ "item": move_status(&mut project, &key, &move_to)? }),
    ))
}

/// `PATCH …/tasks/<key>`: what `atm task edit` takes, as the user. Answers the task as edited and the fields that
/// changed.
///
/// # Errors
/// No such workspace, project or task; a body that isn't an edit; what the rules or the collection's policy refuse.
#[tauri::command]
#[specta::specta]
pub async fn edit_task(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    key: String,
    edit: ReviewRequest,
) -> Result<Json, AppError> {
    let mut project = as_user(&state.workspaces, &workspace, &project)?;
    let request: TaskEditRequest = request_from(object(edit)?)?;
    let task = project.working_task(&key)?;
    let report = edit_by_request(&mut project, &task, &request)?;
    Ok(Json(
        json!({ "task": report.task, "changed": report.changed }),
    ))
}

/// `POST …/tasks/<key>/comments` (ATM-1169's route, ATM-1172's command): a comment in the task's conversation, a
/// thread started or a reply (`reply_to`), ticking `issue` or not, as the user; through `changes::comment_on_task`.
/// Answers the thread as it is now.
///
/// # Errors
/// No such workspace, project, task or thread; a body that isn't a comment; what the policy refuses.
#[tauri::command]
#[specta::specta]
pub async fn comment_on_task(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    key: String,
    comment: ReviewRequest,
) -> Result<Json, AppError> {
    let mut project = as_user(&state.workspaces, &workspace, &project)?;
    let request: CommentRequest = request_from(object(comment)?)?;
    let task = project.working_task(&key)?;
    let receipt = changes::comment_on_task(&mut project, &task, &request)?;
    Ok(Json(json!({ "thread": receipt.thread() })))
}

/// `POST …/tasks/<key>/comments/<thread>/resolution`: an open issue resolved, as the user; through
/// `changes::resolve_task_thread`. Answers the thread as it is now.
///
/// # Errors
/// No such workspace, project, task or thread; one that isn't an open issue; what the rules refuse.
#[tauri::command]
#[specta::specta]
pub async fn resolve_task_thread(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    key: String,
    thread: String,
) -> Result<Json, AppError> {
    let mut project = as_user(&state.workspaces, &workspace, &project)?;
    let task = project.working_task(&key)?;
    let resolved = changes::resolve_task_thread(&mut project, &task, &thread)?;
    Ok(Json(
        json!({ "thread": changes::thread_of(&resolved, &CommentId::parse(&thread)?) }),
    ))
}

#[cfg(test)]
mod tests;
