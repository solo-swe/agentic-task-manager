//! How atm-common's records are read from and written to their files with serde (ATM-931, ATM-935): each field typed,
//! read leniently, and the file written back as it was.
//!
//! - A field of the wrong type reads as absent ([`lenient`]), never as a refusal of the whole record; only what
//!   identifies a record is required.
//! - A record keeps what it doesn't read as stored ([`StoredLayout`]): the fields this atm doesn't know and those of
//!   the wrong type, each written back as it was until the record changes it, and the order the file had its fields
//!   in. A file atm wrote reads and writes back byte for byte the same; a field a record gains is written after the
//!   ones it had, in the order the record declares its fields.
//!
//! A record is a struct of typed fields deriving serde's traits with `#[serde(remote = "Self")]`, its layout a
//! `#[serde(skip)]` field named `layout`; [`stored_record!`] gives it the traits that keep the layout.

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
    let value = Value::deserialize(deserializer)?;
    Ok(match value {
        Value::Array(elements) => elements
            .into_iter()
            .filter_map(|element| serde_json::from_value(element).ok())
            .collect(),
        _ => Vec::new(),
    })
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

/// What a record keeps of its stored object beside its typed fields: the fields it doesn't read as stored (unknown to
/// this atm, of the wrong type, or with what it doesn't read left out) and what it read each as, the fields its
/// reading gave that the object didn't have (a default), and the order the object had its fields in. A new record has
/// none of them.
#[derive(Debug, Clone, Default)]
pub(crate) struct StoredLayout {
    unread: Map<String, Value>,
    read_as: Map<String, Value>,
    defaulted: Map<String, Value>,
    order: Vec<String>,
}

/// Two records are the same whatever order their files had the fields in.
impl PartialEq for StoredLayout {
    fn eq(&self, other: &Self) -> bool {
        self.unread == other.unread
    }
}

impl StoredLayout {
    /// The record `deserializer` gives, read by `typed` (the record's derived reading) from the stored object, its
    /// layout what `written` (its derived writing) doesn't give back of it.
    ///
    /// # Errors
    /// When the stored value isn't an object, or `typed` refuses it (a required field missing or of the wrong type).
    pub(crate) fn read<'de, D: Deserializer<'de>, T>(
        deserializer: D,
        typed: fn(Value) -> serde_json::Result<T>,
        written: fn(&T) -> serde_json::Result<Value>,
        layout: fn(&mut T) -> &mut StoredLayout,
    ) -> Result<T, D::Error> {
        let stored = Map::deserialize(deserializer)?;
        Self::read_map(stored, typed, written, layout).map_err(D::Error::custom)
    }

    /// [`StoredLayout::read`], of an object already read.
    ///
    /// # Errors
    /// When `typed` refuses it.
    pub(crate) fn read_map<T>(
        stored: Map<String, Value>,
        typed: fn(Value) -> serde_json::Result<T>,
        written: fn(&T) -> serde_json::Result<Value>,
        layout: fn(&mut T) -> &mut StoredLayout,
    ) -> serde_json::Result<T> {
        let order = stored.keys().cloned().collect();
        let mut record = typed(Value::Object(stored.clone()))?;
        let Value::Object(read) = written(&record)? else {
            return Err(not_an_object());
        };
        let defaulted = read
            .iter()
            .filter(|(name, _)| !stored.contains_key(*name))
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        let (mut unread, mut read_as) = (Map::new(), Map::new());
        for (name, value) in stored {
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

    /// The record's stored object: its typed fields as `written` gives them (less a default the object didn't have,
    /// while it is that default), each field it didn't read as stored written as stored while the record still gives
    /// what it read it as, in the order the object had them, then the fields it gained.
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

    /// Writes the record's stored object ([`StoredLayout::to_map`]).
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

    /// The layout of a record read by hand: `unread` the fields it doesn't read, `order` the stored object's.
    pub(crate) fn of_unread(unread: Map<String, Value>, order: Vec<String>) -> Self {
        Self {
            unread,
            order,
            ..Self::default()
        }
    }

    /// Whether the stored object had a field `name`.
    pub(crate) fn had(&self, name: &str) -> bool {
        self.order.iter().any(|field| field == name)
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

    /// The names of the fields kept unread, in the file's order: unknown to this atm, or of the wrong type.
    #[cfg(test)]
    pub(crate) fn unread_names(&self) -> impl Iterator<Item = &str> {
        self.unread.keys().map(String::as_str)
    }
}

/// What a record's derived writing gave when it wasn't an object, which a struct's never is.
fn not_an_object() -> serde_json::Error {
    <serde_json::Error as serde::de::Error>::custom("a record is written as an object")
}

/// The reading of a record whose derived traits are `#[serde(remote = "Self")]`, through its `layout`
/// ([`StoredLayout`]), and `to_stored`, its stored object. With `Serialize`, it is also written as stored (a record
/// served otherwise writes its own).
macro_rules! stored_record {
    ($record:ty) => {
        impl<'de> serde::Deserialize<'de> for $record {
            fn deserialize<D: serde::Deserializer<'de>>(
                deserializer: D,
            ) -> ::std::result::Result<Self, D::Error> {
                $crate::stored::StoredLayout::read(
                    deserializer,
                    |value| Self::deserialize(value),
                    |record| Self::serialize(record, serde_json::value::Serializer),
                    |record| &mut record.layout,
                )
            }
        }

        impl $record {
            /// The record as its file keeps it.
            ///
            /// # Panics
            /// Never: a record's fields are JSON values, which always serialize.
            #[allow(dead_code, reason = "not every record needs its stored object apart")]
            pub(crate) fn to_stored(&self) -> serde_json::Map<String, serde_json::Value> {
                self.layout
                    .to_map(Self::serialize(self, serde_json::value::Serializer))
                    .expect("a record's fields are JSON values")
            }

            /// The record a stored object is, read as [`serde::Deserialize`] reads it.
            ///
            /// # Errors
            /// When a field it needs is missing or of the wrong type.
            #[allow(dead_code, reason = "not every record is read from an object apart")]
            pub(crate) fn of_stored(
                stored: serde_json::Map<String, serde_json::Value>,
            ) -> serde_json::Result<Self> {
                $crate::stored::StoredLayout::read_map(
                    stored,
                    |value| Self::deserialize(value),
                    |record| Self::serialize(record, serde_json::value::Serializer),
                    |record| &mut record.layout,
                )
            }
        }
    };
    ($record:ty, Serialize) => {
        $crate::stored::stored_record!($record);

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

pub(crate) use stored_record;

#[cfg(test)]
mod tests;
