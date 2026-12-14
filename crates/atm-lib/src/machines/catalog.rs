//! What a machine's `atm service` answers about itself, read as the picker of its projects needs it
//! (docs/remote-access-design.md §5.3, flows 1 and 2): whether it answers as atm, its workspaces, and each one's
//! projects. Its answers are data from another machine: read leniently, anything not as expected left out.

use atm_common::{MachineGroup, MachineId, ProjectId, RemoteEntryKind, WorkspaceId};
use serde::Serialize;
use serde_json::Value;

use crate::remote::RemoteReply;

/// One of a machine's own workspaces, with its projects, as the picker shows them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MachineWorkspace {
    pub id: WorkspaceId,
    /// The name it shows there, when it has one
    pub name: Option<String>,
    /// The laptop's workspace lists all of its projects already
    pub all_listed: bool,
    pub projects: Vec<MachineProject>,
}

/// One project of a machine's workspace, as that machine lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MachineProject {
    pub id: ProjectId,
    pub name: String,
    /// Its task key there, when it has one
    pub key: Option<String>,
    /// Its folder there, which a remote entry is kept by
    pub path: String,
    /// Its folder or task file is gone there
    pub missing: bool,
    /// The laptop's workspace lists it already: by itself, or with all of its workspace's
    pub listed: bool,
}

/// The version of atm that answered `reply` to whoami: none unless it is a 200 from atm (`atm: true`); `Some("")`
/// for an atm that doesn't say its version.
#[must_use]
pub fn atm_version(reply: &RemoteReply) -> Option<String> {
    if reply.status != 200 {
        return None;
    }
    let body: Value = serde_json::from_slice(&reply.body).ok()?;
    if body.get("atm") != Some(&Value::Bool(true)) {
        return None;
    }
    Some(body["version"].as_str().unwrap_or_default().to_string())
}

/// A machine's workspaces from its `api/v2/workspaces` answer `body`, in its order: their IDs and names; one without a
/// usable ID left out.
#[must_use]
pub fn workspaces_of(body: &[u8]) -> Vec<(WorkspaceId, Option<String>)> {
    let Ok(body) = serde_json::from_slice::<Value>(body) else {
        return Vec::new();
    };
    listed(&body, "workspaces")
        .filter_map(|w| {
            let id = WorkspaceId::parse(w["id"].as_str()?).ok()?;
            Some((id, text(&w["name"])))
        })
        .collect()
}

/// The projects of a machine's workspace from its projects answer `body`, in its order, each marked when `groups` (the
/// laptop's workspace's) list it on `machine` in `workspace`; one without a usable ID or folder left out. Whether all
/// of that workspace's are listed is [`all_listed`]'s.
#[must_use]
pub fn projects_of(
    body: &[u8],
    groups: &[MachineGroup],
    machine: &MachineId,
    workspace: &WorkspaceId,
) -> Vec<MachineProject> {
    let Ok(body) = serde_json::from_slice::<Value>(body) else {
        return Vec::new();
    };
    let all = all_listed(groups, machine, workspace);
    listed(&body, "projects")
        .filter_map(|p| {
            let id = ProjectId::parse(p["id"].as_str()?).ok()?;
            let path = text(&p["path"])?;
            let listed = all || lists(groups, machine, workspace, &path);
            Some(MachineProject {
                name: text(&p["name"]).unwrap_or_else(|| id.to_string()),
                key: text(&p["summary"]["key"]),
                missing: p["missing"] == Value::Bool(true),
                id,
                path,
                listed,
            })
        })
        .collect()
}

/// Whether `groups` list all of `machine`'s `workspace`.
#[must_use]
pub fn all_listed(groups: &[MachineGroup], machine: &MachineId, workspace: &WorkspaceId) -> bool {
    entries(groups, machine, workspace).any(|kind| kind == RemoteEntryKind::All)
}

fn lists(
    groups: &[MachineGroup],
    machine: &MachineId,
    workspace: &WorkspaceId,
    path: &str,
) -> bool {
    entries(groups, machine, workspace).any(|kind| kind == RemoteEntryKind::Project { path })
}

/// What `groups` list of `machine`'s `workspace`.
fn entries<'a>(
    groups: &'a [MachineGroup],
    machine: &'a MachineId,
    workspace: &'a WorkspaceId,
) -> impl Iterator<Item = RemoteEntryKind<'a>> {
    groups
        .iter()
        .filter(move |g| g.machine() == machine)
        .flat_map(MachineGroup::entries)
        .filter(move |e| e.workspace() == *workspace)
        .filter_map(atm_common::RemoteEntry::kind)
}

/// The list `key` of `body`: nothing when it isn't one.
fn listed<'a>(body: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    body[key].as_array().into_iter().flatten()
}

/// A string that isn't empty.
fn text(value: &Value) -> Option<String> {
    value.as_str().filter(|s| !s.is_empty()).map(str::to_string)
}

#[cfg(test)]
mod tests;
