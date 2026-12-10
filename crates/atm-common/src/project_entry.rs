//! A project as a workspace lists it (ADR-003 §1; `workspaces/<id>.json`): the folder it is in, the ID and name the
//! workspace knows it by, and when it was added and last seen. A [`ProjectEntry`] is an entry with a folder (one
//! without is no project, and a workspace's file with one is damaged); read leniently ([`crate::stored`]), it is
//! written back as the file had it, what this atm doesn't know of it kept.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::stored::{StoredLayout, lenient, stored_record};
use crate::{Instant, ProjectAddress, ProjectId};

/// One project of a workspace's list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct ProjectEntry {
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
    /// The project's address as the file writes it, kept as text so a plain folder's path is written back as it was.
    path: String,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    added_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    seen_at: Option<Instant>,
    #[serde(skip)]
    layout: StoredLayout,
}

stored_record!(ProjectEntry, Serialize);

impl ProjectEntry {
    /// The entry a stored value is: an object with a `path` that is a text. None for anything else.
    #[must_use]
    pub fn from_value(value: Value) -> Option<Self> {
        serde_json::from_value(value).ok()
    }

    /// A project listed now (`at`): the one in the folder `path`, known by `id` and called `name`.
    #[must_use]
    pub fn new(id: &ProjectId, name: &str, path: &str, at: Instant) -> Self {
        Self {
            id: Some(id.clone()),
            name: Some(name.to_string()),
            path: path.to_string(),
            added_at: Some(at),
            seen_at: Some(at),
            layout: StoredLayout::default(),
        }
    }

    /// What the workspace knows the project by: a key in URLs. None when the file gives none that is a project ID (atm
    /// always does).
    #[must_use]
    pub fn id(&self) -> Option<&ProjectId> {
        self.id.as_ref()
    }

    /// What people call the project. None when the file gives it none (atm always does).
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The project's folder, as the file writes it.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The project's folder.
    #[must_use]
    pub fn folder(&self) -> PathBuf {
        PathBuf::from(&self.path)
    }

    /// Where the workspace finds the project (ADR-013 §5): its `path`, read as an address, so a plain path is a
    /// folder's.
    ///
    /// # Errors
    /// `Invalid`: a `path` that is no address.
    pub fn address(&self) -> crate::Result<ProjectAddress> {
        ProjectAddress::parse(&self.path)
    }

    /// When atm first listed the project; none when the file's stamp isn't a time.
    #[must_use]
    pub fn added_at(&self) -> Option<Instant> {
        self.added_at
    }

    /// When atm last met the project there; none when the file's stamp isn't a time.
    #[must_use]
    pub fn seen_at(&self) -> Option<Instant> {
        self.seen_at
    }

    /// The project is known by `id` and called `name` now, and was seen at `at`.
    pub fn refresh(&mut self, id: &ProjectId, name: &str, at: Instant) {
        self.id = Some(id.clone());
        self.name = Some(name.to_string());
        self.seen_at = Some(at);
    }

    /// The entry as the workspace's file has it.
    #[must_use]
    pub fn to_value(&self) -> Value {
        Value::Object(self.to_stored())
    }
}

#[cfg(test)]
mod tests;
