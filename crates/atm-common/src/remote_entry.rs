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

    /// Project `project` of the machine's workspace `workspace` just before its project `before`, or after that
    /// workspace's last entry without one (ATM-1092): the sidebar moves a remote project only among its machine
    /// workspace's, the group the page shows it in. Whether it moved.
    ///
    /// # Errors
    /// `Invalid` for `before` the project itself; `NotFound` for either not listed as one project of that workspace
    /// (all of a workspace's has no place of its own to move).
    pub fn move_project(
        &mut self,
        workspace: &WorkspaceId,
        project: &ProjectId,
        before: Option<&ProjectId>,
    ) -> crate::Result<bool> {
        if before == Some(project) {
            return Err(crate::Error::Invalid(format!(
                "{project} can't move before itself"
            )));
        }
        let place = |id: &ProjectId| {
            self.projects
                .iter()
                .position(|e| e.is_project_of(workspace, id))
        };
        let unknown = |id: &ProjectId| {
            crate::Error::NotFound(format!(
                "no project {id} of {workspace} on {} here",
                self.machine
            ))
        };
        let from = place(project).ok_or_else(|| unknown(project))?;
        if let Some(before) = before
            && place(before).is_none()
        {
            return Err(unknown(before));
        }
        let entry = self.projects.remove(from);
        let to = match before {
            Some(before) => self
                .projects
                .iter()
                .position(|e| e.is_project_of(workspace, before)),
            None => self
                .projects
                .iter()
                .rposition(|e| e.workspace() == *workspace)
                .map(|last| last + 1),
        }
        .unwrap_or(self.projects.len());
        self.projects.insert(to, entry);
        Ok(to != from)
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

/// How a person names an entry of a machine's workspace (ATM-1107): a project by its ID there, as the sidebar and the
/// CLI show it, or all of the workspace's. An entry is stored by its folder, which the machine may move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteEntryKey<'a> {
    Project(&'a ProjectId),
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

    /// Whether it is the entry `key` names in the machine's workspace `workspace` (ATM-1107).
    #[must_use]
    pub fn has_key(&self, workspace: &WorkspaceId, key: RemoteEntryKey<'_>) -> bool {
        match key {
            RemoteEntryKey::Project(id) => self.is_project_of(workspace, id),
            RemoteEntryKey::All => {
                self.workspace() == *workspace && self.kind() == Some(RemoteEntryKind::All)
            }
        }
    }

    /// Whether it lists the one project `id` of the machine's workspace `workspace`.
    fn is_project_of(&self, workspace: &WorkspaceId, id: &ProjectId) -> bool {
        self.workspace() == *workspace
            && self.id.as_ref() == Some(id)
            && matches!(self.kind(), Some(RemoteEntryKind::Project { .. }))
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
