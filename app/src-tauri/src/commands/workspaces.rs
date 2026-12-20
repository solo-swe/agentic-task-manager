//! The workspaces' commands (docs/workspaces-sidebar-design.md §8, ATM-840): the app's first writes to the user's
//! workspaces, each an atm-lib call made as the user on their action in the page, the call `atm workspace`'s command
//! of the same work makes. A workspace made, its look and place changed, deleted; a project added (one atm knows, by
//! its ID in another workspace, or a folder by the path the user gave), set up in a folder with no project yet (after
//! the page's confirmation), removed; the projects whose folder is gone removed. And the system's folder dialog, which
//! only reads the user's pick.

use std::path::Path;

use atm_common::{MachineId, ProjectId, RemoteEntryKey, WorkspaceId};
use atm_lib::Workspaces;
use atm_lib::workspaces::{NewWorkspace, ProjectPlace, WorkspaceChange};
use serde::Deserialize;
use serde_json::{Value, json};
use specta::Type;
use tauri::{AppHandle, Runtime, State};

use super::state::{AppError, AppState, Json};

/// How a workspace looks (`atm workspace edit`'s `--name`, `--icon`, `--tint`): each given is set, an empty one cleared,
/// one not given kept.
#[derive(Debug, Clone, Default, Deserialize, Type)]
#[serde(default, deny_unknown_fields)]
pub struct WorkspaceLook {
    /// The name it shows.
    pub name: Option<String>,
    /// One of the workspace icons, a Lucide name (ATM-885).
    pub icon: Option<String>,
    /// One of the project colors.
    pub color: Option<String>,
}

/// Where a workspace moves to (`atm workspace move`): just before `before`, or to the end without one.
#[derive(Debug, Clone, Default, Deserialize, Type)]
#[serde(default, deny_unknown_fields)]
pub struct WorkspaceOrder {
    /// The workspace it goes before; the end when none.
    pub before: Option<WorkspaceId>,
}

/// A workspace's change: its look, its place in the order, or both.
#[derive(Debug, Clone, Default, Deserialize, Type)]
#[serde(default, deny_unknown_fields)]
pub struct WorkspaceEdit {
    /// The name it shows.
    pub name: Option<String>,
    /// One of the workspace icons, a Lucide name (ATM-885).
    pub icon: Option<String>,
    /// One of the project colors.
    pub color: Option<String>,
    /// Where it moves to.
    pub order: Option<WorkspaceOrder>,
}

/// The project a workspace gains: one atm knows, by its ID in another workspace, or a folder by the path the user gave
/// (the only path the page hands the app).
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ProjectSource {
    /// A project of another workspace.
    Known {
        /// The workspace it is in.
        workspace: WorkspaceId,
        /// Its ID there.
        project: ProjectId,
    },
    /// A folder the user picked.
    Folder {
        /// Its absolute path.
        path: String,
    },
}

/// Make workspace `id`, with `look`, and no projects: `{workspace, created, name?, icon?, color?}`. Nothing is left
/// behind when the look is refused. `id` is the text the user typed, parsed here so its refusal says what an ID is.
///
/// # Errors
/// An ID that isn't one, one taken (`Conflict`), a look that isn't one, the state folder's lock or the file.
pub fn create_workspace_in(
    workspaces: &Workspaces,
    id: &str,
    look: &WorkspaceLook,
) -> Result<Value, AppError> {
    Ok(json!(workspaces.create_with(&NewWorkspace {
        id: WorkspaceId::parse(id)?,
        name: look.name.clone(),
        icon: look.icon.clone(),
        color: look.color.clone(),
    })?))
}

/// Change workspace `id`'s look, its place, or both: `{workspace, name?, icon?, color?, order?: the order after}`.
///
/// # Errors
/// No such workspace, nothing to change, a look that isn't one, `before` the workspace itself or none, the state
/// folder's lock or the files.
pub fn edit_workspace_in(
    workspaces: &Workspaces,
    id: &WorkspaceId,
    edit: &WorkspaceEdit,
) -> Result<Value, AppError> {
    let change = WorkspaceChange {
        name: edit.name.clone(),
        icon: edit.icon.clone(),
        color: edit.color.clone(),
        order: edit
            .order
            .as_ref()
            .map(|o| atm_lib::workspaces::WorkspaceOrder {
                before: o.before.clone(),
            }),
    };
    Ok(json!(workspaces.change(id, &change)?))
}

/// Delete workspace `id`; its projects stay on disk and in the other workspaces: `{workspace, deleted}`.
///
/// # Errors
/// `default`, no such workspace, the state folder's lock or the file.
pub fn delete_workspace_in(workspaces: &Workspaces, id: &WorkspaceId) -> Result<Value, AppError> {
    workspaces.workspace(id)?;
    workspaces.delete(id)?;
    Ok(json!({"workspace": id, "deleted": true}))
}

/// Add to workspace `id` the project `from` names: `{result, project, damaged}`, or for a folder with no project yet
/// `{result: "no_project", folder}`.
///
/// # Errors
/// No such workspace or project; a path that isn't an absolute one to a folder, or whose task folder is a symlink (I6);
/// a project that opted out of the dashboard; the state folder's lock or the file.
pub fn add_project_in(
    workspaces: &Workspaces,
    id: &WorkspaceId,
    from: &ProjectSource,
) -> Result<Value, AppError> {
    Ok(match from {
        ProjectSource::Known { workspace, project } => {
            json!(workspaces.add_known_project(id, workspace, project)?)
        }
        ProjectSource::Folder { path } => json!(workspaces.add_folder(id, Path::new(path))?),
    })
}

/// Set up a project in the folder `path` (`atm db init`'s work, named after the folder) and add it to workspace `id`
/// only; a folder with a project already is only added: `{result, project, damaged, set_up}`.
///
/// # Errors
/// As [`add_project_in`] for a folder, and what setting it up refuses.
pub fn set_up_project_in(
    workspaces: &Workspaces,
    id: &WorkspaceId,
    path: &str,
) -> Result<Value, AppError> {
    Ok(json!(workspaces.set_up_folder(id, Path::new(path))?))
}

/// Remove project `project` (its ID) from workspace `id` only; its folder and tasks stay: `{removed, damaged}`.
///
/// # Errors
/// No such workspace or project, the state folder's lock or the file.
pub fn remove_project_in(
    workspaces: &Workspaces,
    id: &WorkspaceId,
    project: &ProjectId,
) -> Result<Value, AppError> {
    Ok(json!(workspaces.remove_listed_project(id, project)?))
}

/// Remove from workspace `id` the projects whose folder is gone (`atm workspace prune`): `{removed, damaged}`.
///
/// # Errors
/// No such workspace, the state folder's lock or the file.
pub fn prune_in(workspaces: &Workspaces, id: &WorkspaceId) -> Result<Value, AppError> {
    Ok(json!(workspaces.workspace(id)?.prune()?))
}

/// A change made: the menus list the workspaces and the shown one's projects (ATM-846), so they are made again.
fn changed<R: Runtime>(
    app: &AppHandle<R>,
    made: Result<Value, AppError>,
) -> Result<Json, AppError> {
    let value = made?;
    crate::menu::remake(app);
    Ok(Json(value))
}

/// A new workspace, `atm workspace create` and `edit`'s look in one.
///
/// # Errors
/// As [`create_workspace_in`].
#[tauri::command]
#[specta::specta]
pub async fn create_workspace<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    workspace: String,
    look: WorkspaceLook,
) -> Result<Json, AppError> {
    changed(
        &app,
        create_workspace_in(&state.workspaces, &workspace, &look),
    )
}

/// A workspace's name, icon, color or place (`atm workspace edit` and `move`).
///
/// # Errors
/// As [`edit_workspace_in`].
#[tauri::command]
#[specta::specta]
pub async fn edit_workspace<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    edit: WorkspaceEdit,
) -> Result<Json, AppError> {
    changed(
        &app,
        edit_workspace_in(&state.workspaces, &workspace, &edit),
    )
}

/// A workspace deleted (`atm workspace delete`).
///
/// # Errors
/// As [`delete_workspace_in`].
#[tauri::command]
#[specta::specta]
pub async fn delete_workspace<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    workspace: WorkspaceId,
) -> Result<Json, AppError> {
    changed(&app, delete_workspace_in(&state.workspaces, &workspace))
}

/// A project added to a workspace (`atm workspace add-project`): one atm knows, or a picked folder.
///
/// # Errors
/// As [`add_project_in`].
#[tauri::command]
#[specta::specta]
pub async fn add_workspace_project<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    from: ProjectSource,
) -> Result<Json, AppError> {
    changed(&app, add_project_in(&state.workspaces, &workspace, &from))
}

/// A project set up in a picked folder that has none, then added (`atm db init` there, then `add-project`): only after
/// the page's confirmation, which names the folder.
///
/// # Errors
/// As [`set_up_project_in`].
#[tauri::command]
#[specta::specta]
pub async fn set_up_workspace_project<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    path: String,
) -> Result<Json, AppError> {
    changed(
        &app,
        set_up_project_in(&state.workspaces, &workspace, &path),
    )
}

/// A project removed from a workspace (`atm workspace remove-project`).
///
/// # Errors
/// As [`remove_project_in`].
#[tauri::command]
#[specta::specta]
pub async fn remove_workspace_project<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
) -> Result<Json, AppError> {
    changed(
        &app,
        remove_project_in(&state.workspaces, &workspace, &project),
    )
}

/// A project moved in a workspace's order (ATM-904: the sidebar's Projects section): just before `before`, or last
/// without one. `{workspace, projects}`, the order after.
///
/// # Errors
/// No such workspace or project, `before` the project itself, the state folder's lock or the file.
#[tauri::command]
#[specta::specta]
pub async fn move_workspace_project<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    project: ProjectId,
    before: Option<ProjectId>,
) -> Result<Json, AppError> {
    let moved = state
        .workspaces
        .move_listed_project(&workspace, &project, &ProjectPlace { before })
        .map(|order| json!(order))
        .map_err(AppError::from);
    changed(&app, moved)
}

/// A remote project moved within its machine's group of a workspace (ATM-1092: the sidebar's header per machine): the
/// project `project` of the machine's workspace `server_workspace` on `machine`, just before its project `before`
/// there, or after that workspace's last without one. `{moved}`; nothing on the machine changes.
///
/// # Errors
/// No such workspace, either project not listed as one of that machine workspace's, `before` the project itself, the
/// state folder's lock or the file.
#[tauri::command]
#[specta::specta]
pub async fn move_remote_project<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    machine: MachineId,
    server_workspace: WorkspaceId,
    project: ProjectId,
    before: Option<ProjectId>,
) -> Result<Json, AppError> {
    let moved = state
        .workspaces
        .runtime()
        .machines()
        .move_in_workspace(
            &workspace,
            &machine,
            &server_workspace,
            &project,
            before.as_ref(),
        )
        .map(|moved| json!({ "moved": moved }))
        .map_err(AppError::from);
    changed(&app, moved)
}

/// A remote entry removed from a workspace (ATM-1107: the sidebar's and the Workspaces screen's *Remove from …*, `atm
/// workspace remove-project --machine`): the project `project` of the machine's workspace `server_workspace` on
/// `machine`, by its ID there, or all of that workspace's without one. `{removed}`, false when the workspace didn't list
/// it; nothing on the machine changes, and the machine stays listed.
///
/// # Errors
/// No such workspace, the state folder's lock or the file.
#[tauri::command]
#[specta::specta]
pub async fn remove_remote_project<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    machine: MachineId,
    server_workspace: WorkspaceId,
    project: Option<ProjectId>,
) -> Result<Json, AppError> {
    let key = project
        .as_ref()
        .map_or(RemoteEntryKey::All, RemoteEntryKey::Project);
    let removed = state
        .workspaces
        .runtime()
        .machines()
        .remove_from_workspace(&workspace, &machine, &server_workspace, key)
        .map(|removed| json!({ "removed": removed }))
        .map_err(AppError::from);
    changed(&app, removed)
}

/// The projects whose folder is gone removed from a workspace (`atm workspace prune`).
///
/// # Errors
/// As [`prune_in`].
#[tauri::command]
#[specta::specta]
pub async fn prune_workspace<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    workspace: WorkspaceId,
) -> Result<Json, AppError> {
    changed(&app, prune_in(&state.workspaces, &workspace))
}

/// The system's folder dialog (`choose_folder`).
pub mod folder_dialog;

#[cfg(test)]
mod tests;
