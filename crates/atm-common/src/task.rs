//! A task: the entity every layer shares. It owns the object the task file stores, so a task read and written again is
//! unchanged: its fields keep their order, and a field this atm doesn't know (a newer atm's, another tool's) is kept as
//! it is. What atm knows of a task is read through the methods here, which are tolerant as the task file's readers
//! are: a field of the wrong type reads as absent, and `atm doctor` reports it.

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

    /// A field that is text, none when it is absent or anything else.
    #[must_use]
    pub fn text(&self, field: &str) -> Option<&str> {
        self.fields.get(field).and_then(Value::as_str)
    }
}

/// The stored fields by name, for the rules not yet moved to a method of their own (ATM-918).
impl Task {
    /// A stored field.
    #[must_use]
    pub fn get(&self, field: &str) -> Option<&Value> {
        self.fields.get(field)
    }

    /// A stored field, to change in place.
    pub fn get_mut(&mut self, field: &str) -> Option<&mut Value> {
        self.fields.get_mut(field)
    }

    /// Whether the field is stored.
    #[must_use]
    pub fn contains_key(&self, field: &str) -> bool {
        self.fields.contains_key(field)
    }

    /// Store a field: in its place when the task has it, last otherwise. Gives what it held.
    pub fn insert(&mut self, field: String, value: Value) -> Option<Value> {
        self.fields.insert(field, value)
    }

    /// A field's place in the task, to fill or change.
    pub fn entry(&mut self, field: impl Into<String>) -> serde_json::map::Entry<'_> {
        self.fields.entry(field)
    }

    /// Take a field out, the others keeping their order. Gives what it held.
    pub fn shift_remove(&mut self, field: &str) -> Option<Value> {
        self.fields.shift_remove(field)
    }

    /// Take a field out as the stored object does: the last field takes its place. Gives what it held.
    pub fn remove(&mut self, field: &str) -> Option<Value> {
        self.fields.remove(field)
    }

    /// The stored fields, in their order.
    #[must_use]
    pub fn iter(&self) -> serde_json::map::Iter<'_> {
        self.fields.iter()
    }

    /// The stored fields' names, in their order.
    #[must_use]
    pub fn keys(&self) -> serde_json::map::Keys<'_> {
        self.fields.keys()
    }

    /// Whether nothing is stored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    /// The stored fields, as the object the task file holds.
    #[must_use]
    pub fn fields(&self) -> &Map<String, Value> {
        &self.fields
    }

    /// The stored fields, to change in place.
    pub fn fields_mut(&mut self) -> &mut Map<String, Value> {
        &mut self.fields
    }
}

/// A stored field read by name, null when the task doesn't have it (as a stored object reads). Reading only: a field
/// is changed with [`Task::insert`], which can't miss.
impl std::ops::Index<&str> for Task {
    type Output = Value;

    fn index(&self, field: &str) -> &Value {
        static ABSENT: Value = Value::Null;
        self.fields.get(field).unwrap_or(&ABSENT)
    }
}

impl<'a> IntoIterator for &'a Task {
    type Item = (&'a String, &'a Value);
    type IntoIter = serde_json::map::Iter<'a>;

    fn into_iter(self) -> Self::IntoIter {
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
