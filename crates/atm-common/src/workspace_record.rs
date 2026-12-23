//! What a workspace stores of itself (ADR-003 §1; `workspaces/<id>.conf`, config): its projects, in the order they were
//! added, its remote projects, and how it looks (ATM-839: a name, an icon, a color).
//!
//! ```text
//! workspace.name = Work
//! workspace.icon = briefcase
//! workspace.color = blue
//! workspace.projects.0 = p1
//! workspace.projects.0.path = /home/me/website
//! workspace.machines.0 = laptop
//! ```
//!
//! A [`WorkspaceRecord`] owns what the file holds: one read and written again is unchanged, the keys this atm doesn't
//! know kept. An entry of `workspace.projects` without a folder is no project; it goes when the list is written.

use serde::{Deserialize, Serialize};

use crate::json_record::{lenient, lenient_elements};
use crate::machine::MachineId;
use crate::remote_entry::{MachineGroup, RemoteEntry};
use crate::workspace_icons::is_workspace_icon;
use crate::{ConfigValues, ProjectEntry, ProjectId, WorkspaceId};

mod changes;

pub use changes::{
    AddedProject, ListedProject, ProjectList, PrunedProjects, Registration, RemovedProject,
};

/// A workspace's keys in its file.
const PROJECTS: &str = "workspace.projects";
const MACHINES: &str = "workspace.machines";
const NAME: &str = "workspace.name";
const ICON: &str = "workspace.icon";
const COLOR: &str = "workspace.color";

/// One of the things that say how a workspace looks (ATM-839).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookField {
    /// What it is called, when that isn't its ID.
    Name,
    /// One of the workspace icons, by name.
    Icon,
    /// One of the workspace colors, by name.
    Color,
}

impl LookField {
    /// Every one, in the order a workspace's look gives them.
    pub const ALL: [Self; 3] = [Self::Name, Self::Icon, Self::Color];

    /// The field's name in the workspace's file and in its look.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Icon => "icon",
            Self::Color => "color",
        }
    }
}

/// How a workspace looks (ATM-839), each part only when it has one; served flattened into what names the workspace.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct WorkspaceLook {
    /// What it is called, when that isn't its ID.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Option<String>)]
    pub name: Option<String>,
    /// One of the workspace icons, a Lucide name (ATM-885).
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Option<String>)]
    pub icon: Option<String>,
    /// One of the workspace colors.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Option<String>)]
    pub color: Option<String>,
}

impl WorkspaceLook {
    /// Whether it has none of them: the workspace shows its ID and initial.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.name.is_none() && self.icon.is_none() && self.color.is_none()
    }

    /// The look as it shows: an icon that isn't one of the workspace icons (an emoji from before ATM-885) left out.
    fn usable(mut self) -> Self {
        self.icon = self.icon.filter(|icon| is_workspace_icon(icon));
        self
    }
}

/// What a workspace's file shows a reader that never writes it (the server, on every request): its entries that have a
/// folder, its remote projects, and its look.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorkspaceListing {
    projects: Vec<ProjectEntry>,
    machines: Vec<MachineGroup>,
    look: WorkspaceLook,
}

impl WorkspaceListing {
    /// What the workspace's config `values` lists.
    #[must_use]
    pub fn from_config(values: &ConfigValues) -> Self {
        let record = WorkspaceRecord::from_config(values);
        Self {
            look: WorkspaceLook {
                name: record.name,
                icon: record.icon,
                color: record.color,
            },
            projects: record.projects,
            machines: record.machines,
        }
    }

    /// Its projects that have a folder, in the file's order.
    #[must_use]
    pub fn projects(&self) -> &[ProjectEntry] {
        &self.projects
    }

    /// Its remote projects, a group per machine, in the file's order ([`WorkspaceRecord::machine_groups`]).
    #[must_use]
    pub fn machine_groups(&self) -> &[MachineGroup] {
        &self.machines
    }

    /// The projects, taken out.
    #[must_use]
    pub fn into_projects(self) -> Vec<ProjectEntry> {
        self.projects
    }

    /// How the workspace looks ([`WorkspaceRecord::look`]).
    #[must_use]
    pub fn look(&self) -> WorkspaceLook {
        self.look.clone().usable()
    }
}

/// A workspace's stored lists of projects and its look, and its file's other keys as the file has them. Read from a
/// workspace's file written before the state folder was config (`workspaces/<id>.json`, an object whose `projects` are
/// a list of entries with a folder) only to move it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct WorkspaceRecord {
    /// Its projects, in the order they were added: in a JSON file, those without a folder left out.
    #[serde(deserialize_with = "lenient_elements")]
    projects: Vec<ProjectEntry>,
    /// Its remote projects, a group per machine in the order shown ([`crate::remote_entry`]).
    #[serde(default, deserialize_with = "lenient_elements")]
    machines: Vec<MachineGroup>,
    #[serde(default, deserialize_with = "lenient")]
    name: Option<String>,
    /// As stored: [`WorkspaceRecord::look`] gives it only when it is one of the workspace icons.
    #[serde(default, deserialize_with = "lenient")]
    icon: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    color: Option<String>,
    /// The file's other keys, as it has them
    #[serde(skip)]
    unread: ConfigValues,
}

impl WorkspaceRecord {
    /// A workspace with no projects, as a new one is written.
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    /// The workspace its config `values` holds: its entries without a folder, and its groups without a machine, left
    /// out.
    #[must_use]
    pub fn from_config(values: &ConfigValues) -> Self {
        let mut unread = values.clone();
        for key in [PROJECTS, MACHINES, NAME, ICON, COLOR] {
            unread.clear(key);
        }
        Self {
            projects: values
                .list(PROJECTS)
                .iter()
                .filter_map(ProjectEntry::from_config)
                .collect(),
            machines: values
                .list(MACHINES)
                .iter()
                .filter_map(MachineGroup::from_config)
                .collect(),
            name: values.get(NAME).map(String::from),
            icon: values.get(ICON).map(String::from),
            color: values.get(COLOR).map(String::from),
            unread,
        }
    }

    /// Its config, as its file holds it.
    #[must_use]
    pub fn to_config(&self) -> ConfigValues {
        let mut values = self.unread.clone();
        let projects: Vec<_> = self.projects.iter().map(ProjectEntry::to_config).collect();
        let machines: Vec<_> = self.machines.iter().map(MachineGroup::to_config).collect();
        let _ = values.set_list(PROJECTS, &projects);
        let _ = values.set_list(MACHINES, &machines);
        for (key, value) in [(NAME, &self.name), (ICON, &self.icon), (COLOR, &self.color)] {
            let _ = values.set_or_remove(key, value.as_deref());
        }
        values
    }

    /// Its projects, in the order they were added.
    #[must_use]
    pub fn projects(&self) -> &[ProjectEntry] {
        &self.projects
    }

    /// The place of the project in the folder `path`.
    #[must_use]
    pub fn position(&self, path: &str) -> Option<usize> {
        self.projects.iter().position(|e| e.path() == path)
    }

    /// The project at `at`, to change in place.
    pub fn project_mut(&mut self, at: usize) -> Option<&mut ProjectEntry> {
        self.projects.get_mut(at)
    }

    /// `entry` is its newest project.
    pub fn add(&mut self, entry: ProjectEntry) {
        self.projects.push(entry);
    }

    /// The project at `at` leaves it; the others keep their order.
    ///
    /// # Panics
    /// When it has no project there.
    pub fn remove(&mut self, at: usize) -> ProjectEntry {
        self.projects.remove(at)
    }

    /// The projects `leaving` picks leave it, in their order; the others stay in theirs.
    pub fn take(&mut self, leaving: impl Fn(&ProjectEntry) -> bool) -> Vec<ProjectEntry> {
        let (gone, kept) = std::mem::take(&mut self.projects)
            .into_iter()
            .partition(|entry| leaving(entry));
        self.projects = kept;
        gone
    }

    /// Project `project` just before `before`, or last without one: the user's order of its projects, as the
    /// sidebar's Projects section and the web app's project chooser show it (ATM-904). Whether it moved.
    ///
    /// # Errors
    /// `Invalid` for `before` the project itself; `NotFound` for either not listed.
    pub fn move_project(
        &mut self,
        project: &ProjectId,
        before: Option<&ProjectId>,
    ) -> crate::Result<bool> {
        let unknown = |id: &ProjectId| crate::Error::NotFound(format!("no project {id} here"));
        if before == Some(project) {
            return Err(crate::Error::Invalid(format!(
                "{project} can't move before itself"
            )));
        }
        let place = |id: &ProjectId| self.projects.iter().position(|e| e.id() == Some(id));
        let from = place(project).ok_or_else(|| unknown(project))?;
        if let Some(before) = before
            && place(before).is_none()
        {
            return Err(unknown(before));
        }
        let entry = self.projects.remove(from);
        let to = before
            .and_then(|b| self.projects.iter().position(|e| e.id() == Some(b)))
            .unwrap_or(self.projects.len());
        self.projects.insert(to, entry);
        Ok(to != from)
    }

    /// Its remote projects, a group per machine, in the order shown.
    #[must_use]
    pub fn machine_groups(&self) -> &[MachineGroup] {
        &self.machines
    }

    /// `entry` is listed in `machine`'s group, made last when it has none, unless the group lists the same already:
    /// whether it was added.
    pub fn add_remote(&mut self, machine: &MachineId, entry: RemoteEntry) -> bool {
        if let Some(group) = self.machines.iter_mut().find(|g| g.machine() == machine) {
            return group.add(entry);
        }
        self.machines
            .push(MachineGroup::new(machine.clone(), entry));
        true
    }

    /// Project `project` of `machine`'s workspace `workspace` just before its project `before`, within the machine's
    /// group ([`MachineGroup::move_project`], ATM-1092). Whether it moved.
    ///
    /// # Errors
    /// `NotFound` when no group is `machine`'s; as [`MachineGroup::move_project`].
    pub fn move_remote(
        &mut self,
        machine: &MachineId,
        workspace: &WorkspaceId,
        project: &ProjectId,
        before: Option<&ProjectId>,
    ) -> crate::Result<bool> {
        self.machines
            .iter_mut()
            .find(|g| g.machine() == machine)
            .ok_or_else(|| crate::Error::NotFound(format!("no project on {machine} here")))?
            .move_project(workspace, project, before)
    }

    /// The entries `leaving` picks leave `machine`'s group, in their order; a group left empty goes. Nothing leaves
    /// when no group is `machine`'s.
    pub fn take_remote(
        &mut self,
        machine: &MachineId,
        leaving: impl Fn(&RemoteEntry) -> bool,
    ) -> Vec<RemoteEntry> {
        let Some(at) = self.machines.iter().position(|g| g.machine() == machine) else {
            return Vec::new();
        };
        let gone = self.machines[at].take(leaving);
        if self.machines[at].entries().is_empty() {
            self.machines.remove(at);
        }
        gone
    }

    /// How it looks. An icon that isn't one of the workspace icons (an emoji from before ATM-885) isn't given: the
    /// workspace shows its initial.
    #[must_use]
    pub fn look(&self) -> WorkspaceLook {
        WorkspaceLook {
            name: self.name.clone(),
            icon: self.icon.clone(),
            color: self.color.clone(),
        }
        .usable()
    }

    fn look_field(&mut self, field: LookField) -> &mut Option<String> {
        match field {
            LookField::Name => &mut self.name,
            LookField::Icon => &mut self.icon,
            LookField::Color => &mut self.color,
        }
    }

    /// `field` of its look is `value`. Whether a name, an icon or a color may be used is the workspaces' rules' to
    /// check first.
    pub fn set_look(&mut self, field: LookField, value: &str) {
        *self.look_field(field) = Some(value.to_string());
    }

    /// `field` of its look goes: the workspace shows without it.
    pub fn unset_look(&mut self, field: LookField) {
        *self.look_field(field) = None;
    }
}

#[cfg(test)]
mod tests;
