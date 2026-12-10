//! A component of the project (`meta.components`, docs/sprints-and-releases-design.md §2, SR-2.7): a part of it, with
//! the globs of its files. A [`Component`] is one the project's vocabulary checked, so its ID is a short ID, its paths
//! globs, its review mode one atm knows and its label a text; read leniently ([`crate::stored`]), it is written back
//! as the task file had it, and served with its paths said ([`Component::to_value`]). Which files a glob matches is
//! [`crate::components`]'s rule.

use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::ids::ComponentId;
use crate::stored::{StoredLayout, lenient, lenient_elements, stored_record};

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

/// A component as the project's vocabulary checked it. One without paths has none, and says so where it is served,
/// not in the file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct Component {
    id: ComponentId,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    label: Option<String>,
    /// The globs of its files, relative to the project.
    #[serde(default, deserialize_with = "lenient_elements")]
    paths: Vec<String>,
    /// How its tasks are reviewed: one of [`crate::vocabulary::REVIEW_MODES`], as the vocabulary checked it.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    review: Option<String>,
    #[serde(skip)]
    layout: StoredLayout,
}

stored_record!(Component);

impl Component {
    /// The component a checked `meta.components` entry is: the vocabulary's to make, once the entry passed its checks.
    ///
    /// # Errors
    /// When the entry has no ID that is a component's, which the vocabulary checks first.
    pub(crate) fn checked(stored: Map<String, Value>) -> serde_json::Result<Self> {
        Self::of_stored(stored)
    }

    /// A new component `id`, called `label` when it has a name of its own, with the globs of its files. Whether the
    /// ID and the globs may be used is the components' rules' to check, and the vocabulary's when the project is
    /// read again.
    #[must_use]
    pub fn new(id: ComponentId, label: Option<&str>, paths: &[String]) -> Self {
        Self {
            id,
            label: label.map(String::from),
            paths: paths.to_vec(),
            review: None,
            layout: StoredLayout::default(),
        }
    }

    /// The entry as the task file keeps it.
    pub(crate) fn stored(&self) -> Map<String, Value> {
        self.to_stored()
    }

    fn field_mut(&mut self, field: ComponentField) -> &mut Option<String> {
        match field {
            ComponentField::Label => &mut self.label,
            ComponentField::Review => &mut self.review,
        }
    }

    /// The field becomes `value`. Whether that changed it.
    pub fn set(&mut self, field: ComponentField, value: &str) -> bool {
        let own = self.field_mut(field);
        if own.as_deref() == Some(value) {
            return false;
        }
        *own = Some(value.to_string());
        true
    }

    /// The field goes. Whether the component had it.
    pub fn unset(&mut self, field: ComponentField) -> bool {
        self.layout.forget(field.name());
        self.field_mut(field).take().is_some()
    }

    /// `glob` is one of its globs. Whether it wasn't already.
    pub fn add_path(&mut self, glob: &str) -> bool {
        if self.paths.iter().any(|own| own == glob) {
            return false;
        }
        self.paths.push(glob.to_string());
        true
    }

    /// Its ID is `id` from now on (the tasks that list it follow in the same change).
    pub fn rename(&mut self, id: ComponentId) {
        self.id = id;
    }

    /// What tasks name it by.
    #[must_use]
    pub fn id(&self) -> &ComponentId {
        &self.id
    }

    /// What people call it, when that isn't its ID.
    #[must_use]
    pub fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    /// The globs of its files, relative to the project.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.paths.iter().map(String::as_str)
    }

    /// How its tasks are reviewed, when it says (a task's own mode comes first, the project's last).
    #[must_use]
    pub fn review(&self) -> Option<&str> {
        self.review.as_deref()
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
        let mut served = self.to_stored();
        if !served.contains_key("paths") {
            served.insert("paths".into(), Value::from(self.paths.as_slice()));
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
