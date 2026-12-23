//! A task changed from its details, as the user: its definition from the Edit mode (ATM-1171), the REST route
//! `PATCH …/tasks/<key>` as a command, and its conversation (ATM-1172), the routes `POST …/tasks/<key>/comments` and
//! its resolution; each through the same atm-lib call as its route, the request read with only its fields.

use atm_common::task::CommentId;
use atm_common::{ProjectId, WorkspaceId};
use atm_lib::changes::{self, CommentRequest};
use atm_lib::edit::{TaskEditRequest, edit_by_request};
use atm_lib::review_requests::request_from;
use serde_json::json;
use tauri::State;

use super::inbox::object;
use super::reviews::{ReviewRequest, as_user};
use super::state::{AppError, AppState, Json};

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
