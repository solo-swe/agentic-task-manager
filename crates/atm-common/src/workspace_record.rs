//! What a workspace stores of itself (ADR-003 §1; `workspaces/<id>.json`): its projects, in the order they were added,
//! and how it looks (ATM-839: a name, an icon, a color). A [`WorkspaceRecord`] is a file atm can use, every entry of
//! it a project with a folder; it owns what the file holds, so one read and written again is unchanged.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ProjectEntry;
use crate::stored::{StoredLayout, lenient, stored_record};
use crate::workspace_icons::is_workspace_icon;

mod changes;

pub use changes::{
    AddedProject, ListedProject, ProjectList, PrunedProjects, Registration, RemovedProject,
};

const PROJECTS: &str = "projects";
/// The file format's version.
const VERSION: u64 = 1;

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
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceLook {
    /// What it is called, when that isn't its ID.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub name: Option<String>,
    /// One of the workspace icons, a Lucide name (ATM-885).
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub icon: Option<String>,
    /// One of the workspace colors.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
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

/// A workspace's stored list of projects and look, read leniently ([`crate::stored`]) and written back as the file
/// had it, what this atm doesn't know of it kept.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct WorkspaceRecord {
    /// The file format's version: none in a file that gives none that is a number.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    version: Option<u64>,
    /// Its projects, in the order they were added.
    projects: Vec<ProjectEntry>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    name: Option<String>,
    /// As stored: [`WorkspaceRecord::look`] gives it only when it is one of the workspace icons.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    icon: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    color: Option<String>,
    #[serde(skip)]
    layout: StoredLayout,
}

stored_record!(WorkspaceRecord, Serialize);

impl Default for WorkspaceRecord {
    fn default() -> Self {
        Self::empty()
    }
}

impl WorkspaceRecord {
    /// A workspace with no projects, as a new one is written.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            version: Some(VERSION),
            projects: Vec::new(),
            name: None,
            icon: None,
            color: None,
            layout: StoredLayout::default(),
        }
    }

    /// The record a stored value is: an object whose `projects` are a list of entries, each with a folder. None for
    /// anything else: a file atm can't use, which is moved aside and never written over.
    #[must_use]
    pub fn from_value(value: Value) -> Option<Self> {
        serde_json::from_value(value).ok()
    }

    /// The projects a stored value lists, whatever else it holds: its entries that have a folder. What a reader that
    /// never writes shows of a file (the server, on every request), a damaged one included.
    #[must_use]
    pub fn listed_in(value: &Value) -> Vec<ProjectEntry> {
        value
            .get(PROJECTS)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|entry| ProjectEntry::from_value(entry.clone()))
            .collect()
    }

    /// The record as the value its file stores.
    ///
    /// # Panics
    /// Never: a record holds JSON values only, which always serialize.
    #[must_use]
    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).expect("a record of JSON values serializes")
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

    /// The look a stored value gives, whatever else it holds (see [`WorkspaceRecord::listed_in`]).
    #[must_use]
    pub fn look_of(value: &Value) -> WorkspaceLook {
        if !value.is_object() {
            return WorkspaceLook::default();
        }
        serde_json::from_value::<WorkspaceLook>(value.clone())
            .unwrap_or_default()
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
        self.layout.forget(field.name());
    }
}

#[cfg(test)]
mod tests;
