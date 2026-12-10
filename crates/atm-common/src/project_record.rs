//! What a project stores of itself: its settings (`meta`: its key, vocabularies, sprints, releases, components) and
//! its working tasks. It owns what the task file holds, so a record read and written again is unchanged: the fields
//! keep their order, and what this atm doesn't know is kept as it is.

use serde::ser::SerializeSeq;
use serde::{Serialize, Serializer};
use serde_json::{Map, Value, json};

use crate::Task;
use crate::ids::{KEYS_FORMAT, LEGACY_FORMAT};
use crate::json_record::Layout;

mod lists;
mod settings;
mod setup;
mod terms;

pub use settings::{DEFAULT_LEASE_MINUTES, MAX_LEASE_MINUTES};
pub use setup::GIVEN_SETTINGS;
pub use terms::VocabList;

/// A project's stored settings and tasks, written back as the file had them ([`crate::json_record`]): the fields in their
/// order, what this atm doesn't know kept. Read without the records' generic check of what was read (a task file
/// can be large): its settings and tasks are kept as stored, so only what it doesn't know is set apart.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(remote = "Self")]
pub struct ProjectRecord {
    /// The settings as stored, whatever they are (ATM-934 types them).
    #[serde(skip_serializing_if = "Option::is_none")]
    meta: Option<Value>,
    /// Written when the file had a `tasks` list, or the record has tasks.
    tasks: TaskList,
    #[serde(skip)]
    layout: Layout,
}

impl Serialize for ProjectRecord {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_value().serialize(serializer)
    }
}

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

impl ProjectRecord {
    /// A record with no settings and no tasks.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A record of these settings and tasks, stored in that order (a `tasks` list even when it has none).
    ///
    /// # Panics
    /// Never: an object with settings and an empty list is a record.
    #[must_use]
    pub fn of(meta: Map<String, Value>, tasks: Vec<Task>) -> Self {
        let mut record = Self::from_value(json!({META: Value::Object(meta), TASKS: []}))
            .expect("settings and an empty list are a record");
        record.tasks.tasks = tasks;
        record
    }

    /// The record a stored value is: an object whose `tasks`, when it has them, are a list. None for anything else.
    /// Its tasks are the list's objects; what else the list holds is kept in its place, and is no task.
    #[must_use]
    pub fn from_value(value: Value) -> Option<Self> {
        let Value::Object(mut stored) = value else {
            return None;
        };
        let order = stored.keys().cloned().collect();
        let meta = stored.shift_remove(META);
        let tasks = match stored.shift_remove(TASKS) {
            None => TaskList::default(),
            Some(Value::Array(entries)) => TaskList::of(entries),
            Some(_) => return None,
        };
        Some(Self {
            meta,
            tasks,
            layout: Layout::of_unread(stored, order),
        })
    }

    /// The record as the value the task file stores.
    ///
    /// # Panics
    /// Never: a record holds JSON values only, which always serialize.
    #[must_use]
    pub fn to_value(&self) -> Value {
        let mut stored = self
            .layout
            .to_map(Self::serialize(self, serde_json::value::Serializer))
            .expect("a record of JSON values serializes");
        if self.tasks.is_empty() && !self.layout.had(TASKS) {
            stored.shift_remove(TASKS);
        }
        Value::Object(stored)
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

    /// The working task with this ID.
    #[must_use]
    pub fn task(&self, id: &str) -> Option<&Task> {
        self.tasks().iter().find(|t| t.id() == Some(id))
    }

    /// The settings (`meta`) whole, none when the record has none that are an object. For what passes them on as
    /// they are: the REST API's snapshot, which the dashboard reads. A rule reads the setting it needs through the
    /// record's own methods.
    #[must_use]
    pub fn meta(&self) -> Option<&Map<String, Value>> {
        self.meta.as_ref().and_then(Value::as_object)
    }

    /// One of the settings.
    #[must_use]
    pub(crate) fn setting(&self, name: &str) -> Option<&Value> {
        self.meta().and_then(|m| m.get(name))
    }

    /// The settings, to change in place: made an object first when the record has none.
    ///
    /// # Panics
    /// Never: `meta` is made an object just before.
    pub(crate) fn meta_mut(&mut self) -> &mut Map<String, Value> {
        if !self.meta.as_ref().is_some_and(Value::is_object) {
            self.meta = Some(Value::Object(Map::new()));
            self.layout.forget("meta");
        }
        self.meta
            .as_mut()
            .and_then(Value::as_object_mut)
            .expect("meta was made an object just above")
    }

    /// The settings as the stored value, whatever it is: what the record's own reads start from.
    fn stored_meta(&self) -> Option<&Value> {
        self.meta.as_ref()
    }

    /// The task file's format (ADR-007 §6): `meta.format`, [`LEGACY_FORMAT`] without one. None when it isn't a whole
    /// number of at least 1.
    #[must_use]
    pub fn format(&self) -> Option<u64> {
        match self.stored_meta().and_then(|m| m.get("format")) {
            None => Some(LEGACY_FORMAT),
            Some(v) => v.as_u64().filter(|n| *n >= 1),
        }
    }

    /// Whether tasks are stored by UUID and shown by key (ADR-007).
    #[must_use]
    pub fn keys_format(&self) -> bool {
        self.format() == Some(KEYS_FORMAT)
    }

    /// The project's short name (`meta.key`), if it has one.
    #[must_use]
    pub fn key(&self) -> Option<&str> {
        self.stored_meta()
            .and_then(|m| m.get("key"))
            .and_then(Value::as_str)
    }
}

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
