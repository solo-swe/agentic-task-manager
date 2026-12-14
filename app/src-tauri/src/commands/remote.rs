//! Remote projects (docs/remote-access-design.md §5, ATM-1035): the page's request for a route of a project on another
//! machine, sent to `atm service` there through the machine's connection (atm-lib's, opened on first use and kept for
//! the app's life), that connection's state, told to the page per machine as it changes, and each change to a remote
//! project or workspace, pushed by `atm service` there (ATM-1048).

use std::sync::Arc;

use atm_common::{MachineId, ProjectId, WorkspaceId};
use atm_lib::remote::{LinkState, RemoteReply, RemoteRequest, RemoteWatch};
use serde::{Deserialize, Serialize};
use serde_json::json;
use specta::Type;
use tauri::ipc::Channel;
use tauri::{Runtime, State, WebviewWindow};

use super::state::{AppError, AppState, Json};

/// A route's request as the page makes it: what its `fetch` would send `atm service` there, the path from the server's
/// root (`api/v1/…`, its query included).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Type)]
pub struct PageRequest {
    /// `GET`, `HEAD`, `POST`, `PUT`, `PATCH` or `DELETE`.
    pub method: String,
    pub path: String,
    /// Its headers (`If-None-Match`, `Content-Type`, …), in order; atm there fills in who asks and from where.
    #[serde(default)]
    pub headers: Vec<(String, String)>,
    #[serde(default)]
    pub body: Vec<u8>,
}

impl From<PageRequest> for RemoteRequest {
    fn from(request: PageRequest) -> Self {
        Self {
            method: request.method,
            path: request.path,
            headers: request.headers,
            body: request.body,
        }
    }
}

/// `atm service`'s answer there, as the page's `fetch` would get it: a refusal's status too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct PageResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl From<RemoteReply> for PageResponse {
    fn from(reply: RemoteReply) -> Self {
        Self {
            status: reply.status,
            headers: reply.headers,
            body: reply.body,
        }
    }
}

/// What a machine's channel says: its connection's state (`{"kind": "connected"}`, `{"kind": "reconnecting",
/// "retry_in": 30, "why": …}`, …: docs/remote-projects-design.md §5.2), and the words the page shows for it (none
/// once connected).
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
pub struct MachineNotice {
    pub machine: MachineId,
    pub state: Json,
    pub words: Option<String>,
}

impl MachineNotice {
    /// The notice of `machine`'s connection in `state`, its words naming the machine as the user does (`name`).
    #[must_use]
    pub fn of(machine: &MachineId, name: &str, state: &LinkState) -> Self {
        Self {
            machine: machine.clone(),
            state: Json(json!(state)),
            words: state.words(name),
        }
    }
}

/// Send `request` to `atm service` on `machine`, through its connection: its answer, whatever its status.
///
/// # Errors
/// No such machine (`NotFound`); a request that can't be carried (`Invalid`, `TooLarge`); a machine this atm can't
/// reach, or its connection's failure, in the words of what the user can do (`Refused`, `Failed`: *atm isn't running on
/// build-box: run atm service start there*).
#[tauri::command]
#[specta::specta]
pub async fn remote_request(
    state: State<'_, AppState>,
    machine: MachineId,
    request: PageRequest,
) -> Result<PageResponse, AppError> {
    let machines = state.workspaces.runtime().machines();
    Ok(machines.request(&machine, request.into()).await?.into())
}

/// Be told on `channel` the state of `machine`'s connection now and at each change (its connection opened if it
/// isn't yet). The subscription's ID, for `unsubscribe`; it also ends when the window closes or reloads.
///
/// # Errors
/// No such machine (`NotFound`); one this atm can't reach (`Refused`).
#[tauri::command]
#[specta::specta]
pub async fn subscribe_machine<R: Runtime>(
    window: WebviewWindow<R>,
    state: State<'_, AppState>,
    machine: MachineId,
    channel: Channel<MachineNotice>,
) -> Result<u32, AppError> {
    let machines = state.workspaces.runtime().machines();
    let name = machines.get(&machine)?.name().to_string();
    let id = machine.clone();
    let subscription = machines.watch_link(&machine, move |link| {
        let _ = channel.send(MachineNotice::of(&id, &name, &link));
    })?;
    Ok(state.keep(window.label(), subscription))
}

/// Connect to `machine` again now (a remote page's *Retry now*, ATM-1039): a new connection, which starts at once. The
/// page subscribes again to its state and changes, as they were the old connection's.
///
/// # Errors
/// No such machine (`NotFound`); one this atm can't reach (`Refused`).
#[tauri::command]
#[specta::specta]
pub async fn retry_machine(state: State<'_, AppState>, machine: MachineId) -> Result<(), AppError> {
    Ok(state.workspaces.runtime().machines().retry(&machine)?)
}

/// What a page shows of a machine's, to be told of each change to (ATM-1048): one of its workspaces, a project in one,
/// or that project's working copy (a live review's), by their IDs there.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PageWatch {
    Workspace {
        workspace: WorkspaceId,
    },
    Project {
        workspace: WorkspaceId,
        project: ProjectId,
    },
    WorkingCopy {
        workspace: WorkspaceId,
        project: ProjectId,
    },
}

impl From<PageWatch> for RemoteWatch {
    fn from(watch: PageWatch) -> Self {
        match watch {
            PageWatch::Workspace { workspace } => Self::Workspace(workspace),
            PageWatch::Project { workspace, project } => Self::Project(workspace, project),
            PageWatch::WorkingCopy { workspace, project } => Self::WorkingCopy(workspace, project),
        }
    }
}

/// What a remote subscription's channel says: what it watches on `machine` changed, or may have while its connection
/// was lost (atm there opened it again), so the page reads it again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct RemoteChangeNotice {
    pub machine: MachineId,
    /// The workspace there the subscription watches.
    pub workspace: WorkspaceId,
    /// The project there, for a project's or its working copy's subscription.
    pub project: Option<ProjectId>,
}

impl RemoteChangeNotice {
    /// The notice of a change to what `watch` names on `machine`.
    #[must_use]
    pub fn of(machine: &MachineId, watch: &RemoteWatch) -> Self {
        let (workspace, project) = match watch {
            RemoteWatch::Workspace(w) => (w.clone(), None),
            RemoteWatch::Project(w, p) | RemoteWatch::WorkingCopy(w, p) => {
                (w.clone(), Some(p.clone()))
            }
        };
        Self {
            machine: machine.clone(),
            workspace,
            project,
        }
    }
}

/// Be told on `channel` of each change to what `watch` names on `machine`, pushed by `atm service` there, and once
/// after each reconnect (its connection opened if it isn't yet), instead of polling. The subscription's ID, for
/// `unsubscribe`; it also ends when the window closes or reloads.
///
/// # Errors
/// No such machine (`NotFound`); one this atm can't reach (`Refused`), or a connection that can't open one.
#[tauri::command]
#[specta::specta]
pub async fn subscribe_remote<R: Runtime>(
    window: WebviewWindow<R>,
    state: State<'_, AppState>,
    machine: MachineId,
    watch: PageWatch,
    channel: Channel<RemoteChangeNotice>,
) -> Result<u32, AppError> {
    let watch = RemoteWatch::from(watch);
    let message = RemoteChangeNotice::of(&machine, &watch);
    let machines = state.workspaces.runtime().machines();
    let subscription = machines.subscribe(
        &machine,
        &watch,
        Arc::new(move || {
            let _ = channel.send(message.clone());
        }),
    )?;
    Ok(state.keep(window.label(), subscription))
}

#[cfg(test)]
mod tests;
