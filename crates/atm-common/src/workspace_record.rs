//! What a workspace stores of itself (ADR-003 §1; `workspaces/<id>.json`): its projects, in the order they were added,
//! and how it looks (ATM-839: a name, an icon, a color). A [`WorkspaceRecord`] is a file atm can use, every entry of
//! it a project with a folder; it owns what the file holds, so one read and written again is unchanged.

use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use serde_json::{Map, Value, json};

use crate::ProjectEntry;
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
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct WorkspaceLook {
    /// What it is called, when that isn't its ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// One of the workspace icons, a Lucide name (ATM-885).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// One of the workspace colors.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

impl WorkspaceLook {
    /// Whether it has none of them: the workspace shows its ID and initial.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.name.is_none() && self.icon.is_none() && self.color.is_none()
    }
}

/// A workspace's stored list of projects and look.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkspaceRecord {
    /// The stored fields in their order; `projects` keeps its place here and the entries are held apart.
    fields: Map<String, Value>,
    projects: Vec<ProjectEntry>,
}

impl Default for WorkspaceRecord {
    fn default() -> Self {
        Self::empty()
    }
}

impl WorkspaceRecord {
    /// A workspace with no projects, as a new one is written.
    #[must_use]
    pub fn empty() -> Self {
        let mut fields = Map::new();
        fields.insert("version".into(), json!(VERSION));
        fields.insert(PROJECTS.into(), Value::Null);
        Self {
            fields,
            projects: Vec::new(),
        }
    }

    /// The record a stored value is: an object whose `projects` are a list of entries, each with a folder. None for
    /// anything else: a file atm can't use, which is moved aside and never written over.
    #[must_use]
    pub fn from_value(value: Value) -> Option<Self> {
        let Value::Object(mut fields) = value else {
            return None;
        };
        let Some(Value::Array(entries)) = fields.get_mut(PROJECTS).map(Value::take) else {
            return None;
        };
        let projects = entries
            .into_iter()
            .map(ProjectEntry::from_value)
            .collect::<Option<Vec<_>>>()?;
        Some(Self { fields, projects })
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
        Self::look_in(&self.fields)
    }

    /// The look a stored value gives, whatever else it holds (see [`WorkspaceRecord::listed_in`]).
    #[must_use]
    pub fn look_of(value: &Value) -> WorkspaceLook {
        value.as_object().map(Self::look_in).unwrap_or_default()
    }

    fn look_in(fields: &Map<String, Value>) -> WorkspaceLook {
        let text = |field: LookField| {
            fields
                .get(field.name())
                .and_then(Value::as_str)
                .filter(|v| field != LookField::Icon || is_workspace_icon(v))
                .map(String::from)
        };
        WorkspaceLook {
            name: text(LookField::Name),
            icon: text(LookField::Icon),
            color: text(LookField::Color),
        }
    }

    /// `field` of its look is `value`. Whether a name, an icon or a color may be used is the workspaces' rules' to
    /// check first.
    pub fn set_look(&mut self, field: LookField, value: &str) {
        self.fields.insert(field.name().into(), json!(value));
    }

    /// `field` of its look goes: the workspace shows without it.
    pub fn unset_look(&mut self, field: LookField) {
        self.fields.shift_remove(field.name());
    }
}

impl Serialize for WorkspaceRecord {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.fields.len()))?;
        for (name, value) in &self.fields {
            if name == PROJECTS {
                map.serialize_entry(name, &self.projects)?;
            } else {
                map.serialize_entry(name, value)?;
            }
        }
        map.end()
    }
}

#[cfg(test)]
mod tests;
