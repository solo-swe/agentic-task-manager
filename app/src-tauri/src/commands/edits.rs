//! A task's definition edited from the details' Edit mode (ATM-1171): the REST route `PATCH …/tasks/<key>` as a
//! command, through the same atm-lib call (`edit::edit_by_request`) as the user, the request read with only its fields.

use atm_common::{ProjectId, WorkspaceId};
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

#[cfg(test)]
mod tests;
