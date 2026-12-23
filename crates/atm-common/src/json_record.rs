//! How a record is read from, and written back to, its JSON object in a file (ATM-931, ATM-935), with serde: each field
//! typed, read leniently, and the object written back as the file had it.
//!
//! - A field of the wrong type reads as absent ([`lenient`]), never as a refusal of the whole record; only what
//!   identifies a record is required.
//! - A record keeps what it doesn't read as the file has it ([`Layout`]): the fields this atm doesn't know and those of
//!   the wrong type, each written back as it was until the record changes it, and the order the file had its fields
//!   in. A file atm wrote reads and writes back byte for byte the same; a field a record gains is written after the
//!   ones it had, in the order the record declares its fields.
//!
//! A record is a struct of typed fields deriving serde's traits with `#[serde(remote = "Self")]`, its layout a
//! `#[serde(skip)]` field named `layout`; [`json_record!`] gives it the traits that keep the layout. This module is
//! where a record meets `serde_json::Value`: the fields a record doesn't read are kept here as the file had them.
//!
//! A record tells the fields it kept because they were malformed from those this atm doesn't know by its own
//! declaration's field names ([`MalformedField`]): the names its derived reading hands serde's `deserialize_struct`,
//! asked of it by a [`FieldNameProbe`].

use std::cell::Cell;
use std::rc::Rc;

use serde::de::{DeserializeOwned, Error as _, Visitor};
use serde::ser::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::Instant;
use crate::quote::quoted_value;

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
pub(crate) fn lenient_elements<'de, D: Deserializer<'de>, T: DeserializeOwned>(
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

/// What a record keeps of its object beside its typed fields: the fields it doesn't read as the file has them (unknown
/// to this atm, of the wrong type, or with what it doesn't read left out) and what it read each as, the fields its
/// reading gave that the object didn't have (a default), and the order the object had its fields in. A new record has
/// none of them.
#[derive(Debug, Clone, Default)]
pub(crate) struct Layout {
    unread: Map<String, Value>,
    read_as: Map<String, Value>,
    defaulted: Map<String, Value>,
    order: Vec<String>,
}

/// Two records are the same whatever order their files had the fields in.
impl PartialEq for Layout {
    fn eq(&self, other: &Self) -> bool {
        self.unread == other.unread
    }
}

impl Eq for Layout {}

impl Layout {
    /// The record `deserializer` gives, read by `typed` (the record's derived reading) from the file's object, its
    /// layout what `written` (its derived writing) doesn't give back of it.
    ///
    /// # Errors
    /// When the value isn't an object, or `typed` refuses it (a required field missing or of the wrong type).
    pub(crate) fn read<'de, D: Deserializer<'de>, T>(
        deserializer: D,
        typed: fn(Value) -> serde_json::Result<T>,
        written: fn(&T) -> serde_json::Result<Value>,
        layout: fn(&mut T) -> &mut Layout,
    ) -> Result<T, D::Error> {
        let object = Map::deserialize(deserializer)?;
        Self::read_object(object, typed, written, layout).map_err(D::Error::custom)
    }

    fn read_object<T>(
        object: Map<String, Value>,
        typed: fn(Value) -> serde_json::Result<T>,
        written: fn(&T) -> serde_json::Result<Value>,
        layout: fn(&mut T) -> &mut Layout,
    ) -> serde_json::Result<T> {
        let order = object.keys().cloned().collect();
        let mut record = typed(Value::Object(object.clone()))?;
        let Value::Object(read) = written(&record)? else {
            return Err(not_an_object());
        };
        let defaulted = read
            .iter()
            .filter(|(name, _)| !object.contains_key(*name))
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        let (mut unread, mut read_as) = (Map::new(), Map::new());
        for (name, value) in object {
            match read.get(&name) {
                Some(got) if *got == value => {}
                Some(got) => {
                    read_as.insert(name.clone(), got.clone());
                    unread.insert(name, value);
                }
                None => {
                    unread.insert(name, value);
                }
            }
        }
        *layout(&mut record) = Self {
            unread,
            read_as,
            defaulted,
            order,
        };
        Ok(record)
    }

    /// The record's object: its typed fields as `written` gives them (less a default the object didn't have, while it
    /// is that default), each field it didn't read as the file has it written as the file had it while the record
    /// still gives what it read it as, in the order the object had them, then the fields it gained.
    ///
    /// # Errors
    /// When `written` fails or isn't an object.
    pub(crate) fn to_map(
        &self,
        written: serde_json::Result<Value>,
    ) -> serde_json::Result<Map<String, Value>> {
        let Value::Object(mut fields) = written? else {
            return Err(not_an_object());
        };
        for (name, default) in &self.defaulted {
            if fields.get(name) == Some(default) {
                fields.shift_remove(name);
            }
        }
        for (name, value) in &self.unread {
            if fields.get(name) == self.read_as.get(name) {
                fields.insert(name.clone(), value.clone());
            }
        }
        let mut ordered = Map::new();
        for name in &self.order {
            if let Some(value) = fields.shift_remove(name) {
                ordered.insert(name.clone(), value);
            }
        }
        ordered.extend(fields);
        Ok(ordered)
    }

    /// Writes the record's object ([`Layout::to_map`]).
    ///
    /// # Errors
    /// The serializer's, or when `written` fails.
    pub(crate) fn write<S: Serializer>(
        &self,
        written: serde_json::Result<Value>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        self.to_map(written)
            .map_err(S::Error::custom)?
            .serialize(serializer)
    }

    /// Whether the record's object ([`Layout::to_map`]) has the field `name`: what atm serves of a record says what
    /// its file may leave to a default (a sprint's state) when it doesn't.
    pub(crate) fn writes(&self, written: serde_json::Result<Value>, name: &str) -> bool {
        self.to_map(written)
            .is_ok_and(|fields| fields.contains_key(name))
    }

    /// Whether the record's object has no field ([`Layout::to_map`]).
    pub(crate) fn writes_nothing(&self, written: serde_json::Result<Value>) -> bool {
        self.to_map(written).is_ok_and(|fields| fields.is_empty())
    }

    /// The layout of a record read by hand: `unread` the fields it doesn't read, `order` the object's.
    pub(crate) fn of_unread(unread: Map<String, Value>, order: Vec<String>) -> Self {
        Self {
            unread,
            order,
            ..Self::default()
        }
    }

    /// Whether the object had a field `name`.
    pub(crate) fn had(&self, name: &str) -> bool {
        self.order.iter().any(|field| field == name)
    }

    /// The field `name` as the file had it, when the record didn't read it as that: of the wrong type, or unknown to
    /// it. What a check of the record reports it refused.
    pub(crate) fn refused(&self, name: &str) -> Option<&Value> {
        self.unread.get(name)
    }

    /// The field `name` goes, if it was kept unread: the record gave it up (a field unset).
    pub(crate) fn forget(&mut self, name: &str) {
        self.unread.shift_remove(name);
        self.read_as.shift_remove(name);
    }

    /// The field `name` is set: one the record didn't have yet is written after those it has, in the order they were
    /// set (a record whose fields' order is its history's: a task).
    pub(crate) fn place(&mut self, name: &str) {
        if !self.had(name) {
            self.order.push(name.to_string());
        }
    }

    /// The field `name` is set right after the field `after` (at the end when the record has no `after`), moved there
    /// when the record has it elsewhere.
    pub(crate) fn place_after(&mut self, name: &str, after: &str) {
        self.order.retain(|field| field != name);
        let at = self
            .order
            .iter()
            .position(|field| field == after)
            .map_or(self.order.len(), |at| at + 1);
        self.order.insert(at, name.to_string());
    }

    /// The field `name` goes, typed or kept unread, and with it its place: set again, it is written after the others.
    /// Whether the record had it.
    pub(crate) fn remove(&mut self, name: &str) -> bool {
        self.forget(name);
        let before = self.order.len();
        self.order.retain(|field| field != name);
        self.order.len() < before
    }

    /// The field `name` is as `other` keeps it (a record taking one of another's fields): kept unread when `other`
    /// keeps it so, set after the others when the record didn't have it.
    pub(crate) fn adopt(&mut self, other: &Layout, name: &str) {
        self.forget(name);
        // Taken is set: no longer a default the record's file left out
        self.defaulted.shift_remove(name);
        if let Some(value) = other.unread.get(name) {
            self.unread.insert(name.to_string(), value.clone());
        }
        if let Some(value) = other.read_as.get(name) {
            self.read_as.insert(name.to_string(), value.clone());
        }
        self.place(name);
    }

    /// The fields `names` are written first, in that order, the others after them as they were.
    pub(crate) fn lead_with(&mut self, names: &[&str]) {
        self.order.retain(|field| !names.contains(&field.as_str()));
        self.order
            .splice(0..0, names.iter().map(|name| (*name).to_string()));
    }

    /// The names of the fields the object had, in its order, and those set since.
    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        self.order.iter().map(String::as_str)
    }

    /// The names of the fields kept unread, in the file's order: unknown to this atm, or of the wrong type.
    #[cfg(test)]
    pub(crate) fn unread_names(&self) -> impl Iterator<Item = &str> {
        self.unread.keys().map(String::as_str)
    }

    /// What the record kept of the fields `known` (its declaration's) because it couldn't read them, in the file's
    /// order: a field of the wrong type whole, a list's elements it left out each. A field it doesn't know isn't one,
    /// nor is a `null` (no value, read as none).
    pub(crate) fn malformed(&self, known: &'static [&'static str]) -> Vec<MalformedField> {
        let mut found = Vec::new();
        for (name, stored) in &self.unread {
            let Some(name) = known.iter().copied().find(|known| known == name) else {
                continue;
            };
            match (stored, self.read_as.get(name)) {
                (Value::Null, _) => {}
                (Value::Array(elements), Some(Value::Array(read))) => found.extend(
                    elements
                        .iter()
                        .filter(|element| !read.contains(element))
                        .map(|element| MalformedField::new(name, element)),
                ),
                _ => found.push(MalformedField::new(name, stored)),
            }
        }
        found
    }
}

/// A field a record's declaration names that its file has but the record couldn't read as what it should be: of the
/// wrong type (read as absent, and kept as the file has it), or an element of a list it left out. Never a field this
/// atm doesn't know. What `atm db doctor` names.
#[derive(Debug, Clone, PartialEq)]
pub struct MalformedField {
    name: &'static str,
    held: Value,
}

impl MalformedField {
    pub(crate) fn new(name: &'static str, held: &Value) -> Self {
        Self {
            name,
            held: held.clone(),
        }
    }

    /// The field's name, as the file has it.
    #[must_use]
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// What it holds that the record couldn't read (the field, or the list's element), as atm's messages quote a stored
    /// value: `5`, `'soon'`, `{"number":"x"}`.
    #[must_use]
    pub fn held(&self) -> String {
        quoted_value(&self.held)
    }

    /// What it holds, when that is a text.
    #[must_use]
    pub fn held_text(&self) -> Option<&str> {
        self.held.as_str()
    }
}

/// Each of `fields` by its name and what it holds, for a test to compare.
#[cfg(test)]
pub(crate) fn held_by_name(fields: &[MalformedField]) -> Vec<(&'static str, String)> {
    fields
        .iter()
        .map(|field| (field.name(), field.held()))
        .collect()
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

/// The names of the fields `read`, a record's derived reading, reads: its declaration's, as its file has them.
pub(crate) fn field_names<T>(
    read: impl FnOnce(FieldNameProbe) -> Result<T, serde::de::value::Error>,
) -> &'static [&'static str] {
    let names = Rc::new(Cell::new(&[][..]));
    let _ = read(FieldNameProbe(Rc::clone(&names)));
    names.get()
}

/// `slot`, a record's field `name`, is `value` now: one removed goes from the file too, even where the file had it of
/// the wrong type. Whether its value changed.
pub(crate) fn set_field<T: PartialEq>(
    slot: &mut Option<T>,
    layout: &mut Layout,
    name: &str,
    value: Option<T>,
) -> bool {
    if value.is_none() {
        layout.forget(name);
    }
    let changed = *slot != value;
    *slot = value;
    changed
}

/// What a record's derived writing gave when it wasn't an object, which a struct's never is.
fn not_an_object() -> serde_json::Error {
    <serde_json::Error as serde::de::Error>::custom("a record is written as an object")
}

/// The reading of a record whose derived traits are `#[serde(remote = "Self")]`, through its `layout` ([`Layout`]),
/// and `layout()`, what its checks read of what it refused. With `Serialize`, it is also written as its file has it:
/// its only serialized form (what atm serves of a record with fields added is a view of its own, in atm-lib).
macro_rules! json_record {
    ($record:ty) => {
        impl<'de> serde::Deserialize<'de> for $record {
            fn deserialize<D: serde::Deserializer<'de>>(
                deserializer: D,
            ) -> ::std::result::Result<Self, D::Error> {
                $crate::json_record::Layout::read(
                    deserializer,
                    |value| Self::deserialize(value),
                    |record| Self::serialize(record, serde_json::value::Serializer),
                    |record| &mut record.layout,
                )
            }
        }

        impl $record {
            /// The fields it types, as its file names them, in its declaration's order: the one list of them (sidedb's
            /// store makes its kinds' fields from it).
            #[must_use]
            #[allow(dead_code, reason = "only the records a store lists need it")]
            pub fn field_names() -> &'static [&'static str] {
                $crate::json_record::field_names(Self::deserialize)
            }

            /// What it keeps of its file's object beside its typed fields.
            #[allow(dead_code, reason = "only the records a check reads need it")]
            pub(crate) fn layout(&self) -> &$crate::json_record::Layout {
                &self.layout
            }

            /// The fields its declaration names that its file has but it couldn't read, in the file's order: not those
            /// this atm doesn't know ([`$crate::json_record::MalformedField`]).
            #[must_use]
            #[allow(dead_code, reason = "only the records a check reads need it")]
            pub fn malformed_fields(&self) -> Vec<$crate::json_record::MalformedField> {
                self.layout.malformed(Self::field_names())
            }
        }
    };
    ($record:ty, Serialize) => {
        $crate::json_record::json_record!($record);

        impl serde::Serialize for $record {
            fn serialize<S: serde::Serializer>(
                &self,
                serializer: S,
            ) -> ::std::result::Result<S::Ok, S::Error> {
                self.layout.write(
                    Self::serialize(self, serde_json::value::Serializer),
                    serializer,
                )
            }
        }
    };
}

pub(crate) use json_record;

#[cfg(test)]
mod tests;
