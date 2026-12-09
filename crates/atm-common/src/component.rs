//! A component of the project (`meta.components`, docs/sprints-and-releases-design.md §2, SR-2.7): a part of it, with
//! the globs of its files. A [`Component`] is one the project's vocabulary checked, so its ID is a short ID, its paths
//! globs, its review mode one atm knows and its label a text; it owns its stored object, which a served view is made
//! of ([`Component::to_value`]). Which files a glob matches is [`crate::components`]'s rule.

use serde::{Serialize, Serializer};
use serde_json::{Map, Value};

/// What a person sets on a component, beside its ID and its globs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComponentField {
    /// What people call it.
    Label,
    /// How its tasks are reviewed.
    Review,
}

impl ComponentField {
    /// The field's name in the task file, which the commands report a change by.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Label => "label",
            Self::Review => "review",
        }
    }
}

/// A component as the project's vocabulary checked it, kept as the file has it: one without paths has none, and
/// says so where it is served, not in the file.
#[derive(Debug, Clone, PartialEq)]
pub struct Component {
    fields: Map<String, Value>,
}

impl Component {
    /// The component a checked `meta.components` entry is: the vocabulary's to make, once the entry passed its checks.
    pub(crate) fn checked(fields: Map<String, Value>) -> Self {
        Self { fields }
    }

    /// A new component `id`, called `label` when it has a name of its own, with the globs of its files. Whether the
    /// ID and the globs may be used is the components' rules' to check, and the vocabulary's when the project is
    /// read again.
    #[must_use]
    pub fn new(id: &str, label: Option<&str>, paths: &[String]) -> Self {
        let mut fields = Map::new();
        fields.insert("id".into(), Value::String(id.into()));
        if let Some(label) = label {
            fields.insert("label".into(), Value::String(label.into()));
        }
        fields.insert("paths".into(), Value::from(paths));
        Self { fields }
    }

    /// The entry as the task file keeps it.
    pub(crate) fn stored(&self) -> &Map<String, Value> {
        &self.fields
    }

    /// The field becomes `value`. Whether that changed it.
    pub fn set(&mut self, field: ComponentField, value: &str) -> bool {
        if self.text(field.name()) == Some(value) {
            return false;
        }
        self.fields
            .insert(field.name().into(), Value::String(value.into()));
        true
    }

    /// The field goes. Whether the component had it.
    pub fn unset(&mut self, field: ComponentField) -> bool {
        self.fields.shift_remove(field.name()).is_some()
    }

    /// `glob` is one of its globs. Whether it wasn't already.
    pub fn add_path(&mut self, glob: &str) -> bool {
        if self.paths().any(|own| own == glob) {
            return false;
        }
        let paths = self
            .fields
            .entry("paths")
            .or_insert_with(|| Value::Array(Vec::new()));
        if let Value::Array(paths) = paths {
            paths.push(Value::String(glob.into()));
        }
        true
    }

    /// Its ID is `id` from now on (the tasks that list it follow in the same change).
    pub fn rename(&mut self, id: &str) {
        self.fields.insert("id".into(), Value::String(id.into()));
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

    /// The component for what atm serves and prints of it: as the task file has it, with its paths said.
    #[must_use]
    pub fn to_value(&self) -> Value {
        let mut served = self.fields.clone();
        if !served.contains_key("paths") {
            served.insert("paths".into(), Value::Array(Vec::new()));
        }
        Value::Object(served)
    }
}

impl Serialize for Component {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_value().serialize(serializer)
    }
}

#[cfg(test)]
mod tests;
