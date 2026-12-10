//! The workspaces' commands (docs/workspaces-sidebar-design.md §8, ATM-840): the app's first writes to the user's
//! workspaces, each an atm-lib call made as the user on their action in the page, the call `atm workspace`'s command
//! of the same work makes. A workspace made, its look and place changed, deleted; a project added (one atm knows, by
//! its ID in another workspace, or a folder by the path the user gave), set up in a folder with no project yet (after
//! the page's confirmation), removed; the projects whose folder is gone removed. And the system's folder dialog, which
//! only reads the user's pick.

use std::path::Path;

use atm_common::workspace_ids::WorkspaceId;
use atm_lib::Workspaces;
use atm_lib::workspaces::{NewWorkspace, WorkspaceChange, project_id, workspace_id};
use serde::Deserialize;
use serde_json::{Value, json};
use specta::Type;
use tauri::{AppHandle, Runtime, State};

use super::reads::workspace;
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
    pub before: Option<String>,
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
        workspace: String,
        /// Its ID there.
        project: String,
    },
    /// A folder the user picked.
    Folder {
        /// Its absolute path.
        path: String,
    },
}

/// Make workspace `id`, with `look`, and no projects: `{workspace, created, name?, icon?, color?}`. Nothing is left
/// behind when the look is refused.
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
    id: &str,
    edit: &WorkspaceEdit,
) -> Result<Value, AppError> {
    let order = match &edit.order {
        Some(o) => Some(atm_lib::workspaces::WorkspaceOrder {
            before: o.before.as_deref().map(workspace_id).transpose()?,
        }),
        None => None,
    };
    let change = WorkspaceChange {
        name: edit.name.clone(),
        icon: edit.icon.clone(),
        color: edit.color.clone(),
        order,
    };
    Ok(json!(workspaces.change(&workspace_id(id)?, &change)?))
}

/// Delete workspace `id`; its projects stay on disk and in the other workspaces: `{workspace, deleted}`.
///
/// # Errors
/// `default`, no such workspace, the state folder's lock or the file.
pub fn delete_workspace_in(workspaces: &Workspaces, id: &str) -> Result<Value, AppError> {
    let found = workspace(workspaces, id)?;
    workspaces.delete(found.id())?;
    Ok(json!({"workspace": found.id(), "deleted": true}))
}

/// Add to workspace `id` the project `from` names: `{result, project, damaged}`, or for a folder with no project yet
/// `{result: "no_project", folder}`.
///
/// # Errors
/// No such workspace or project; a path that isn't an absolute one to a folder, or whose task folder is a symlink (I6);
/// a project that opted out of the dashboard; the state folder's lock or the file.
pub fn add_project_in(
    workspaces: &Workspaces,
    id: &str,
    from: &ProjectSource,
) -> Result<Value, AppError> {
    let id = workspace_id(id)?;
    Ok(match from {
        ProjectSource::Known { workspace, project } => workspaces
            .add_known_project(&id, &workspace_id(workspace)?, &project_id(project)?)?
            .to_value(),
        ProjectSource::Folder { path } => workspaces.add_folder(&id, Path::new(path))?.to_value(),
    })
}

/// Set up a project in the folder `path` (`atm db init`'s work, named after the folder) and add it to workspace `id`
/// only; a folder with a project already is only added: `{result, project, damaged, set_up}`.
///
/// # Errors
/// As [`add_project_in`] for a folder, and what setting it up refuses.
pub fn set_up_project_in(workspaces: &Workspaces, id: &str, path: &str) -> Result<Value, AppError> {
    Ok(workspaces
        .set_up_folder(&workspace_id(id)?, Path::new(path))?
        .to_value())
}

/// Remove project `project` (its ID) from workspace `id` only; its folder and tasks stay: `{removed, damaged}`.
///
/// # Errors
/// No such workspace or project, the state folder's lock or the file.
pub fn remove_project_in(
    workspaces: &Workspaces,
    id: &str,
    project: &str,
) -> Result<Value, AppError> {
    Ok(workspaces
        .remove_listed_project(&workspace_id(id)?, &project_id(project)?)?
        .to_value())
}

/// Remove from workspace `id` the projects whose folder is gone (`atm workspace prune`): `{removed, damaged}`.
///
/// # Errors
/// No such workspace, the state folder's lock or the file.
pub fn prune_in(workspaces: &Workspaces, id: &str) -> Result<Value, AppError> {
    Ok(workspace(workspaces, id)?.prune()?.to_value())
}

/// A change made: the menus list the workspaces and the shown one's projects (ATM-846), so they are made again.
fn changed<R: Runtime>(
    app: &AppHandle<R>,
    made: Result<Value, AppError>,
) -> Result<Json, AppError> {
    let value = made?;
    // Made again where there is one (the app sets it as it starts), on the main thread, where menus are made; the
    // answer doesn't wait for it
    if app.menu().is_some() {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || crate::menu::refresh(&handle));
    }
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
    workspace: String,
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
    workspace: String,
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
    workspace: String,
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
    workspace: String,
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
    workspace: String,
    project: String,
) -> Result<Json, AppError> {
    changed(
        &app,
        remove_project_in(&state.workspaces, &workspace, &project),
    )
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
    workspace: String,
) -> Result<Json, AppError> {
    changed(&app, prune_in(&state.workspaces, &workspace))
}

/// The folder the user picks in the system's folder dialog, over the window that asks, for Add project: its path, or
/// none when they cancel. It only reads the user's choice: the page hands the path to `add_workspace_project`, which
/// checks it. The dialog plugin is used from Rust only; the page has no permission of its own (I25).
///
/// # Errors
/// A pick that isn't a path on disk.
#[tauri::command]
#[specta::specta]
pub async fn choose_folder<R: Runtime>(
    window: tauri::WebviewWindow<R>,
) -> Result<Option<String>, AppError> {
    use tauri_plugin_dialog::DialogExt;
    // An async command runs off the main thread, where the dialog's blocking call may wait for the user
    let picked = window
        .dialog()
        .file()
        .set_parent(&window)
        .set_title("Add a folder")
        .blocking_pick_folder();
    picked
        .map(|folder| {
            folder
                .into_path()
                .map(|path| path.to_string_lossy().into_owned())
                .map_err(|e| AppError::Failed(e.to_string()))
        })
        .transpose()
}
