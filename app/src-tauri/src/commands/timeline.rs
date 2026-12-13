//! The timeline's commands (docs/timeline-design.md §4, ATM-816), each the REST route of the same name: a project's
//! timeline in a window, and All projects' (each project's sprints and releases). Read only.

use atm_common::{Instant, ProjectId, WorkspaceId};
use atm_lib::timeline::{self, Bucket, window_of};
use serde_json::json;
use tauri::State;

use super::state::{AppError, AppState, Json};

/// The runtime's now, to the minute, as the routes take it
fn this_minute(state: &AppState) -> Instant {
    let seconds = state.workspaces.runtime().clock().now().unix_seconds();
    Instant::from_unix_seconds(seconds - seconds.rem_euclid(60))
}

/// `GET …/projects/<p>/timeline?from=&to=&bucket=`: the project's timeline in the window (the last 30 days without
/// one), task events per `day` or `week` with a bucket.
///
/// # Errors
/// No such workspace or project; a window or bucket that isn't one; data that can't be read.
#[tauri::command]
#[specta::specta]
pub async fn project_timeline(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    from: Option<String>,
    to: Option<String>,
    bucket: Option<String>,
) -> Result<Json, AppError> {
    let now = this_minute(&state);
    let window = window_of(from.as_deref(), to.as_deref(), now)?;
    let bucket = bucket
        .filter(|b| !b.trim().is_empty())
        .map(|b| Bucket::parse(&b))
        .transpose()?;
    let project = state
        .workspaces
        .workspace(&workspace)?
        .member(&project)?
        .project()?;
    Ok(Json(json!(timeline::timeline(
        &project, window, bucket, now
    )?)))
}

/// `GET <w>/timeline?from=&to=`: All projects' timeline, each listed project's sprints and releases in the window; a
/// missing or unreadable project left out.
///
/// # Errors
/// No such workspace; a window that isn't one.
#[tauri::command]
#[specta::specta]
pub async fn timeline(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    from: Option<String>,
    to: Option<String>,
) -> Result<Json, AppError> {
    let now = this_minute(&state);
    let window = window_of(from.as_deref(), to.as_deref(), now)?;
    let workspace = state.workspaces.workspace(&workspace)?;
    Ok(Json(json!(timeline::of_workspace(&workspace, window, now))))
}

#[cfg(test)]
mod tests;
