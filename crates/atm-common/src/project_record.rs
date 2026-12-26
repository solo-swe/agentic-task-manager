use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use crate::ids::{KEYS_FORMAT, LEGACY_FORMAT, ProjectKey, TaskId};
use crate::json_record::{lenient_list, lenient_object};
use crate::project::LegacyPhase;
use crate::{Project, Release, Sprint, Task};

mod lists;
mod settings;
mod setup;
mod terms;

pub use settings::{DEFAULT_LEASE_MINUTES, MAX_LEASE_MINUTES};
pub use setup::GIVEN_SETTINGS;
pub use terms::{TermId, VocabList};

/// A project's settings, sprints, releases and tasks, stored as `{"meta": …, "tasks": […]}`: the project's own settings
/// and its sprints and releases in the one `meta` object.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProjectRecord {
    #[serde(
        default,
        deserialize_with = "lenient_object",
        skip_serializing_if = "Option::is_none"
    )]
    meta: Option<TaskFileMeta>,
    #[serde(default, deserialize_with = "crate::json_record::task_objects")]
    tasks: Vec<Task>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct TaskFileMeta {
    #[serde(flatten)]
    project: Project,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    phases: Option<Vec<LegacyPhase>>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    sprints: Option<Vec<Sprint>>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    releases: Option<Vec<Release>>,
}

static NO_SETTINGS: LazyLock<Project> = LazyLock::new(Project::default);

impl ProjectRecord {
    /// A record with no settings and no tasks.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A record of these settings and tasks, with no sprints or releases.
    #[must_use]
    pub fn of(info: Project, tasks: Vec<Task>) -> Self {
        Self {
            meta: Some(TaskFileMeta {
                project: info,
                ..TaskFileMeta::default()
            }),
            tasks,
        }
    }

    /// The same record holding `tasks` in place of its own: a part of it, or what a part puts back (ADR-020).
    #[must_use]
    pub fn with_tasks(&self, tasks: Vec<Task>) -> Self {
        Self {
            meta: self.meta.clone(),
            tasks,
        }
    }

    /// The sprints, in the file's order.
    pub fn sprint_entries(&self) -> impl Iterator<Item = &Sprint> {
        self.meta
            .iter()
            .flat_map(|meta| meta.sprints.iter().flatten())
    }

    /// The releases, in the file's order.
    pub fn release_entries(&self) -> impl Iterator<Item = &Release> {
        self.meta
            .iter()
            .flat_map(|meta| meta.releases.iter().flatten())
    }

    /// The phases from before sprints, in the file's order: each entry that is an object.
    pub fn phases(&self) -> impl Iterator<Item = &LegacyPhase> {
        self.meta
            .iter()
            .flat_map(|meta| meta.phases.iter().flatten())
    }

    pub(crate) fn sprints_listed(&self) -> Option<&[Sprint]> {
        self.meta.as_ref()?.sprints.as_deref()
    }

    pub(crate) fn releases_listed(&self) -> Option<&[Release]> {
        self.meta.as_ref()?.releases.as_deref()
    }

    pub(crate) fn drop_list(&mut self, name: &str) -> bool {
        let Some(meta) = self.meta.as_mut() else {
            return false;
        };
        match name {
            "sprints" => meta.sprints.take().is_some(),
            "releases" => meta.releases.take().is_some(),
            "phases" => meta.phases.take().is_some(),
            _ => meta.project.remove(name),
        }
    }

    fn meta_mut(&mut self) -> &mut TaskFileMeta {
        self.meta.get_or_insert_with(TaskFileMeta::default)
    }

    /// The working tasks, in their order.
    #[must_use]
    pub fn tasks(&self) -> &[Task] {
        &self.tasks
    }

    /// The working tasks, to read and change in place.
    pub fn tasks_mut(&mut self) -> &mut Vec<Task> {
        &mut self.tasks
    }

    /// The working task with this ID.
    #[must_use]
    pub fn task(&self, id: &TaskId) -> Option<&Task> {
        self.tasks().iter().find(|t| t.id() == Some(id))
    }

    /// The settings: none (the defaults' turn) when the record has none that are an object. A rule reads the setting it
    /// needs through the record's own methods; what passes them on whole is the REST API's snapshot, which the
    /// dashboard reads.
    #[must_use]
    pub fn info(&self) -> &Project {
        self.meta
            .as_ref()
            .map_or(&NO_SETTINGS, |meta| &meta.project)
    }

    /// The project's own settings are `info`; its sprints and releases stay as they are.
    pub fn set_info(&mut self, info: Project) {
        self.meta_mut().project = info;
    }

    pub(crate) fn info_mut(&mut self) -> &mut Project {
        &mut self.meta_mut().project
    }

    pub(crate) fn held_info_mut(&mut self) -> Option<&mut Project> {
        self.meta.as_mut().map(|meta| &mut meta.project)
    }

    /// The task file's format (ADR-007 §6): `meta.format`, [`LEGACY_FORMAT`] without one (or with one that isn't a
    /// whole number). None when it is under 1.
    #[must_use]
    pub fn format(&self) -> Option<u64> {
        Some(self.info().format.unwrap_or(LEGACY_FORMAT)).filter(|n| *n >= 1)
    }

    /// Whether tasks are stored by UUID and shown by key (ADR-007).
    #[must_use]
    pub fn keys_format(&self) -> bool {
        self.format() == Some(KEYS_FORMAT)
    }

    /// The project's short name (`meta.key`), if it has one.
    #[must_use]
    pub fn key(&self) -> Option<&ProjectKey> {
        self.info().key.as_ref()
    }

    /// The collection the record holds (`meta.collection`, ADR-019): `tasks` when it says none.
    #[must_use]
    pub fn collection(&self) -> crate::Collection {
        self.info().collection()
    }
}

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
