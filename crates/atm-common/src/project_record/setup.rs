//! The settings a setup file gives a project that already has its task data (`atm db init --meta-file`, ATM-669,
//! audit L5): its name and description, its settings and its vocabularies. Every other one is kept by a command of
//! its own, or by atm itself, so the file never bypasses it.

use super::ProjectRecord;
use crate::project_info::{Creation, put};
use crate::{Date, Instant, ProjectInfo};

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
    /// A new project's first record (`atm db init --meta-file`), with no tasks: made on the day of `now` unless
    /// `given` says when, then `given`'s settings in their order, its key given or else suggested from its name
    /// (ADR-007), and task keys from number 1. `given`'s ID is the caller's to leave out, and a key given that isn't
    /// one the caller's to refuse ([`ProjectInfo::malformed_key`]).
    ///
    /// # Panics
    /// Never: an instant's date is a day, and a suggested key is a key.
    #[must_use]
    pub fn new_project(given: &ProjectInfo, now: Instant) -> Self {
        let mut info = ProjectInfo::default();
        let today = Date::parse(&now.date()).expect("an instant's date is a day");
        put(
            &mut info.created,
            &mut info.layout,
            "created",
            Creation::Day(today),
        );
        for name in given.names() {
            info.adopt(given, name);
        }
        if !info.names().any(|name| name == "key") {
            let name = info.project.as_deref().unwrap_or_default();
            let key = crate::ids::ProjectKey::parse(&crate::ids::suggested_key(name, None))
                .expect("a suggested key is a key");
            put(&mut info.key, &mut info.layout, "key", key);
        }
        put(
            &mut info.format,
            &mut info.layout,
            "format",
            crate::ids::KEYS_FORMAT,
        );
        put(&mut info.next_number, &mut info.layout, "next_number", 1);
        Self::of(info, Vec::new())
    }

    /// The settings of `given` a setup file may not change here, in its order: each one outside [`GIVEN_SETTINGS`]
    /// that isn't as the project has it (one the project has the same is left as it is, and isn't named).
    #[must_use]
    pub fn settings_not_given<'a>(&self, given: &'a ProjectInfo) -> Vec<&'a str> {
        given
            .names()
            .filter(|name| !GIVEN_SETTINGS.contains(name) && !self.info().same_as(given, name))
            .collect()
    }

    /// Each of [`GIVEN_SETTINGS`] that `given` has is set as it has it; the others are left alone. The settings
    /// set, in `given`'s order. Whether the vocabularies still work is the vocabulary's to check before the record
    /// is written.
    pub fn set_given(&mut self, given: &ProjectInfo) -> Vec<String> {
        let names: Vec<&str> = given
            .names()
            .filter(|name| GIVEN_SETTINGS.contains(name))
            .collect();
        if names.is_empty() {
            return Vec::new();
        }
        let info = self.info_mut();
        for name in &names {
            info.adopt(given, name);
        }
        names.into_iter().map(String::from).collect()
    }
}

#[cfg(test)]
mod tests;
