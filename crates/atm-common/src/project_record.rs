//! What a project stores of itself: its settings (`meta`: its key, vocabularies, sprints, releases, components) and
//! its working tasks. It owns what the task file holds, so a record read and written again is unchanged: the fields
//! keep their order, and what this atm doesn't know is kept as it is.

use serde::ser::{SerializeMap, SerializeSeq};
use serde::{Serialize, Serializer};
use serde_json::{Map, Value};

use crate::Task;
use crate::ids::{KEYS_FORMAT, LEGACY_FORMAT};

mod lists;
mod settings;
mod setup;
mod terms;

pub use settings::{DEFAULT_LEASE_MINUTES, MAX_LEASE_MINUTES};
pub use setup::GIVEN_SETTINGS;
pub use terms::VocabList;

const TASKS: &str = "tasks";
const META: &str = "meta";

/// A project's stored settings and tasks.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProjectRecord {
    /// The stored fields in their order; `tasks` keeps its place here and its tasks are held apart.
    fields: Map<String, Value>,
    tasks: Vec<Task>,
    /// What the stored `tasks` list holds that isn't a task (not an object), each with its place in the list: read by
    /// no rule, and stored again where it was.
    strays: Vec<(usize, Value)>,
}

impl ProjectRecord {
    /// A record with no settings and no tasks.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A record of these settings and tasks, stored in that order.
    #[must_use]
    pub fn of(meta: Map<String, Value>, tasks: Vec<Task>) -> Self {
        let mut fields = Map::new();
        fields.insert(META.into(), Value::Object(meta));
        fields.insert(TASKS.into(), Value::Null);
        Self {
            fields,
            tasks,
            strays: Vec::new(),
        }
    }

    /// The record a stored value is: an object whose `tasks`, when it has them, are a list. None for anything else.
    /// Its tasks are the list's objects; what else the list holds is kept in its place, and is no task.
    #[must_use]
    pub fn from_value(value: Value) -> Option<Self> {
        let Value::Object(mut fields) = value else {
            return None;
        };
        let (mut tasks, mut strays) = (Vec::new(), Vec::new());
        match fields.get_mut(TASKS).map(Value::take) {
            None => {}
            Some(Value::Array(entries)) => {
                for (place, entry) in entries.into_iter().enumerate() {
                    match entry {
                        Value::Object(task) => tasks.push(Task::from(task)),
                        stray => strays.push((place, stray)),
                    }
                }
            }
            Some(_) => return None,
        }
        Some(Self {
            fields,
            tasks,
            strays,
        })
    }

    /// The record as the value the task file stores.
    ///
    /// # Panics
    /// Never: a record holds JSON values only, which always serialize.
    #[must_use]
    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).expect("a record of JSON values serializes")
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
    pub fn task(&self, id: &str) -> Option<&Task> {
        self.tasks.iter().find(|t| t.id() == Some(id))
    }

    /// The settings (`meta`) whole, none when the record has none that are an object. For what passes them on as
    /// they are: the REST API's snapshot, which the dashboard reads. A rule reads the setting it needs through the
    /// record's own methods.
    #[must_use]
    pub fn meta(&self) -> Option<&Map<String, Value>> {
        self.fields.get(META).and_then(Value::as_object)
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
        if !self.fields.get(META).is_some_and(Value::is_object) {
            self.fields.insert(META.into(), Value::Object(Map::new()));
        }
        self.fields
            .get_mut(META)
            .and_then(Value::as_object_mut)
            .expect("meta was made an object just above")
    }

    /// The settings as the stored value, whatever it is: what the record's own reads start from.
    fn stored_meta(&self) -> Option<&Value> {
        self.fields.get(META)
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

impl Serialize for ProjectRecord {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let stored = StoredTasks(self);
        let apart = !self.fields.contains_key(TASKS) && !self.tasks.is_empty();
        let mut map = serializer.serialize_map(Some(self.fields.len() + usize::from(apart)))?;
        for (name, value) in &self.fields {
            if name == TASKS {
                map.serialize_entry(name, &stored)?;
            } else {
                map.serialize_entry(name, value)?;
            }
        }
        if apart {
            map.serialize_entry(TASKS, &stored)?;
        }
        map.end()
    }
}

/// A record's `tasks` list as stored: its tasks in their order, each stray at the place it was read at (after the
/// last task, when fewer are left).
struct StoredTasks<'a>(&'a ProjectRecord);

impl Serialize for StoredTasks<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let (tasks, strays) = (&self.0.tasks, &self.0.strays);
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

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
