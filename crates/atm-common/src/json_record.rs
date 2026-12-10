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

use serde::de::{DeserializeOwned, Error as _};
use serde::ser::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::Instant;

/// A field read as what it should be, or absent when it is anything else.
pub(crate) fn lenient<'de, D: Deserializer<'de>, T: DeserializeOwned>(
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

    /// Writes the record's object ([`Layout::to_map`]) with the field `name` as `value` after the others when the
    /// object has no such field: what atm serves of a record says what its file may leave to a default (a sprint's
    /// state).
    ///
    /// # Errors
    /// The serializer's, or when `written` fails.
    pub(crate) fn write_saying<S: Serializer>(
        &self,
        written: serde_json::Result<Value>,
        (name, value): (&str, impl Serialize),
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        let mut fields = self.to_map(written).map_err(S::Error::custom)?;
        if !fields.contains_key(name) {
            let said = serde_json::to_value(value).map_err(S::Error::custom)?;
            fields.insert(name.to_string(), said);
        }
        fields.serialize(serializer)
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
/// and `layout()`, what its checks read of what it refused. With `Serialize`, it is also written as its file has it (a
/// record served otherwise writes its own, its file's object through the derived writing and [`Layout::write`]).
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
            /// What it keeps of its file's object beside its typed fields.
            #[allow(dead_code, reason = "only the records a check reads need it")]
            pub(crate) fn layout(&self) -> &$crate::json_record::Layout {
                &self.layout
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
