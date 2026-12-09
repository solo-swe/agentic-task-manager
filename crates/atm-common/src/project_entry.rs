//! A project as a workspace lists it (ADR-003 §1; `workspaces/<id>.json`): the folder it is in, the ID and name the
//! workspace knows it by, and when it was added and last seen. A [`ProjectEntry`] is an entry with a folder (one
//! without is no project, and a workspace's file with one is damaged); it owns its stored object, and what this atm
//! doesn't know of it is kept as it is.

use std::path::PathBuf;

use serde::{Serialize, Serializer};
use serde_json::{Map, Value, json};

/// One project of a workspace's list, kept as the file has it.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectEntry {
    fields: Map<String, Value>,
}

impl ProjectEntry {
    /// The entry a stored value is: an object with a `path` that is a text. None for anything else.
    #[must_use]
    pub fn from_value(value: Value) -> Option<Self> {
        match value {
            Value::Object(fields) if fields.get("path").is_some_and(Value::is_string) => {
                Some(Self { fields })
            }
            _ => None,
        }
    }

    /// A project listed now (`at`): the one in the folder `path`, known by `id` and called `name`.
    #[must_use]
    pub fn new(id: &str, name: &str, path: &str, at: &str) -> Self {
        let mut fields = Map::new();
        fields.insert("id".into(), json!(id));
        fields.insert("name".into(), json!(name));
        fields.insert("path".into(), json!(path));
        fields.insert("added_at".into(), json!(at));
        fields.insert("seen_at".into(), json!(at));
        Self { fields }
    }

    fn text(&self, name: &str) -> Option<&str> {
        self.fields.get(name).and_then(Value::as_str)
    }

    /// What the workspace knows the project by: a key in URLs. None when the file gives it none (atm always does).
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.text("id")
    }

    /// What people call the project. None when the file gives it none (atm always does).
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.text("name")
    }

    /// The project's folder, as the file writes it.
    #[must_use]
    pub fn path(&self) -> &str {
        self.text("path").unwrap_or_default()
    }

    /// The project's folder.
    #[must_use]
    pub fn folder(&self) -> PathBuf {
        PathBuf::from(self.path())
    }

    /// When atm last met the project there.
    #[must_use]
    pub fn seen_at(&self) -> Option<&str> {
        self.text("seen_at")
    }

    /// The project is known by `id` and called `name` now, and was seen at `at`.
    pub fn refresh(&mut self, id: &str, name: &str, at: &str) {
        self.fields.insert("id".into(), json!(id));
        self.fields.insert("name".into(), json!(name));
        self.fields.insert("seen_at".into(), json!(at));
    }

    /// The entry as the workspace's file has it.
    #[must_use]
    pub fn to_value(&self) -> Value {
        Value::Object(self.fields.clone())
    }

    /// The entry as a listing gives it: as the file has it, with whether its folder has no readable task file now
    /// (`missing`), which is read when it is listed and never stored.
    #[must_use]
    pub fn listed(&self, missing: bool) -> Value {
        let mut listed = self.fields.clone();
        listed.insert("missing".into(), json!(missing));
        Value::Object(listed)
    }
}

impl Serialize for ProjectEntry {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.fields.serialize(serializer)
    }
}

#[cfg(test)]
mod tests;
