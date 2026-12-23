//! What a machine's `atm service` answers about itself, read as the picker of its projects needs it
//! (docs/remote-access-design.md §5.3, flows 1 and 2): whether it answers as atm, its workspaces, and each one's
//! projects. Its answers are data from another machine: read leniently, anything not as expected left out.

use atm_common::{MachineGroup, MachineId, ProjectId, RemoteEntryKind, WorkspaceId};
use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer, Serialize};

use crate::remote::RemoteReply;

/// A value of another machine's answer, as `T`: none when it is missing or isn't one (a malformed value reads as
/// missing).
#[derive(Debug)]
struct AnswerValue<T>(Option<T>);

impl<T> Default for AnswerValue<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for AnswerValue<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Given<T> {
            Read(T),
            Other(IgnoredAny),
        }
        Ok(Self(match Given::<T>::deserialize(deserializer)? {
            Given::Read(value) => Some(value),
            Given::Other(_) => None,
        }))
    }
}

impl AnswerValue<String> {
    /// The text, when it isn't empty.
    fn text(self) -> Option<String> {
        self.0.filter(|s| !s.is_empty())
    }
}

/// `body` read as the answer `T`: none when it isn't JSON or isn't one.
fn answer<'a, T: Deserialize<'a>>(body: &'a [u8]) -> Option<T> {
    serde_json::from_slice::<AnswerValue<T>>(body).ok()?.0
}

/// whoami's answer.
#[derive(Deserialize)]
struct WhoamiAnswer {
    #[serde(default)]
    atm: AnswerValue<bool>,
    #[serde(default)]
    version: AnswerValue<String>,
}

/// `api/v2/workspaces`' answer.
#[derive(Deserialize)]
struct WorkspacesAnswer {
    #[serde(default)]
    workspaces: AnswerValue<Vec<AnswerValue<WorkspaceAnswer>>>,
}

/// A workspace of [`WorkspacesAnswer`].
#[derive(Deserialize)]
struct WorkspaceAnswer {
    #[serde(default)]
    id: AnswerValue<String>,
    #[serde(default)]
    name: AnswerValue<String>,
}

/// A workspace's projects answer.
#[derive(Deserialize)]
struct ProjectsAnswer {
    #[serde(default)]
    projects: AnswerValue<Vec<AnswerValue<ProjectAnswer>>>,
}

/// A project of [`ProjectsAnswer`].
#[derive(Deserialize)]
struct ProjectAnswer {
    #[serde(default)]
    id: AnswerValue<String>,
    #[serde(default)]
    name: AnswerValue<String>,
    #[serde(default)]
    path: AnswerValue<String>,
    #[serde(default)]
    missing: AnswerValue<bool>,
    #[serde(default)]
    summary: AnswerValue<ProjectSummaryAnswer>,
}

/// A project's summary in [`ProjectAnswer`]: only its task key is read.
#[derive(Deserialize)]
struct ProjectSummaryAnswer {
    #[serde(default)]
    key: AnswerValue<String>,
}

/// The items of `list` that are what they should be.
fn items<T>(list: AnswerValue<Vec<AnswerValue<T>>>) -> impl Iterator<Item = T> {
    list.0.into_iter().flatten().filter_map(|item| item.0)
}

/// One of a machine's own workspaces, with its projects, as the picker shows them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct MachineWorkspace {
    pub id: WorkspaceId,
    /// The name it shows there, when it has one
    pub name: Option<String>,
    /// The laptop's workspace lists all of its projects already
    pub all_listed: bool,
    pub projects: Vec<MachineProject>,
}

/// One project of a machine's workspace, as that machine lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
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
    let body: WhoamiAnswer = answer(&reply.body)?;
    if body.atm.0 != Some(true) {
        return None;
    }
    Some(body.version.0.unwrap_or_default())
}

/// A machine's workspaces from its `api/v2/workspaces` answer `body`, in its order: their IDs and names; one without a
/// usable ID left out.
#[must_use]
pub fn workspaces_of(body: &[u8]) -> Vec<(WorkspaceId, Option<String>)> {
    let Some(body) = answer::<WorkspacesAnswer>(body) else {
        return Vec::new();
    };
    items(body.workspaces)
        .filter_map(|w| {
            let id = WorkspaceId::parse(&w.id.0?).ok()?;
            Some((id, w.name.text()))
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
    let Some(body) = answer::<ProjectsAnswer>(body) else {
        return Vec::new();
    };
    let all = all_listed(groups, machine, workspace);
    items(body.projects)
        .filter_map(|p| {
            let id = ProjectId::parse(&p.id.0?).ok()?;
            let path = p.path.text()?;
            let listed = all || lists(groups, machine, workspace, &path);
            Some(MachineProject {
                name: p.name.text().unwrap_or_else(|| id.to_string()),
                key: p.summary.0.and_then(|s| s.key.text()),
                missing: p.missing.0 == Some(true),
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

#[cfg(test)]
mod tests;
