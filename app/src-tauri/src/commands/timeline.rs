//! The timeline's commands (docs/timeline-design.md §4, ATM-816), each the REST route of the same name: a project's
//! timeline in a window, and All projects' (each project's sprints and releases). Read only.

use atm_lib::timeline::{self, Bucket, across, window_of};
use serde_json::{Value, json};
use tauri::State;

use super::reads::{listed_projects, member};
use super::state::{AppError, AppState, Json};

/// The state's now, to the minute, as the routes take it
fn this_minute(state: &AppState) -> i64 {
    let at = state.clock.now();
    at - at.rem_euclid(60)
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
    workspace: String,
    project: String,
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
    let project = member(&state.workspaces, &workspace, &project)?.project()?;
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
    workspace: String,
    from: Option<String>,
    to: Option<String>,
) -> Result<Json, AppError> {
    let now = this_minute(&state);
    let window = window_of(from.as_deref(), to.as_deref(), now)?;
    let projects = listed_projects(&state.workspaces, &workspace)?
        .iter()
        .filter(|p| !p.get("missing").and_then(Value::as_bool).unwrap_or(false))
        .filter_map(|p| {
            let id = p.get("id").and_then(Value::as_str)?;
            let name = p
                .get("summary")
                .and_then(|s| s.get("key"))
                .and_then(Value::as_str)
                .filter(|k| !k.is_empty())
                .or_else(|| p.get("name").and_then(Value::as_str))
                .unwrap_or(id);
            let project = member(&state.workspaces, &workspace, id)
                .ok()?
                .project()
                .ok()?;
            let shown = timeline::timeline(&project, window, None, now).ok()?;
            Some((id.to_owned(), name.to_owned(), shown))
        })
        .collect();
    Ok(Json(json!(across(window, projects))))
}
