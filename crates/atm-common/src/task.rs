//! A task: the entity every layer shares. It owns the object the task file stores, so a task read and written again is
//! unchanged: its fields keep their order, and a field this atm doesn't know (a newer atm's, another tool's) is kept as
//! it is. What atm knows of a task is read through the methods here, which are tolerant as the task file's readers
//! are: a field of the wrong type reads as absent, and `atm doctor` reports it.

mod editing;
mod history_entry;
mod notes;
mod reading;
mod writing;

pub use editing::{ListField, TextField};
pub use history_entry::HistoryEntry;
pub use notes::{MAX_NOTE, NoteKind, check_note};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// A task as the project holds it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Task {
    fields: Map<String, Value>,
}

impl Task {
    /// A task with no fields yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The task a stored value is, none when the value isn't an object.
    #[must_use]
    pub fn from_value(value: Value) -> Option<Self> {
        match value {
            Value::Object(fields) => Some(Self { fields }),
            _ => None,
        }
    }

    /// The task as the value the task file stores.
    #[must_use]
    pub fn into_value(self) -> Value {
        Value::Object(self.fields)
    }

    /// The task as the value the task file stores, copied.
    #[must_use]
    pub fn to_value(&self) -> Value {
        Value::Object(self.fields.clone())
    }

    /// Its ID, when it has one as text (ATM-681: the one copy).
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.text("id")
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.text("name")
    }

    /// Its status, one of the project's own (`meta.statuses`); the rules act on its kind.
    #[must_use]
    pub fn status(&self) -> Option<&str> {
        self.text("status")
    }

    /// The sprint it is in, as written on the task; none in the backlog.
    #[must_use]
    pub fn sprint(&self) -> Option<&str> {
        self.text("sprint")
    }

    /// Whether nothing is stored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }
}

/// The stored fields by name: the model's own, for its rules in this crate. No other layer reads or changes a task
/// by a field's name.
impl Task {
    /// A field that is text, none when it is absent or anything else.
    pub(crate) fn text(&self, field: &str) -> Option<&str> {
        self.fields.get(field).and_then(Value::as_str)
    }

    pub(crate) fn get(&self, field: &str) -> Option<&Value> {
        self.fields.get(field)
    }

    pub(crate) fn get_mut(&mut self, field: &str) -> Option<&mut Value> {
        self.fields.get_mut(field)
    }

    /// In its place when the task has the field, last otherwise.
    pub(crate) fn insert(&mut self, field: String, value: Value) -> Option<Value> {
        self.fields.insert(field, value)
    }

    pub(crate) fn entry(&mut self, field: impl Into<String>) -> serde_json::map::Entry<'_> {
        self.fields.entry(field)
    }

    /// The others keep their order.
    pub(crate) fn shift_remove(&mut self, field: &str) -> Option<Value> {
        self.fields.shift_remove(field)
    }

    pub(crate) fn stored_fields(&self) -> serde_json::map::Iter<'_> {
        self.fields.iter()
    }
}

impl From<Map<String, Value>> for Task {
    fn from(fields: Map<String, Value>) -> Self {
        Self { fields }
    }
}

impl From<Task> for Map<String, Value> {
    fn from(task: Task) -> Self {
        task.fields
    }
}

impl From<Task> for Value {
    fn from(task: Task) -> Self {
        task.into_value()
    }
}

#[cfg(test)]
mod tests;
