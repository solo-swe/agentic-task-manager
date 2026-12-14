//! Remote projects (docs/remote-access-design.md §5, ATM-1035): the page's request for a route of a project on another
//! machine, sent to `atm service` there through the machine's connection (atm-lib's, opened on first use and kept for
//! the app's life), and that connection's state, told to the page per machine as it changes.

use atm_common::MachineId;
use atm_lib::remote::{LinkState, RemoteReply, RemoteRequest};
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

#[cfg(test)]
mod tests;
