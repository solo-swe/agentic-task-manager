//! The settings a setup file gives a project that already has its task data (`atm db init --meta-file`, ATM-669,
//! audit L5): its name and description, its settings and its vocabularies. Every other one is kept by a command of
//! its own, or by atm itself, so the file never bypasses it.

use serde_json::{Map, Value};

use super::ProjectRecord;

/// The settings a setup file may set on a project that has its task data.
pub const GIVEN_SETTINGS: [&str; 16] = [
    "project",
    "description",
    "repository",
    "repository_type",
    "logo",
    "lease_minutes",
    "statuses",
    "types",
    "priorities",
    "default_priority",
    "labels",
    "components",
    "workflow",
    "archive",
    "sprint_names",
    "review",
];

impl ProjectRecord {
    /// The settings of `given` a setup file may not change here: each one outside [`GIVEN_SETTINGS`] whose value
    /// isn't the one the project has (one with the value the project has is left as it is, and isn't named).
    #[must_use]
    pub fn settings_not_given<'a>(&self, given: &'a Map<String, Value>) -> Vec<&'a str> {
        given
            .iter()
            .filter(|(name, value)| {
                !GIVEN_SETTINGS.contains(&name.as_str()) && self.setting(name) != Some(*value)
            })
            .map(|(name, _)| name.as_str())
            .collect()
    }

    /// Each of [`GIVEN_SETTINGS`] that `given` has is set to its value; the others are left alone. The settings
    /// set, in `given`'s order. Whether the vocabularies still work is the vocabulary's to check before the record
    /// is written.
    pub fn set_given(&mut self, given: &Map<String, Value>) -> Vec<String> {
        let mut set = Vec::new();
        for (name, value) in given {
            if GIVEN_SETTINGS.contains(&name.as_str()) {
                self.meta_mut().insert(name.clone(), value.clone());
                set.push(name.clone());
            }
        }
        set
    }
}

#[cfg(test)]
mod tests;
