//! The machines' commands (docs/remote-projects-design.md §7, docs/remote-access-design.md §5.3 flows 1 to 3,
//! ATM-1036): the user's machines listed, one added once atm answers there (its host key confirmed first when it is
//! new), renamed and removed; a machine's workspaces and their projects read through its connection; and some of them
//! added to a workspace here, which changes nothing on the machine. Each is an atm-lib call made as the user, on their
//! action in the page.

use std::num::NonZeroU16;

use atm_common::{MachineHost, MachineId, MachineUser, ProjectId, WorkspaceId};
use atm_lib::machines::{ChosenProject, MachineAddress, RemoteChoice};
use atm_lib::remote::LinkState;
use serde::{Deserialize, Serialize};
use serde_json::json;
use specta::Type;
use tauri::State;
use tauri::ipc::Channel;

use super::state::{AppError, AppState, Json};

/// A machine as the user typed it in the *Add a machine* dialog: its host, and a user and a port only when given.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub struct MachineForm {
    pub host: String,
    #[serde(default)]
    pub user: Option<String>,
    #[serde(default)]
    pub port: Option<u16>,
    /// What the user calls it; its ID without one.
    #[serde(default)]
    pub name: Option<String>,
}

impl MachineForm {
    /// What reaches the machine, each part checked as atm checks it (never a shell's, never an `ssh` option).
    ///
    /// # Errors
    /// `Invalid`: a host or user that isn't one, port 0.
    pub fn address(&self) -> Result<MachineAddress, AppError> {
        let port = match self.port {
            Some(port) => Some(
                NonZeroU16::new(port)
                    .ok_or_else(|| AppError::Invalid("port 0 isn't a port".into()))?,
            ),
            None => None,
        };
        Ok(MachineAddress {
            host: MachineHost::parse(&self.host)?,
            user: self.user.as_deref().map(MachineUser::parse).transpose()?,
            port,
        })
    }
}

/// What the page is told of the connection while a machine is being added: its state (`{"kind": "installing", …}`)
/// and the words the dialog shows for it, naming the machine as the user typed it.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
pub struct ConnectionNotice {
    pub state: Json,
    pub words: Option<String>,
}

/// One of a machine's projects the user chose in the picker, as `machine_projects` listed it.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub struct PickedProject {
    pub id: ProjectId,
    pub name: String,
    /// Its folder on the machine.
    pub path: String,
}

/// The machines, in the order they were added, and the workspaces that list projects on them (ATM-1042):
/// `{machines: [{id, name, host, user?, port?, route, added_at}], uses: [{workspace, entries: [{machine,
/// machine_name, workspace, all, id?, name?}]}]}`.
///
/// # Errors
/// None: a `Result` only as Tauri's async commands borrowing the app's state return one.
#[tauri::command]
#[specta::specta]
pub async fn list_machines(state: State<'_, AppState>) -> Result<Json, AppError> {
    let runtime = state.workspaces.runtime();
    let machines = runtime.machines();
    Ok(Json(
        json!({ "machines": machines.list(), "uses": machines.uses() }),
    ))
}

/// What the *Add a machine* dialog suggests for its host (ATM-1037): `{suggestions: [{host, source}]}`, the `Host`
/// aliases of `~/.ssh/config` not yet a machine's; none when there is no such file.
///
/// # Errors
/// None: a `Result` only as Tauri's async commands borrowing the app's state return one.
#[tauri::command]
#[specta::specta]
pub async fn machine_suggestions(state: State<'_, AppState>) -> Result<Json, AppError> {
    let suggestions = state.workspaces.runtime().machines().suggestions();
    Ok(Json(json!({ "suggestions": suggestions })))
}

/// Add the machine in `form` once atm answers there (flow 1), telling `channel` the connection's states meanwhile:
/// `{outcome: "added", machine, version}`, or `{outcome: "host_key_unknown", fingerprint}`, which keeps nothing until
/// the user confirms that fingerprint and it is added again with it as `fingerprint`.
///
/// # Errors
/// `Invalid`: a host, user, port or name that isn't one, a fingerprint no connection waits on; `Refused`: a machine
/// this atm can't reach; `Failed`: the connection's failure in words (atm not running there, authentication failed, a
/// changed host key), or something other than atm answering. None keeps anything.
#[tauri::command]
#[specta::specta]
pub async fn add_machine(
    state: State<'_, AppState>,
    form: MachineForm,
    fingerprint: Option<String>,
    channel: Channel<ConnectionNotice>,
) -> Result<Json, AppError> {
    let address = form.address()?;
    let called = form.name.clone().unwrap_or_else(|| form.host.clone());
    let tell = move |link: LinkState| {
        let _ = channel.send(ConnectionNotice {
            state: Json(json!(link)),
            words: link.words(&called),
        });
    };
    let runtime = state.workspaces.runtime();
    let added = runtime
        .machines()
        .add(&address, form.name.as_deref(), fingerprint.as_deref(), tell)
        .await?;
    Ok(Json(json!(added)))
}

/// The machine `machine` called `name` now: the machine.
///
/// # Errors
/// `NotFound`; `Invalid`: a name that isn't one.
#[tauri::command]
#[specta::specta]
pub async fn rename_machine(
    state: State<'_, AppState>,
    machine: MachineId,
    name: String,
) -> Result<Json, AppError> {
    let renamed = state
        .workspaces
        .runtime()
        .machines()
        .rename(&machine, &name)?;
    Ok(Json(json!(renamed)))
}

/// The machine `machine` removed, first from every workspace here: `{machine, workspaces}`, the workspaces that listed
/// projects on it. Nothing on the machine changes.
///
/// # Errors
/// `NotFound` (nothing changed).
#[tauri::command]
#[specta::specta]
pub async fn remove_machine(
    state: State<'_, AppState>,
    machine: MachineId,
) -> Result<Json, AppError> {
    let removed = state.workspaces.runtime().machines().remove(&machine)?;
    Ok(Json(
        json!({ "machine": removed.machine, "workspaces": removed.workspaces }),
    ))
}

/// The workspaces of atm on `machine`, each with its projects, those `workspace` here lists marked (flow 2):
/// `{workspaces: [{id, name, all_listed, projects: [{id, name, key, path, missing, listed}]}]}`.
///
/// # Errors
/// `NotFound`: a machine or a workspace that isn't there; the connection's failure in words; `Failed` when the machine
/// answers a read with an error.
#[tauri::command]
#[specta::specta]
pub async fn machine_projects(
    state: State<'_, AppState>,
    machine: MachineId,
    workspace: WorkspaceId,
) -> Result<Json, AppError> {
    let runtime = state.workspaces.runtime();
    let workspaces = runtime.machines().catalog(&machine, &workspace).await?;
    Ok(Json(json!({ "workspaces": workspaces })))
}

/// `workspace` here lists `projects` of the machine's workspace `server_workspace` on `machine`, or all of that
/// workspace's when `projects` is none (flow 3): `{added}`, how many it didn't list before. Nothing on the machine
/// changes.
///
/// # Errors
/// `NotFound`: a machine or a workspace that isn't there; `Invalid`: no project, or one without a folder (nothing is
/// written).
#[tauri::command]
#[specta::specta]
pub async fn add_remote_projects(
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    machine: MachineId,
    server_workspace: WorkspaceId,
    projects: Option<Vec<PickedProject>>,
) -> Result<Json, AppError> {
    let choice = match projects {
        None => RemoteChoice::All,
        Some(projects) => RemoteChoice::Projects(
            projects
                .into_iter()
                .map(|p| ChosenProject {
                    id: p.id,
                    name: p.name,
                    path: p.path,
                })
                .collect(),
        ),
    };
    let added = state.workspaces.runtime().machines().add_projects(
        &workspace,
        &machine,
        &server_workspace,
        &choice,
    )?;
    Ok(Json(json!({ "added": added })))
}

#[cfg(test)]
mod tests;
