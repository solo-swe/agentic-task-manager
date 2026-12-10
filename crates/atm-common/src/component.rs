//! A component of the project (`meta.components`, docs/sprints-and-releases-design.md §2, SR-2.7): a part of it, with
//! the globs of its files. A [`Component`] is one the project's vocabulary checked, so its ID is a short ID, its paths
//! globs, its review mode one atm knows and its label a text; read leniently ([`crate::json_record`]), it is written
//! back as the task file had it ([`Component::serialize_entry`]), and served with its paths said (its `Serialize`).
//! Which files a glob matches is [`crate::components`]'s rule.

use serde::{Deserialize, Serialize, Serializer};

use crate::ids::ComponentId;
use crate::json_record::{Layout, json_record, lenient, lenient_elements, set_field};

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
    layout: Layout,
}

// Read from an object whose `id` is a component's ID; the vocabulary checks what else it refused
json_record!(Component);

/// The component as atm serves and prints it: as the task file has it, with its paths said.
impl Serialize for Component {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.layout.write_saying(
            Self::serialize(self, serde_json::value::Serializer),
            ("paths", &self.paths),
            serializer,
        )
    }
}

impl Component {
    /// Writes the entry as the task file keeps it (`meta.components`).
    ///
    /// # Errors
    /// The serializer's.
    pub(crate) fn serialize_entry<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.layout.write(
            Self::serialize(self, serde_json::value::Serializer),
            serializer,
        )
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
            layout: Layout::default(),
        }
    }

    /// People call it `label` now (none: by its ID). Whether that changed it.
    pub fn set_label(&mut self, label: Option<String>) -> bool {
        set_field(&mut self.label, &mut self.layout, "label", label)
    }

    /// Its tasks are reviewed as `review` says now (one of [`crate::vocabulary::REVIEW_MODES`], which the components'
    /// rules check; none: as the project's). Whether that changed it.
    pub fn set_review(&mut self, review: Option<String>) -> bool {
        set_field(&mut self.review, &mut self.layout, "review", review)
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
}

#[cfg(test)]
mod tests;
