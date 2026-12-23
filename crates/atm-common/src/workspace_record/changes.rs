//! What listing and changing a workspace's projects gives back: the list with what was read then, and what an
//! addition, a removal or a pruning did. Each says where a file atm couldn't use was moved (`damaged`), when one was.

use serde::Serialize;

use crate::ProjectEntry;

/// What happened to a project's entry when atm met the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum Registration {
    /// It is listed now.
    Added,
    /// Its ID, name or last-seen time was brought up to date.
    Updated,
    /// It was listed already, as it is.
    Unchanged,
    /// The project opted out of the dashboard: its entry went.
    Removed,
    /// The project opted out of the dashboard, and had no entry.
    Unlisted,
}

impl Registration {
    /// Its name, as it is served and printed.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Updated => "updated",
            Self::Unchanged => "unchanged",
            Self::Removed => "removed",
            Self::Unlisted => "unlisted",
        }
    }
}

/// A project as a listing gives it: its entry, and whether its folder has no readable task file now.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct ListedProject {
    #[serde(flatten)]
    pub entry: ProjectEntry,
    pub missing: bool,
}

/// A workspace's projects, in its order.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProjectList {
    pub projects: Vec<ListedProject>,
    pub damaged: Option<String>,
}

/// What adding a project to a workspace did.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct AddedProject {
    pub result: Registration,
    /// Its entry now; none when it has none (it opted out).
    pub project: Option<ProjectEntry>,
    pub damaged: Option<String>,
    /// Whether the project was set up in its folder for this, when the addition could do that.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = bool)]
    pub set_up: Option<bool>,
}

/// The project a removal took out of a workspace.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct RemovedProject {
    pub removed: ProjectEntry,
    pub damaged: Option<String>,
}

/// The projects a pruning took out of a workspace: those whose task folder is gone.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct PrunedProjects {
    pub removed: Vec<ProjectEntry>,
    pub damaged: Option<String>,
}

#[cfg(test)]
mod tests;
