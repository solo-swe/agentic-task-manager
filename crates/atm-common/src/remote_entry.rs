//! A workspace's remote projects (docs/remote-projects-design.md §2.2): under the workspace file's `machines`, one group
//! per machine, in the order the sidebar shows them, each listing that machine's projects the workspace shows: one
//! project, or all of one of the machine's own workspaces.
//!
//! They are a list of their own, not entries of `projects`, so a project's folder on another machine is never pruned as
//! missing here. In a workspace's config, a group is an entry of `workspace.machines` (its value the machine's ID), its
//! entries a list of its own:
//!
//! ```text
//! workspace.machines.0 = laptop
//! workspace.machines.0.projects.0 = p1
//! workspace.machines.0.projects.0.workspace = default
//! workspace.machines.0.projects.0.name = Website
//! workspace.machines.0.projects.0.path = /home/me/website
//! workspace.machines.0.projects.0.added_at = 2026-12-09T10:00:00Z
//! workspace.machines.0.projects.1.workspace = work
//! workspace.machines.0.projects.1.all = true
//! ```
//!
//! What a group or an entry doesn't read (a newer atm's keys, a value that isn't what it should be) is kept as its text
//! and written back as it was.

use serde::Deserialize;

use crate::json_record::{lenient, lenient_elements};
use crate::machine::MachineId;
use crate::{ConfigEntry, ConfigValues, Instant, ProjectId, WorkspaceId};

/// A group's list of entries, under it.
const PROJECTS: &str = "projects";

/// One machine's projects in a workspace. Read only with a `machine` that is a machine's ID; read from a workspace's
/// file written before the state folder was config only to move it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct MachineGroup {
    machine: MachineId,
    /// In the order they were added, those this atm can't use among them
    #[serde(default, deserialize_with = "lenient_elements")]
    projects: Vec<RemoteEntry>,
    /// Its keys besides its entries, as the file has them
    #[serde(skip)]
    unread: ConfigValues,
}

impl MachineGroup {
    /// The group of `machine`, listing `entry`.
    #[must_use]
    pub fn new(machine: MachineId, entry: RemoteEntry) -> Self {
        Self {
            machine,
            projects: vec![entry],
            unread: ConfigValues::default(),
        }
    }

    /// The group a workspace's list entry `entry` is: none without a machine's ID.
    #[must_use]
    pub fn from_config(entry: &ConfigEntry) -> Option<Self> {
        let machine = MachineId::parse(entry.value.as_deref()?).ok()?;
        let mut unread = entry.keys.clone();
        unread.clear(PROJECTS);
        Some(Self {
            machine,
            projects: entry
                .keys
                .list(PROJECTS)
                .iter()
                .map(RemoteEntry::from_config)
                .collect(),
            unread,
        })
    }

    /// Its entry in a workspace's list of machines.
    #[must_use]
    pub fn to_config(&self) -> ConfigEntry {
        let mut keys = self.unread.clone();
        let entries: Vec<ConfigEntry> = self.projects.iter().map(RemoteEntry::to_config).collect();
        let _ = keys.set_list(PROJECTS, &entries);
        ConfigEntry {
            value: Some(self.machine.to_string()),
            keys,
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
#[derive(Debug, Clone, PartialEq, Deserialize)]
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
    /// What it doesn't read of its entry, as the file has it: its ID's text when that isn't one, the keys it doesn't
    /// know or couldn't read
    #[serde(skip)]
    unread: ConfigEntry,
}

/// A remote entry's keys.
const WORKSPACE: &str = "workspace";
const ALL: &str = "all";
const NAME: &str = "name";
const PATH: &str = "path";
const ADDED_AT: &str = "added_at";

impl RemoteEntry {
    /// The entry a group's list entry `entry` is (its value the project's ID): one this atm can't use too, which the
    /// workspace keeps and doesn't show ([`Self::kind`]).
    #[must_use]
    pub fn from_config(entry: &ConfigEntry) -> Self {
        let keys = &entry.keys;
        let id = entry
            .value
            .as_deref()
            .and_then(|v| ProjectId::parse(v).ok());
        let workspace = keys.get(WORKSPACE).and_then(|v| WorkspaceId::parse(v).ok());
        let all = keys.get(ALL).and_then(|v| v.parse::<bool>().ok());
        let added_at = keys.get(ADDED_AT).and_then(Instant::parse);
        let mut unread = ConfigValues::default();
        for key in keys.keys() {
            let read = match key {
                NAME | PATH => true,
                WORKSPACE => workspace.is_some(),
                ALL => all.is_some(),
                ADDED_AT => added_at.is_some(),
                _ => false,
            };
            if !read && let Some(value) = keys.get(key) {
                let _ = unread.set(key, value);
            }
        }
        Self {
            workspace,
            all,
            id: id.clone(),
            name: keys.get(NAME).map(String::from),
            path: keys.get(PATH).map(String::from),
            added_at,
            unread: ConfigEntry {
                value: entry.value.clone().filter(|_| id.is_none()),
                keys: unread,
            },
        }
    }

    /// What of its entry it read as absent because it isn't what it should be, by name and as the file has it: its ID
    /// (named `id`) and the keys it reads. Never a key this atm doesn't know. What `atm db doctor` names.
    #[must_use]
    pub fn malformed(&self) -> Vec<(&'static str, String)> {
        let id = self.unread.value.clone().map(|text| ("id", text));
        let keys = [WORKSPACE, ALL, NAME, PATH, ADDED_AT]
            .into_iter()
            .filter_map(|name| {
                self.unread
                    .keys
                    .get(name)
                    .map(|text| (name, text.to_string()))
            });
        id.into_iter().chain(keys).collect()
    }

    /// Its entry in its group's list.
    #[must_use]
    pub fn to_config(&self) -> ConfigEntry {
        let mut keys = self.unread.keys.clone();
        let fields = [
            (WORKSPACE, self.workspace.as_ref().map(ToString::to_string)),
            (ALL, self.all.map(|all| all.to_string())),
            (NAME, self.name.clone()),
            (PATH, self.path.clone()),
            (ADDED_AT, self.added_at.map(|at| at.to_string())),
        ];
        for (key, value) in fields {
            if let Some(value) = value {
                let _ = keys.set(key, &value);
            }
        }
        ConfigEntry {
            value: self
                .id
                .as_ref()
                .map(ToString::to_string)
                .or_else(|| self.unread.value.clone()),
            keys,
        }
    }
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
            unread: ConfigEntry::default(),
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
            unread: ConfigEntry::default(),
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
        self.unread.value = None;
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
