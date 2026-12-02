//! The workspaces' commands (docs/workspaces-sidebar-design.md §8, ATM-840): the app's first writes to the user's
//! workspaces, each an atm-lib call made as the user on their action in the page, the call `atm workspace`'s command
//! of the same work makes. A workspace made, its look and place changed, deleted; a project added (one atm knows, by
//! its ID in another workspace, or a folder from the system's picker), set up in a folder with no project yet (after
//! the page's confirmation), removed; the projects whose folder is gone removed.

use std::path::Path;

use atm_lib::Workspaces;
use atm_lib::workspaces::folder;
use serde::Deserialize;
use serde_json::{Value, json};
use specta::Type;
use tauri::State;

use super::reads::workspace;
use super::state::{AppError, AppState, Json};

/// How a workspace looks (`atm workspace edit`'s `--name`, `--icon`, `--tint`): each given is set, an empty one cleared,
/// one not given kept.
#[derive(Debug, Clone, Default, Deserialize, Type)]
#[serde(default, deny_unknown_fields)]
pub struct WorkspaceLook {
    /// The name it shows.
    pub name: Option<String>,
    /// One emoji.
    pub icon: Option<String>,
    /// One of the project colors.
    pub color: Option<String>,
}

impl WorkspaceLook {
    fn is_empty(&self) -> bool {
        self.name.is_none() && self.icon.is_none() && self.color.is_none()
    }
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
    /// One emoji.
    pub icon: Option<String>,
    /// One of the project colors.
    pub color: Option<String>,
    /// Where it moves to.
    pub order: Option<WorkspaceOrder>,
}

/// The project a workspace gains: one atm knows, by its ID in another workspace, or the folder the system's picker
/// gave (the only path the page hands the app).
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
    if !workspaces.create(id)? {
        return Err(AppError::Conflict(format!(
            "there is a workspace {id} already"
        )));
    }
    let mut answer = json!({"workspace": id, "created": true});
    if !look.is_empty() {
        match workspaces.edit(
            id,
            look.name.as_deref(),
            look.icon.as_deref(),
            look.color.as_deref(),
        ) {
            Ok(set) => answer = merged(answer, &set),
            Err(error) => {
                let _ = workspaces.delete(id);
                return Err(error.into());
            }
        }
    }
    Ok(answer)
}

/// `answer` with `more`'s fields.
fn merged(mut answer: Value, more: &Value) -> Value {
    if let (Some(to), Some(from)) = (answer.as_object_mut(), more.as_object()) {
        to.extend(from.iter().map(|(k, v)| (k.clone(), v.clone())));
    }
    answer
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
    workspace(workspaces, id)?;
    let look = WorkspaceLook {
        name: edit.name.clone(),
        icon: edit.icon.clone(),
        color: edit.color.clone(),
    };
    if look.is_empty() && edit.order.is_none() {
        return Err(AppError::Invalid(
            "say what to change: its name, icon, color or order".into(),
        ));
    }
    let mut answer = json!({"workspace": id});
    if !look.is_empty() {
        let set = workspaces.edit(
            id,
            look.name.as_deref(),
            look.icon.as_deref(),
            look.color.as_deref(),
        )?;
        answer = merged(answer, &set);
    }
    if let Some(order) = &edit.order {
        answer["order"] = json!(workspaces.move_before(id, order.before.as_deref())?);
    }
    Ok(answer)
}

/// Delete workspace `id`; its projects stay on disk and in the other workspaces: `{workspace, deleted}`.
///
/// # Errors
/// `default`, no such workspace, the state folder's lock or the file.
pub fn delete_workspace_in(workspaces: &Workspaces, id: &str) -> Result<Value, AppError> {
    workspace(workspaces, id)?;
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
    id: &str,
    from: &ProjectSource,
) -> Result<Value, AppError> {
    Ok(match from {
        ProjectSource::Known { workspace, project } => {
            workspaces.add_known_project(id, workspace, project)?
        }
        ProjectSource::Folder { path } => workspaces.add_folder(id, Path::new(path))?,
    })
}

/// Set up a project in the folder `path` (`atm db init`'s work, named after the folder) and add it to workspace `id`
/// and `default`; a folder with a project already is only added: `{result, project, damaged, set_up}`.
///
/// # Errors
/// As [`add_project_in`] for a folder, and what setting it up refuses.
pub fn set_up_project_in(workspaces: &Workspaces, id: &str, path: &str) -> Result<Value, AppError> {
    Ok(workspaces.set_up_folder(id, Path::new(path))?)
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
    let found = workspace(workspaces, id)?;
    let entry = found
        .find(project)
        .ok_or_else(|| AppError::NotFound(format!("no project {project} in the workspace {id}")))?;
    Ok(found.remove_project(project, &folder(&entry))?)
}

/// Remove from workspace `id` the projects whose folder is gone (`atm workspace prune`): `{removed, damaged}`.
///
/// # Errors
/// No such workspace, the state folder's lock or the file.
pub fn prune_in(workspaces: &Workspaces, id: &str) -> Result<Value, AppError> {
    Ok(workspace(workspaces, id)?.prune()?)
}

/// A new workspace, `atm workspace create` and `edit`'s look in one.
///
/// # Errors
/// As [`create_workspace_in`].
#[tauri::command]
#[specta::specta]
pub async fn create_workspace(
    state: State<'_, AppState>,
    workspace: String,
    look: WorkspaceLook,
) -> Result<Json, AppError> {
    create_workspace_in(&state.workspaces, &workspace, &look).map(Json)
}

/// A workspace's name, icon, color or place (`atm workspace edit` and `move`).
///
/// # Errors
/// As [`edit_workspace_in`].
#[tauri::command]
#[specta::specta]
pub async fn edit_workspace(
    state: State<'_, AppState>,
    workspace: String,
    edit: WorkspaceEdit,
) -> Result<Json, AppError> {
    edit_workspace_in(&state.workspaces, &workspace, &edit).map(Json)
}

/// A workspace deleted (`atm workspace delete`).
///
/// # Errors
/// As [`delete_workspace_in`].
#[tauri::command]
#[specta::specta]
pub async fn delete_workspace(
    state: State<'_, AppState>,
    workspace: String,
) -> Result<Json, AppError> {
    delete_workspace_in(&state.workspaces, &workspace).map(Json)
}

/// A project added to a workspace (`atm workspace add-project`): one atm knows, or a picked folder.
///
/// # Errors
/// As [`add_project_in`].
#[tauri::command]
#[specta::specta]
pub async fn add_workspace_project(
    state: State<'_, AppState>,
    workspace: String,
    from: ProjectSource,
) -> Result<Json, AppError> {
    add_project_in(&state.workspaces, &workspace, &from).map(Json)
}

/// A project set up in a picked folder that has none, then added (`atm db init` there, then `add-project`): only after
/// the page's confirmation, which names the folder.
///
/// # Errors
/// As [`set_up_project_in`].
#[tauri::command]
#[specta::specta]
pub async fn set_up_workspace_project(
    state: State<'_, AppState>,
    workspace: String,
    path: String,
) -> Result<Json, AppError> {
    set_up_project_in(&state.workspaces, &workspace, &path).map(Json)
}

/// A project removed from a workspace (`atm workspace remove-project`).
///
/// # Errors
/// As [`remove_project_in`].
#[tauri::command]
#[specta::specta]
pub async fn remove_workspace_project(
    state: State<'_, AppState>,
    workspace: String,
    project: String,
) -> Result<Json, AppError> {
    remove_project_in(&state.workspaces, &workspace, &project).map(Json)
}

/// The projects whose folder is gone removed from a workspace (`atm workspace prune`).
///
/// # Errors
/// As [`prune_in`].
#[tauri::command]
#[specta::specta]
pub async fn prune_workspace(
    state: State<'_, AppState>,
    workspace: String,
) -> Result<Json, AppError> {
    prune_in(&state.workspaces, &workspace).map(Json)
}
