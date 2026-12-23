//! A project as a workspace lists it (ADR-003 §1): the folder it is in, the ID and name the workspace knows it by, and
//! when it was added and last seen. In a workspace's config it is an entry of the list `workspace.projects`
//! ([`crate::ConfigValues::list`]): its value the project's ID, its sub-keys the rest.
//!
//! ```text
//! workspace.projects.0 = p1
//! workspace.projects.0.name = Website
//! workspace.projects.0.path = /home/me/website
//! workspace.projects.0.added_at = 2026-12-09T10:00:00Z
//! workspace.projects.0.seen_at = 2026-12-10T10:00:00Z
//! ```
//!
//! A [`ProjectEntry`] is an entry with a folder: one without is no project. A sub-key it doesn't read (a newer atm's, or
//! a value that isn't what it should be) is kept as its text and written back as it was until the entry sets it.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::json_record::lenient;
use crate::{ConfigEntry, ConfigValues, Instant, ProjectAddress, ProjectId};

/// The sub-keys an entry reads.
const NAME: &str = "name";
const PATH: &str = "path";
const ADDED_AT: &str = "added_at";
const SEEN_AT: &str = "seen_at";

/// The sub-keys an entry reads, and its own value, which is its ID: those a value is malformed in.
const READ: [&str; 4] = [NAME, PATH, ADDED_AT, SEEN_AT];

/// One project of a workspace's list. Served with its known fields; read from a workspace's file written before the
/// state folder was config (`workspaces/<id>.json`) only to move it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ProjectEntry {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Option<ProjectId>)]
    id: Option<ProjectId>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Option<String>)]
    name: Option<String>,
    /// The project's address as the file writes it, kept as text so a plain folder's path is written back as it was.
    path: String,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Option<Instant>)]
    added_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Option<Instant>)]
    seen_at: Option<Instant>,
    /// What it doesn't read of its entry: its ID's text when that isn't one, and the sub-keys it doesn't know or
    /// couldn't read, each as the file has it
    #[serde(skip)]
    #[specta(skip)]
    unread: ConfigEntry,
}

impl ProjectEntry {
    /// A project listed now (`at`): the one in the folder `path`, known by `id` and called `name`.
    #[must_use]
    pub fn new(id: &ProjectId, name: &str, path: &str, at: Instant) -> Self {
        Self {
            id: Some(id.clone()),
            name: Some(name.to_string()),
            path: path.to_string(),
            added_at: Some(at),
            seen_at: Some(at),
            unread: ConfigEntry::default(),
        }
    }

    /// The project a workspace's list entry `entry` is: none without a folder.
    #[must_use]
    pub fn from_config(entry: &ConfigEntry) -> Option<Self> {
        let keys = &entry.keys;
        let path = keys.get(PATH)?.to_string();
        let id = entry
            .value
            .as_deref()
            .and_then(|v| ProjectId::parse(v).ok());
        let added_at = keys.get(ADDED_AT).and_then(Instant::parse);
        let seen_at = keys.get(SEEN_AT).and_then(Instant::parse);
        let mut unread = ConfigValues::default();
        for key in keys.keys() {
            let read = match key {
                NAME | PATH => true,
                ADDED_AT => added_at.is_some(),
                SEEN_AT => seen_at.is_some(),
                _ => false,
            };
            if !read && let Some(value) = keys.get(key) {
                let _ = unread.set(key, value);
            }
        }
        Some(Self {
            id: id.clone(),
            name: keys.get(NAME).map(String::from),
            path,
            added_at,
            seen_at,
            unread: ConfigEntry {
                value: entry.value.clone().filter(|_| id.is_none()),
                keys: unread,
            },
        })
    }

    /// Its entry in a workspace's list: what it reads, and what it doesn't as the file had it.
    #[must_use]
    pub fn to_config(&self) -> ConfigEntry {
        let mut keys = self.unread.keys.clone();
        let fields = [
            (NAME, self.name.clone()),
            (PATH, Some(self.path.clone())),
            (ADDED_AT, self.added_at.map(|at| at.to_string())),
            (SEEN_AT, self.seen_at.map(|at| at.to_string())),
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

    /// What of its entry it read as absent because it isn't what it should be, by name and as the file has it: its ID
    /// (named `id`) and the sub-keys it reads. Never a sub-key this atm doesn't know. What `atm db doctor` names.
    #[must_use]
    pub fn malformed(&self) -> Vec<(&'static str, String)> {
        let id = self.unread.value.clone().map(|text| ("id", text));
        let keys = READ.into_iter().filter_map(|name| {
            self.unread
                .keys
                .get(name)
                .map(|text| (name, text.to_string()))
        });
        id.into_iter().chain(keys).collect()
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
        self.unread.value = None;
        self.name = Some(name.to_string());
        self.seen_at = Some(at);
        self.unread.keys.clear(SEEN_AT);
    }
}

#[cfg(test)]
mod tests;
