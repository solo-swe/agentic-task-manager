use atm_common::{ProjectId, WorkspaceId};
use atm_lib::inbox::{self, AskedList};
use tauri::State;

use super::state::{AppError, AppState};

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
) -> Result<AskedList, AppError> {
    let project = state
        .workspaces
        .workspace(&workspace)?
        .member(&project)?
        .project()?;
    Ok(AskedList {
        asked: inbox::asked_of(&project)?,
    })
}

#[cfg(test)]
mod tests;
