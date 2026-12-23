//! What a project stores of itself: its settings (`meta`, its [`ProjectInfo`]) and its working tasks. A plain typed
//! record (ATM-1191): what a store holds that it doesn't read (a field another atm wrote, a value of the wrong type, an
//! entry of the task list that is no task) is the store's to keep and to report.

use std::sync::LazyLock;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::ids::{KEYS_FORMAT, LEGACY_FORMAT, ProjectKey, TaskId};
use crate::json_record::lenient_object;
use crate::{ProjectInfo, Task};

mod lists;
mod settings;
mod setup;
mod terms;

pub use settings::{DEFAULT_LEASE_MINUTES, MAX_LEASE_MINUTES};
pub use setup::GIVEN_SETTINGS;
pub use terms::{TermId, VocabList};

/// A project's settings and tasks, stored as `{"meta": …, "tasks": […]}`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProjectRecord {
    /// The settings, none when the file has none that are an object.
    #[serde(
        rename = "meta",
        default,
        deserialize_with = "lenient_object",
        skip_serializing_if = "Option::is_none"
    )]
    info: Option<ProjectInfo>,
    /// The list's objects: what else it holds is no task.
    #[serde(default, deserialize_with = "task_objects")]
    tasks: Vec<Task>,
}

/// The settings of a record that has none.
static NO_SETTINGS: LazyLock<ProjectInfo> = LazyLock::new(ProjectInfo::default);

/// A task file's `tasks`: a list, whose objects are its tasks (a task reads from any object).
fn task_objects<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Task>, D::Error> {
    let Value::Array(entries) = Value::deserialize(deserializer)? else {
        return Err(D::Error::custom("a task file's tasks are a list"));
    };
    entries
        .into_iter()
        .filter(Value::is_object)
        .map(|task| serde_json::from_value(task).map_err(D::Error::custom))
        .collect()
}

impl ProjectRecord {
    /// A record with no settings and no tasks.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A record of these settings and tasks.
    #[must_use]
    pub fn of(info: ProjectInfo, tasks: Vec<Task>) -> Self {
        Self {
            info: Some(info),
            tasks,
        }
    }

    /// The same record holding `tasks` in place of its own: a part of it, or what a part puts back (ADR-020).
    #[must_use]
    pub fn with_tasks(&self, tasks: Vec<Task>) -> Self {
        Self {
            info: self.info.clone(),
            tasks,
        }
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
    pub fn info(&self) -> &ProjectInfo {
        self.info.as_ref().unwrap_or(&NO_SETTINGS)
    }

    /// The settings are `info`.
    pub fn set_info(&mut self, info: ProjectInfo) {
        self.info = Some(info);
    }

    /// The settings, to change in place: made first when the record has none.
    pub(crate) fn info_mut(&mut self) -> &mut ProjectInfo {
        self.info.get_or_insert_with(ProjectInfo::default)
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
