//! What a project stores of itself: its settings (`meta`, its [`ProjectInfo`]) and its working tasks. It owns what the
//! task file holds, so a record read and written again is unchanged: the fields keep their order, and what this atm
//! doesn't know is kept as it is.

use std::sync::LazyLock;

use serde::de::Error as _;
use serde::ser::{Error as _, SerializeSeq};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::ids::{KEYS_FORMAT, LEGACY_FORMAT, ProjectKey, TaskId};
use crate::json_record::{Layout, MalformedField};
use crate::{ProjectInfo, Task};

mod lists;
mod settings;
mod setup;
mod terms;

pub use settings::{DEFAULT_LEASE_MINUTES, MAX_LEASE_MINUTES};
pub use setup::GIVEN_SETTINGS;
pub use terms::{TermId, VocabList};

/// A project's settings and tasks, written back as the file had them ([`crate::json_record`]): the fields in their
/// order, what this atm doesn't know kept. Read without the records' generic check of what was read (a task file
/// can be large): its settings check themselves, its tasks are kept as stored, so only what it doesn't know is set
/// apart.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProjectRecord {
    /// The settings, none when the file has none that are an object (what it has instead is kept in the layout).
    info: Option<ProjectInfo>,
    /// Written when the file had a `tasks` list, or the record has tasks.
    tasks: TaskList,
    layout: Layout,
}

/// The settings of a record that has none.
static NO_SETTINGS: LazyLock<ProjectInfo> = LazyLock::new(ProjectInfo::default);

const META: &str = "meta";
const TASKS: &str = "tasks";

/// A record's `tasks` list as stored: its tasks in their order, and what it holds that isn't a task (not an object),
/// each with its place in the list: read by no rule, and stored again where it was (after the last task, when fewer
/// are left).
#[derive(Debug, Clone, Default, PartialEq)]
struct TaskList {
    tasks: Vec<Task>,
    strays: Vec<(usize, Value)>,
}

impl TaskList {
    fn is_empty(&self) -> bool {
        self.tasks.is_empty() && self.strays.is_empty()
    }
}

impl TaskList {
    fn of(entries: Vec<Value>) -> Self {
        let mut list = Self::default();
        for (place, entry) in entries.into_iter().enumerate() {
            match entry {
                Value::Object(task) => list.tasks.push(
                    serde_json::from_value(Value::Object(task))
                        .expect("a task reads from any object"),
                ),
                stray => list.strays.push((place, stray)),
            }
        }
        list
    }
}

impl Serialize for TaskList {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let (tasks, strays) = (&self.tasks, &self.strays);
        let mut list = serializer.serialize_seq(Some(tasks.len() + strays.len()))?;
        let (mut next_task, mut next_stray) = (0, 0);
        for place in 0..tasks.len() + strays.len() {
            let stray_here = strays.get(next_stray).is_some_and(|(at, _)| *at <= place);
            if stray_here || next_task == tasks.len() {
                list.serialize_element(&strays[next_stray].1)?;
                next_stray += 1;
            } else {
                list.serialize_element(&tasks[next_task])?;
                next_task += 1;
            }
        }
        list.end()
    }
}

/// The record a task file holds: an object whose `tasks`, when it has them, are a list. Its tasks are the list's
/// objects; what else the list holds is kept in its place, and is no task. Its settings are `meta` when it is an
/// object; anything else there is kept as it is, until the settings are changed.
impl<'de> Deserialize<'de> for ProjectRecord {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut stored = Map::deserialize(deserializer)?;
        let order = stored.keys().cloned().collect();
        let info = match stored.shift_remove(META) {
            Some(Value::Object(meta)) => {
                Some(serde_json::from_value(Value::Object(meta)).map_err(D::Error::custom)?)
            }
            Some(other) => {
                stored.insert(META.into(), other);
                None
            }
            None => None,
        };
        let tasks = match stored.shift_remove(TASKS) {
            None => TaskList::default(),
            Some(Value::Array(entries)) => TaskList::of(entries),
            Some(_) => return Err(D::Error::custom("a task file's tasks are a list")),
        };
        Ok(Self {
            info,
            tasks,
            layout: Layout::of_unread(stored, order),
        })
    }
}

/// The record as the task file stores it: its settings, then its tasks (a list when the file had one or the record has
/// tasks), what this atm doesn't know kept in its place.
impl Serialize for ProjectRecord {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut written = Map::new();
        if let Some(info) = &self.info {
            written.insert(
                META.into(),
                serde_json::to_value(info).map_err(S::Error::custom)?,
            );
        }
        if !self.tasks.is_empty() || self.layout.had(TASKS) {
            written.insert(
                TASKS.into(),
                serde_json::to_value(&self.tasks).map_err(S::Error::custom)?,
            );
        }
        self.layout.write(Ok(Value::Object(written)), serializer)
    }
}

impl ProjectRecord {
    /// A record with no settings and no tasks.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A record of these settings and tasks, stored in that order (a `tasks` list even when it has none).
    #[must_use]
    pub fn of(info: ProjectInfo, tasks: Vec<Task>) -> Self {
        Self {
            info: Some(info),
            tasks: TaskList {
                tasks,
                strays: Vec::new(),
            },
            layout: Layout::of_unread(Map::new(), vec![META.into(), TASKS.into()]),
        }
    }

    /// The same record, as it would be stored (its settings, its layout, what atm doesn't know), holding `tasks` in
    /// place of its own: a part of it, or what a part puts back (ADR-020).
    #[must_use]
    pub fn with_tasks(&self, tasks: Vec<Task>) -> Self {
        Self {
            info: self.info.clone(),
            tasks: TaskList {
                tasks,
                strays: self.tasks.strays.clone(),
            },
            layout: self.layout.clone(),
        }
    }

    /// The working tasks, in their order.
    #[must_use]
    pub fn tasks(&self) -> &[Task] {
        &self.tasks.tasks
    }

    /// The working tasks, to read and change in place.
    pub fn tasks_mut(&mut self) -> &mut Vec<Task> {
        &mut self.tasks.tasks
    }

    /// What the task list holds that is no task (not an object), each with its place in the list (from 1), as an
    /// element of `tasks` atm can't read: kept where it is, read by no rule.
    #[must_use]
    pub fn malformed_task_entries(&self) -> Vec<(usize, MalformedField)> {
        self.tasks
            .strays
            .iter()
            .map(|(at, stray)| (at + 1, MalformedField::new(TASKS, stray)))
            .collect()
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

    /// The settings are `info` (a tolerant read's, which leaves out what doesn't work).
    pub fn set_info(&mut self, info: ProjectInfo) {
        self.layout.forget(META);
        self.info = Some(info);
    }

    /// The settings, to change in place: made first when the record has none (what the file had instead goes).
    pub(crate) fn info_mut(&mut self) -> &mut ProjectInfo {
        if self.info.is_none() {
            self.layout.forget(META);
        }
        self.info.get_or_insert_with(ProjectInfo::default)
    }

    /// The task file's format (ADR-007 §6): `meta.format`, [`LEGACY_FORMAT`] without one. None when it isn't a whole
    /// number of at least 1.
    #[must_use]
    pub fn format(&self) -> Option<u64> {
        let info = self.info();
        match info.format {
            Some(format) => Some(format).filter(|n| *n >= 1),
            None if info.layout().refused("format").is_some() => None,
            None => Some(LEGACY_FORMAT),
        }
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
