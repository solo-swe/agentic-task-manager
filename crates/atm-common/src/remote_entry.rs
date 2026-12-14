//! A workspace's remote projects (docs/remote-projects-design.md §2.2): under the workspace file's `machines`, one group
//! per machine, in the order the sidebar shows them, each listing that machine's projects the workspace shows: one
//! project, or all of one of the machine's own workspaces.
//!
//! They are a key of their own, not entries of `projects`, so an older atm (0.49 and before) leaves them as they are:
//! it keeps a key it doesn't know, where an entry of `projects` without a folder would make it set the file aside, and
//! one whose folder is on another machine would be pruned as missing.

use serde::{Deserialize, Serialize};

use crate::json_record::{Layout, json_record, lenient, lenient_elements};
use crate::machine::MachineId;
use crate::{Instant, ProjectId, WorkspaceId};

/// One machine's projects in a workspace. Read only with a `machine` that is a machine's ID.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct MachineGroup {
    machine: MachineId,
    /// In the order they were added; those this atm can't use are left out, and kept in the file until the list
    /// changes.
    #[serde(default, deserialize_with = "lenient_elements")]
    projects: Vec<RemoteEntry>,
    #[serde(skip)]
    layout: Layout,
}

json_record!(MachineGroup, Serialize);

impl MachineGroup {
    /// The group of `machine`, listing `entry`.
    #[must_use]
    pub fn new(machine: MachineId, entry: RemoteEntry) -> Self {
        Self {
            machine,
            projects: vec![entry],
            layout: Layout::default(),
        }
    }

    #[must_use]
    pub fn machine(&self) -> &MachineId {
        &self.machine
    }

    /// Its entries, in the order they were added.
    #[must_use]
    pub fn entries(&self) -> &[RemoteEntry] {
        &self.projects
    }

    /// `entry` is its newest, unless it lists the same already ([`RemoteEntry::lists_same`]): whether it was added.
    pub fn add(&mut self, entry: RemoteEntry) -> bool {
        if self.projects.iter().any(|e| e.lists_same(&entry)) {
            return false;
        }
        self.projects.push(entry);
        true
    }

    /// The entries `leaving` picks leave it, in their order; the others stay in theirs.
    pub fn take(&mut self, leaving: impl Fn(&RemoteEntry) -> bool) -> Vec<RemoteEntry> {
        let (gone, kept) = std::mem::take(&mut self.projects)
            .into_iter()
            .partition(|e| leaving(e));
        self.projects = kept;
        gone
    }
}

/// What a remote entry lists, when this atm can use it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteEntryKind<'a> {
    /// One project, by its folder on the machine.
    Project { path: &'a str },
    /// Every project of the machine's workspace: whatever it lists, now and later.
    All,
}

/// One entry of a machine's group: a project, keyed by its folder there (`path`), with the `id` and `name` the machine
/// answered, or all of a workspace's (`all: true`). Either is in one of the machine's own workspaces (`workspace`,
/// `default` when the file gives none), whose routes its requests go to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct RemoteEntry {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    workspace: Option<WorkspaceId>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    all: Option<bool>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    id: Option<ProjectId>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    name: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    path: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    added_at: Option<Instant>,
    #[serde(skip)]
    layout: Layout,
}

json_record!(RemoteEntry, Serialize);

impl RemoteEntry {
    /// The project in the folder `path` of the machine's `workspace`, known there by `id` and called `name`, added `at`.
    #[must_use]
    pub fn project(
        workspace: WorkspaceId,
        id: ProjectId,
        name: &str,
        path: &str,
        at: Instant,
    ) -> Self {
        Self {
            workspace: Some(workspace),
            all: None,
            id: Some(id),
            name: Some(name.to_string()),
            path: Some(path.to_string()),
            added_at: Some(at),
            layout: Layout::default(),
        }
    }

    /// Every project of the machine's `workspace`, added `at`.
    #[must_use]
    pub fn all(workspace: WorkspaceId, at: Instant) -> Self {
        Self {
            workspace: Some(workspace),
            all: Some(true),
            id: None,
            name: None,
            path: None,
            added_at: Some(at),
            layout: Layout::default(),
        }
    }

    /// What it lists: none when it is neither all of a workspace nor a project with a folder (a newer atm's kind, or a
    /// damaged entry), which the workspace then doesn't show.
    #[must_use]
    pub fn kind(&self) -> Option<RemoteEntryKind<'_>> {
        match (self.all, self.path.as_deref()) {
            (Some(true), _) => Some(RemoteEntryKind::All),
            (_, Some(path)) => Some(RemoteEntryKind::Project { path }),
            _ => None,
        }
    }

    /// The machine's workspace it is in: `default` when the file gives none.
    #[must_use]
    pub fn workspace(&self) -> WorkspaceId {
        self.workspace
            .clone()
            .unwrap_or_else(WorkspaceId::default_workspace)
    }

    /// The project's ID on the machine, as it last answered; none for all of a workspace's.
    #[must_use]
    pub fn id(&self) -> Option<&ProjectId> {
        self.id.as_ref()
    }

    /// The project's name, as the machine last answered; none for all of a workspace's.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    #[must_use]
    pub fn added_at(&self) -> Option<Instant> {
        self.added_at
    }

    /// The project is known by `id` and called `name` on the machine now.
    pub fn refresh(&mut self, id: &ProjectId, name: &str) {
        self.id = Some(id.clone());
        self.name = Some(name.to_string());
    }

    /// Whether `other` lists the same: all of the same workspace, or the project in the same folder of it. Two entries
    /// this atm can't use are never the same.
    #[must_use]
    pub fn lists_same(&self, other: &Self) -> bool {
        self.workspace() == other.workspace()
            && self.kind().is_some()
            && self.kind() == other.kind()
    }
}

#[cfg(test)]
mod tests;
