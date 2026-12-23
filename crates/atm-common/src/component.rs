//! A component of the project (`meta.components`, docs/sprints-and-releases-design.md §2, SR-2.7): a part of it, with
//! the globs of its files. A [`Component`] is one the project's vocabulary checked, so its ID is a short ID, its paths
//! globs, its review mode one atm knows and its label a text; read leniently ([`crate::json_record`]). What atm serves
//! of it, its paths said, is atm-lib's view. Which files a glob matches is [`crate::components`]'s rule.

use serde::{Deserialize, Serialize};

use crate::ReviewMode;
use crate::ids::{ComponentId, ProjectPath};
use crate::json_record::{lenient, lenient_list};

/// A component as the project's vocabulary checked it. One without paths has none, and says so where it is served,
/// not in the file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct Component {
    id: ComponentId,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    label: Option<String>,
    /// The globs of its files, relative to the project: none when its entry lists none (or none atm can read).
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<String>)]
    paths: Option<Vec<String>>,
    /// How its tasks are reviewed.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = ReviewMode)]
    review: Option<ReviewMode>,
}

impl Component {
    /// Whether its entry lists its paths: one that doesn't has none, and what atm serves of it says so.
    #[must_use]
    pub fn stores_paths(&self) -> bool {
        self.paths.is_some()
    }

    /// A new component `id`, called `label` when it has a name of its own, with the globs of its files. Whether the
    /// ID and the globs may be used is the components' rules' to check, and the vocabulary's when the project is
    /// read again.
    #[must_use]
    pub fn new(id: ComponentId, label: Option<&str>, paths: &[String]) -> Self {
        Self {
            id,
            label: label.map(String::from),
            paths: Some(paths.to_vec()),
            review: None,
        }
    }

    /// People call it `label` now (none: by its ID). Whether that changed it.
    pub fn set_label(&mut self, label: Option<String>) -> bool {
        crate::json_record::changed(&mut self.label, label)
    }

    /// Its tasks are reviewed as `review` says now (none: as the project's). Whether that changed it.
    pub fn set_review(&mut self, review: Option<ReviewMode>) -> bool {
        crate::json_record::changed(&mut self.review, review)
    }

    /// `glob` is one of its globs. Whether it wasn't already.
    pub fn add_path(&mut self, glob: &str) -> bool {
        let paths = self.paths.get_or_insert_with(Vec::new);
        if paths.iter().any(|own| own == glob) {
            return false;
        }
        paths.push(glob.to_string());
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
        self.paths.iter().flatten().map(String::as_str)
    }

    /// How its tasks are reviewed, when it says (a task's own mode comes first, the project's last).
    #[must_use]
    pub fn review(&self) -> Option<ReviewMode> {
        self.review
    }

    /// Whether `path` (a task's file) is in it: one of its globs matches.
    #[must_use]
    pub fn holds(&self, path: &ProjectPath) -> bool {
        self.paths()
            .any(|glob| crate::components::glob_matches(path.as_str(), glob))
    }
}

#[cfg(test)]
mod tests;
