//! A release of the project (`meta.releases`, docs/sprints-and-releases-design.md §3.3): what sprints and tasks
//! deliver to. A [`Release`] is one the project's vocabulary checked, so its ID is a short ID, its state one of the
//! three, its target a date and its name and release time texts; it owns its stored object, which a served view is
//! made of ([`Release::to_value`]).

use serde::{Serialize, Serializer};
use serde_json::{Map, Value};

/// Where a release stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseState {
    /// Still to come.
    Planned,
    /// Out: every task of it merged, or marked so by hand.
    Released,
    /// Kept for the record, off the lists.
    Archived,
}

impl ReleaseState {
    /// The states, as the task file names them.
    pub const NAMES: [&'static str; 3] = ["planned", "released", "archived"];

    /// The state's name in the task file.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Released => "released",
            Self::Archived => "archived",
        }
    }
}

/// A release as the project's vocabulary checked it, its state filled in when the file gave none.
#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    fields: Map<String, Value>,
}

impl Release {
    /// The release a checked `meta.releases` entry is: the vocabulary's to make, once the entry passed its checks.
    pub(crate) fn checked(mut fields: Map<String, Value>) -> Self {
        if !fields.contains_key("state") {
            fields.insert("state".into(), Value::String("planned".into()));
        }
        Self { fields }
    }

    fn text(&self, field: &str) -> Option<&str> {
        self.fields.get(field).and_then(Value::as_str)
    }

    /// What sprints and tasks name it by, exactly as written (`1.0`, `Beta`).
    #[must_use]
    pub fn id(&self) -> &str {
        self.text("id").unwrap_or_default()
    }

    /// What people call it, when that isn't its ID.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.text("name")
    }

    /// Where it stands.
    #[must_use]
    pub fn state(&self) -> ReleaseState {
        match self.text("state") {
            Some("released") => ReleaseState::Released,
            Some("archived") => ReleaseState::Archived,
            _ => ReleaseState::Planned,
        }
    }

    /// The day it is planned for (`YYYY-MM-DD`).
    #[must_use]
    pub fn target(&self) -> Option<&str> {
        self.text("target")
    }

    /// When it was released.
    #[must_use]
    pub fn released_at(&self) -> Option<&str> {
        self.text("released_at")
    }

    /// The pull request that released it (`{number, url}`), as stored.
    #[must_use]
    pub fn pull_request(&self) -> Option<&Map<String, Value>> {
        self.fields.get("pr").and_then(Value::as_object)
    }

    /// The release as the task file has it, for what atm serves and prints of it.
    #[must_use]
    pub fn to_value(&self) -> Value {
        Value::Object(self.fields.clone())
    }
}

impl Serialize for Release {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.fields.serialize(serializer)
    }
}

#[cfg(test)]
mod tests;
