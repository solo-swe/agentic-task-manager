use super::{ProjectRecord, TaskFileMeta};
use crate::project::{Creation, put};
use crate::{Date, Instant, Project};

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

const LISTS: [&str; 3] = ["phases", "sprints", "releases"];

impl ProjectRecord {
    /// The settings a setup file holds (`atm db init --meta-file`): its text, a JSON object of `meta`'s keys.
    ///
    /// # Errors
    /// Text that isn't such an object.
    pub fn of_setup_text(text: &str) -> serde_json::Result<Self> {
        let meta = serde_json::from_str::<TaskFileMeta>(text)?;
        if !text.trim_start().starts_with('{') {
            return Err(serde::de::Error::custom("not a JSON object"));
        }
        Ok(Self {
            meta: Some(meta),
            tasks: Vec::new(),
        })
    }

    /// The settings a setup file gives, in its order, then the lists it gives (`phases`, `sprints`, `releases`).
    #[must_use]
    pub fn setting_names(&self) -> Vec<&'static str> {
        let given = self.lists_given(&TaskFileMeta::default());
        self.info().names().chain(given).collect()
    }

    fn lists_given(&self, held: &TaskFileMeta) -> Vec<&'static str> {
        let Some(given) = &self.meta else {
            return Vec::new();
        };
        let changes = [
            changes_list(given.phases.as_deref(), held.phases.as_deref()),
            changes_list(given.sprints.as_deref(), held.sprints.as_deref()),
            changes_list(given.releases.as_deref(), held.releases.as_deref()),
        ];
        LISTS
            .into_iter()
            .zip(changes)
            .filter_map(|(list, changes)| changes.then_some(list))
            .collect()
    }

    /// A new project's first record (`atm db init --meta-file`), with no tasks: made on the day of `now` unless
    /// `given` says when, then `given`'s settings in their order, its key given or else suggested from its name
    /// (ADR-007), task keys from number 1, and the lists `given` has. `given`'s ID is the caller's to leave out.
    ///
    /// # Panics
    /// Never: an instant's date is a day, and a suggested key is a key.
    #[must_use]
    pub fn new_project(given: &ProjectRecord, now: Instant) -> Self {
        let mut info = Project::default();
        let today = Date::parse(&now.date()).expect("an instant's date is a day");
        put(&mut info.created, Creation::Day(today));
        for name in given.info().names() {
            info.adopt(given.info(), name);
        }
        if info.key.is_none() {
            let name = info.project.as_deref().unwrap_or_default();
            let key = crate::ids::ProjectKey::parse(&crate::ids::suggested_key(name, None))
                .expect("a suggested key is a key");
            put(&mut info.key, key);
        }
        put(&mut info.format, crate::ids::KEYS_FORMAT);
        put(&mut info.next_number, 1);
        let mut record = Self::of(info, Vec::new());
        if let Some(lists) = &given.meta {
            let meta = record.meta_mut();
            meta.phases.clone_from(&lists.phases);
            meta.sprints.clone_from(&lists.sprints);
            meta.releases.clone_from(&lists.releases);
        }
        record
    }

    /// The settings of `given` a setup file may not change here, in its order: each one outside [`GIVEN_SETTINGS`]
    /// that isn't as the project has it (one the project has the same is left as it is, and isn't named), then each
    /// list it gives that isn't the project's.
    #[must_use]
    pub fn settings_not_given(&self, given: &ProjectRecord) -> Vec<&'static str> {
        let held = self.info();
        let settings = given
            .info()
            .names()
            .filter(|name| !GIVEN_SETTINGS.contains(name) && !held.same_as(given.info(), name));
        let lists = given.lists_given(self.meta.as_ref().unwrap_or(&TaskFileMeta::default()));
        settings.chain(lists).collect()
    }

    /// Each of [`GIVEN_SETTINGS`] that `given` has is set as it has it; the others are left alone. The settings
    /// set, in `given`'s order. Whether the vocabularies still work is the vocabulary's to check before the record
    /// is written.
    pub fn set_given(&mut self, given: &ProjectRecord) -> Vec<String> {
        let given = given.info();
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

fn changes_list<T: PartialEq>(given: Option<&[T]>, held: Option<&[T]>) -> bool {
    given.is_some() && given != held
}

#[cfg(test)]
mod tests;
