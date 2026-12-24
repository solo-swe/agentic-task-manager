//! A project's tasks changed from the page, as the user: an inbox item added (`POST …/tasks`, ATM-1182), a task's
//! definition from the Edit mode (`PATCH …/tasks/<key>`, ATM-1171), an inbox item's status (`PUT …/tasks/<key>/status`,
//! ATM-1182), and a task's conversation (ATM-1172), the routes `POST …/tasks/<key>/comments` and its resolution; each
//! the REST route of the same work as a command, through the same atm-lib call, the request read with only its fields.

use atm_common::task::CommentId;
use atm_common::{ProjectId, WorkspaceId};
use atm_lib::changes::{self, CommentRequest, ThreadAnswer};
use atm_lib::clashes::{self, ClashSettlement, ProjectClashes};
use atm_lib::edit::{TaskEditAnswer, TaskEditRequest, edit_by_request};
use atm_lib::inbox::{ItemAnswer, NewTask, StatusMove, add_from_page, move_status};
use atm_lib::undo::{self, UndoAnswer};
use tauri::State;

use super::request_body::RequestBody;
use super::reviews::as_user;
use super::state::{AppError, AppState};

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
    task: RequestBody<NewTask>,
) -> Result<ItemAnswer, AppError> {
    let mut project = as_user(&state.workspaces, &workspace, &project)?;
    let new = task.request()?;
    Ok(ItemAnswer {
        item: add_from_page(&mut project, &new)?,
    })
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
    status: RequestBody<StatusMove>,
) -> Result<ItemAnswer, AppError> {
    let mut project = as_user(&state.workspaces, &workspace, &project)?;
    let move_to = status.request()?;
    Ok(ItemAnswer {
        item: move_status(&mut project, &key, &move_to)?,
    })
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
    edit: RequestBody<TaskEditRequest>,
) -> Result<TaskEditAnswer, AppError> {
    let mut project = as_user(&state.workspaces, &workspace, &project)?;
    let request = edit.request()?;
    let task = project.working_task(&key)?;
    let report = edit_by_request(&mut project, &task, &request)?;
    Ok(TaskEditAnswer {
        task: report.task,
        changed: report.changed,
    })
}

/// `POST …/tasks/<key>/undo` (ATM-1246): the task's last change taken back, from the user's undo list, through atm's
/// rules, as the user. Answers the task and which change it was.
///
/// # Errors
/// No such workspace, project or task; nothing to undo; a change with no way back, or a field set since; what the rules
/// refuse.
#[tauri::command]
#[specta::specta]
pub async fn undo_task(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    key: String,
) -> Result<UndoAnswer, AppError> {
    let mut project = as_user(&state.workspaces, &workspace, &project)?;
    let task = project.working_task(&key)?;
    let report = undo::undo_task(&mut project, &task)?;
    Ok(UndoAnswer {
        task: report.task,
        change: report.kind,
    })
}

/// `POST …/tasks/<key>/redo` (ATM-1246): the task's last undone change made again, as `undo_task` takes one back.
///
/// # Errors
/// As [`undo_task`], with nothing undone to redo.
#[tauri::command]
#[specta::specta]
pub async fn redo_task(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    key: String,
) -> Result<UndoAnswer, AppError> {
    let mut project = as_user(&state.workspaces, &workspace, &project)?;
    let task = project.working_task(&key)?;
    let report = undo::redo_task(&mut project, &task)?;
    Ok(UndoAnswer {
        task: report.task,
        change: report.kind,
    })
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
    comment: RequestBody<CommentRequest>,
) -> Result<ThreadAnswer, AppError> {
    let mut project = as_user(&state.workspaces, &workspace, &project)?;
    let request = comment.request()?;
    let task = project.working_task(&key)?;
    let receipt = changes::comment_on_task(&mut project, &task, &request)?;
    Ok(ThreadAnswer {
        thread: receipt.thread(),
    })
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
) -> Result<ThreadAnswer, AppError> {
    let mut project = as_user(&state.workspaces, &workspace, &project)?;
    let task = project.working_task(&key)?;
    let resolved = changes::resolve_task_thread(&mut project, &task, &thread)?;
    Ok(ThreadAnswer {
        thread: changes::thread_of(&resolved, &CommentId::parse(&thread)?),
    })
}

/// `POST …/projects/<p>/settlements` (ATM-1219): a clash settled with the person's value, as the user; through
/// `clashes::settle`. Answers the project's clashes left.
///
/// # Errors
/// No such workspace or project; a body that isn't a settlement; a clash that changed or was settled since; a store
/// that keeps none.
#[tauri::command]
#[specta::specta]
pub async fn settle_clash(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    settlement: RequestBody<ClashSettlement>,
) -> Result<ProjectClashes, AppError> {
    let mut project = as_user(&state.workspaces, &workspace, &project)?;
    let request = settlement.request()?;
    clashes::settle(&mut project, &request)?;
    Ok(clashes::project_clashes(&project)?)
}

#[cfg(test)]
mod tests;
