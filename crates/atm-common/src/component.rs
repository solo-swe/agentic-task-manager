//! A component of the project (`meta.components`, docs/sprints-and-releases-design.md §2, SR-2.7): a part of it, with
//! the globs of its files. A [`Component`] is one the project's vocabulary checked, so its ID is a short ID, its paths
//! globs, its review mode one atm knows and its label a text; it owns its stored object, which a served view is made
//! of ([`Component::to_value`]). Which files a glob matches is [`crate::components`]'s rule.

use serde::{Serialize, Serializer};
use serde_json::{Map, Value};

/// A component as the project's vocabulary checked it, its paths an empty list when the file gave none.
#[derive(Debug, Clone, PartialEq)]
pub struct Component {
    fields: Map<String, Value>,
}

impl Component {
    /// The component a checked `meta.components` entry is: the vocabulary's to make, once the entry passed its checks.
    pub(crate) fn checked(mut fields: Map<String, Value>) -> Self {
        if !fields.contains_key("paths") {
            fields.insert("paths".into(), Value::Array(Vec::new()));
        }
        Self { fields }
    }

    fn text(&self, field: &str) -> Option<&str> {
        self.fields.get(field).and_then(Value::as_str)
    }

    /// What tasks name it by.
    #[must_use]
    pub fn id(&self) -> &str {
        self.text("id").unwrap_or_default()
    }

    /// What people call it, when that isn't its ID.
    #[must_use]
    pub fn label(&self) -> Option<&str> {
        self.text("label")
    }

    /// The globs of its files, relative to the project.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.fields
            .get("paths")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
    }

    /// How its tasks are reviewed, when it says (a task's own mode comes first, the project's last).
    #[must_use]
    pub fn review(&self) -> Option<&str> {
        self.text("review")
    }

    /// Whether `path` (a task's file, relative to the project) is in it: one of its globs matches.
    #[must_use]
    pub fn holds(&self, path: &str) -> bool {
        self.paths()
            .any(|glob| crate::components::glob_matches(path, glob))
    }

    /// The component as the task file has it, for what atm serves and prints of it.
    #[must_use]
    pub fn to_value(&self) -> Value {
        Value::Object(self.fields.clone())
    }
}

impl Serialize for Component {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.fields.serialize(serializer)
    }
}

#[cfg(test)]
mod tests;
