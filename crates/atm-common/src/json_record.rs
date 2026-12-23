//! How a record is read from its JSON object in a file (ATM-931, ATM-935), with serde: each field typed and read
//! leniently. A field of the wrong type reads as absent ([`lenient`]), never as a refusal of the whole record; only
//! what identifies a record is required.
//!
//! A record is a plain typed struct. What its file holds that it doesn't read (a field another atm wrote, a value of
//! the wrong type) is the store's to keep and to report (ATM-1191): jsongit keeps it on a write and names it to `atm db
//! doctor` ([`MalformedField`]), the record's known fields its declaration's ([`field_names`]).

use std::cell::Cell;
use std::rc::Rc;

use serde::de::{DeserializeOwned, Error as _, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

use crate::Instant;
use crate::ids::{ComponentId, ReleaseId, SprintId, TaskId};
use crate::project_record::VocabList;

/// A field read as what it should be, or absent when it is anything else: any record's `deserialize_with` for an
/// optional field, with `#[serde(default)]`.
///
/// # Errors
/// Only when the input isn't JSON at all (the deserializer's own error).
pub fn lenient<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    let value = Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

/// A time as RFC 3339 has it (a fraction of a second dropped), or absent when it isn't one: a time another program
/// may have written.
pub(crate) fn lenient_rfc3339<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Instant>, D::Error> {
    let value = Value::deserialize(deserializer)?;
    Ok(value.as_str().and_then(Instant::parse_rfc3339))
}

/// A field that is an object of its own read as what it should be, or absent when it is anything else (serde would read
/// a struct from a list too).
pub(crate) fn lenient_object<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    let value = Value::deserialize(deserializer)?;
    Ok(value
        .is_object()
        .then(|| serde_json::from_value(value).ok())
        .flatten())
}

/// A list read as those of its elements that are what they should be; one that isn't a list is empty.
///
/// # Errors
/// Only when the input isn't JSON at all (the deserializer's own error).
pub fn lenient_elements<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    deserializer: D,
) -> Result<Vec<T>, D::Error> {
    Ok(lenient_list(deserializer)?.unwrap_or_default())
}

/// A list read as those of its elements that are what they should be; one that isn't a list is absent.
pub(crate) fn lenient_list<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    deserializer: D,
) -> Result<Option<Vec<T>>, D::Error> {
    let value = Value::deserialize(deserializer)?;
    Ok(match value {
        Value::Array(elements) => Some(
            elements
                .into_iter()
                .filter_map(|element| serde_json::from_value(element).ok())
                .collect(),
        ),
        _ => None,
    })
}

/// A list read element by element, each as what it should be or none when it is anything else; absent when it isn't a
/// list. For a list whose every element keeps its place (an item's thread).
pub(crate) fn lenient_each<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    deserializer: D,
) -> Result<Option<Vec<Option<T>>>, D::Error> {
    let Value::Array(elements) = Value::deserialize(deserializer)? else {
        return Ok(None);
    };
    Ok(Some(
        elements
            .into_iter()
            .map(|element| serde_json::from_value(element).ok())
            .collect(),
    ))
}

/// An object's fields in its order, each read as what it should be or none when it is anything else; absent when it
/// isn't an object. For an object keyed by what it holds (a task's claim by the task, a workspace's projects by the
/// workspace).
#[allow(
    clippy::type_complexity,
    reason = "a reader's result: absent, or each field by name, read or not"
)]
pub(crate) fn lenient_fields<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    deserializer: D,
) -> Result<Option<Vec<(String, Option<T>)>>, D::Error> {
    let Value::Object(fields) = Value::deserialize(deserializer)? else {
        return Ok(None);
    };
    Ok(Some(
        fields
            .into_iter()
            .map(|(name, value)| (name, serde_json::from_value(value).ok()))
            .collect(),
    ))
}

/// A task file's `tasks`: a list, whose objects are its tasks (a task reads from any object).
pub(crate) fn task_objects<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<crate::Task>, D::Error> {
    let Value::Array(entries) = Value::deserialize(deserializer)? else {
        return Err(D::Error::custom("a task file's tasks are a list"));
    };
    entries
        .into_iter()
        .filter(Value::is_object)
        .map(|task| serde_json::from_value(task).map_err(D::Error::custom))
        .collect()
}

/// A record read by `typed` (its derived reading) from an object only: serde would read a struct from a list too.
///
/// # Errors
/// When the value isn't an object, or `typed` refuses it.
pub(crate) fn from_object<'de, D: Deserializer<'de>, T>(
    deserializer: D,
    typed: fn(Value) -> serde_json::Result<T>,
) -> Result<T, D::Error> {
    let object = Map::deserialize(deserializer)?;
    typed(Value::Object(object)).map_err(D::Error::custom)
}

/// `slot`, a record's field, is `value` now. Whether its value changed.
pub(crate) fn changed<T: PartialEq>(slot: &mut Option<T>, value: Option<T>) -> bool {
    let changed = *slot != value;
    *slot = value;
    changed
}

/// A field a record's declaration names that its file has but the record couldn't read as what it should be: of the
/// wrong type (read as absent, and kept as the file has it), or an element of a list it left out. Never a field this
/// atm doesn't know. What `atm db doctor` names; the store that keeps the file finds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MalformedField {
    name: &'static str,
    held: String,
    text: Option<String>,
}

impl MalformedField {
    /// The field `name` holding `held`, as atm's messages quote a stored value, and `text` when what it holds is a text.
    #[must_use]
    pub fn new(name: &'static str, held: String, text: Option<String>) -> Self {
        Self { name, held, text }
    }

    /// The field's name, as the file has it.
    #[must_use]
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// What it holds that the record couldn't read (the field, or the list's element), as atm's messages quote a stored
    /// value: `5`, `'soon'`, `{"number":"x"}`.
    #[must_use]
    pub fn held(&self) -> &str {
        &self.held
    }

    /// What it holds, when that is a text.
    #[must_use]
    pub fn held_text(&self) -> Option<&str> {
        self.text.as_deref()
    }
}

/// The record a store keeps that holds a value it couldn't read ([`MalformedValue`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordPlace {
    /// The settings themselves (`meta`).
    Settings,
    /// `meta.workflow`.
    Workflow,
    /// An entry of a vocabulary's list: its place in the list (from 1), and its ID when it has one atm reads.
    Term {
        /// The list.
        list: VocabList,
        /// Its place, from 1.
        at: usize,
        /// Its ID.
        id: Option<String>,
    },
    /// A sprint of `meta.sprints`.
    Sprint(SprintId),
    /// A release of `meta.releases`.
    Release(ReleaseId),
    /// A component of `meta.components`.
    Component(ComponentId),
    /// The task list itself: what it holds that is no task.
    TaskList,
    /// A working task: its ID when it has one, and its place among the tasks (from 1).
    Task {
        /// Its ID.
        id: Option<TaskId>,
        /// Its place, from 1.
        at: usize,
    },
    /// An archived task, as [`RecordPlace::Task`] in the archive.
    ArchivedTask {
        /// Its ID.
        id: Option<TaskId>,
        /// Its place, from 1.
        at: usize,
    },
    /// An entry of the coordination record: its section (`claims`, `completed`, `waiting`, `resolved`) and its task, as
    /// the file names them.
    Coordination {
        /// The section.
        section: &'static str,
        /// The task's key there.
        task: String,
    },
}

/// A value a store holds that it couldn't read, and the record that holds it: what `atm db doctor` names (ATM-1191).
/// The store keeps it as it is; atm reads it as absent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MalformedValue {
    /// The record.
    pub place: RecordPlace,
    /// The field, and what it holds.
    pub field: MalformedField,
}

/// A deserializer that reads nothing and answers only what a struct's derived reading asks of it first: the names of
/// the struct's fields (serde's `FIELDS`, renames applied, skipped fields left out), which it keeps.
pub(crate) struct FieldNameProbe(Rc<Cell<&'static [&'static str]>>);

impl<'de> Deserializer<'de> for FieldNameProbe {
    type Error = serde::de::value::Error;

    fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Self::Error> {
        Err(serde::de::Error::custom(
            "a field name probe reads only a struct",
        ))
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        fields: &'static [&'static str],
        _: V,
    ) -> Result<V::Value, Self::Error> {
        self.0.set(fields);
        Err(serde::de::Error::custom(
            "a field name probe reads no values",
        ))
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf option unit
        unit_struct newtype_struct seq tuple tuple_struct map enum identifier ignored_any
    }
}

/// The names of the fields the record `T` reads, as its file has them, in its declaration's order: the one list of
/// them (sidedb's store makes its kinds' fields from it, jsongit tells a malformed field from an unknown one by it).
#[must_use]
pub fn field_names<T: for<'de> Deserialize<'de>>() -> &'static [&'static str] {
    let names = Rc::new(Cell::new(&[][..]));
    let _ = T::deserialize(FieldNameProbe(Rc::clone(&names)));
    names.get()
}

#[cfg(test)]
mod tests;
