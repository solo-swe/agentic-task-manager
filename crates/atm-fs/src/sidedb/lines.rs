use std::collections::BTreeMap;

use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use sidedb::{Database, ItemId, ItemVersion, LinkId, Scalar};

fn as_text<T: std::fmt::Display, S: Serializer>(id: &T, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(id)
}

/// The item a line of an import changes: one it creates, of a kind, or one it updates from the version it was read at.
#[derive(Debug, Clone, PartialEq)]
pub enum LineTarget {
    Create(&'static str),
    Update(ItemId, ItemVersion),
}

impl Serialize for LineTarget {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Create(kind) => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry("create", kind)?;
                map.end()
            }
            Self::Update(id, read_at) => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("update", &id.to_string())?;
                map.serialize_entry("read_at", &read_at.to_string())?;
                map.end()
            }
        }
    }
}

/// One change to an item's fields or links, as sidedb's import reads it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ItemOp {
    Set {
        field: String,
        value: Scalar,
    },
    /// A text field, merged character by character.
    SetText {
        field: String,
        text: String,
    },
    Unset {
        field: String,
    },
    /// An entry appended to a list field, which keeps the entries every replica appends.
    Push {
        field: String,
        value: Scalar,
    },
    Link {
        rel: &'static str,
        #[serde(serialize_with = "as_text")]
        target: ItemId,
    },
    Unlink {
        #[serde(serialize_with = "as_text")]
        link: LinkId,
    },
    Delete,
}

/// One line of an import: the changes to one item.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ImportLine {
    #[serde(flatten)]
    pub target: LineTarget,
    pub ops: Vec<ItemOp>,
}

fn set_op(field: &str, value: &Scalar, is_text: &impl Fn(&str) -> bool) -> ItemOp {
    match value {
        Scalar::String(text) if is_text(field) => ItemOp::SetText {
            field: field.to_owned(),
            text: text.clone(),
        },
        _ => ItemOp::Set {
            field: field.to_owned(),
            value: value.clone(),
        },
    }
}

/// The ops that make fields `before` into `after`: those that differ set (a text field, `is_text`, as an edit of its
/// text), those gone unset.
#[must_use]
pub fn field_ops(
    before: &BTreeMap<String, Scalar>,
    after: &BTreeMap<String, Scalar>,
    is_text: impl Fn(&str) -> bool,
) -> Vec<ItemOp> {
    let mut ops: Vec<ItemOp> = after
        .iter()
        .filter(|(field, value)| before.get(*field) != Some(value))
        .map(|(field, value)| set_op(field, value, &is_text))
        .collect();
    ops.extend(
        before
            .keys()
            .filter(|field| !after.contains_key(*field))
            .map(|field| ItemOp::Unset {
                field: field.clone(),
            }),
    );
    ops
}

/// Write `lines` to `db` as one import: each line's item's ID, in the lines' order (a created item's new one). No lines
/// import nothing.
///
/// # Errors
/// sidedb's, when it refuses the import (a line its schema refuses, an item it hasn't): nothing is written then.
pub fn import(db: &Database, lines: &[ImportLine]) -> sidedb::Result<Vec<ItemId>> {
    if lines.is_empty() {
        return Ok(Vec::new());
    }
    let text: String = lines
        .iter()
        .map(atm_common::json_text::to_json_line)
        .collect();
    db.items().import(&mut text.as_bytes())
}

enum BatchFailure {
    Store(sidedb::Error),
    Work(atm_common::Error),
}

impl From<sidedb::Error> for BatchFailure {
    fn from(e: sidedb::Error) -> Self {
        Self::Store(e)
    }
}

/// Run `work` on `db` as one batch: its reads and writes with no sync between them, then one sync if one is due. Not a
/// transaction: each write stays when a later one fails. sidedb's own errors are told as `failed` makes them.
///
/// # Errors
/// What `work` gives, or sidedb's, as `failed` makes it.
pub fn in_one_batch<T>(
    db: &Database,
    failed: impl Fn(&sidedb::Error) -> atm_common::Error,
    work: impl FnOnce(&Database) -> atm_common::Result<T>,
) -> atm_common::Result<T> {
    db.batch(|db| work(db).map_err(BatchFailure::Work))
        .map_err(|e| match e {
            BatchFailure::Store(e) => failed(&e),
            BatchFailure::Work(e) => e,
        })
}

#[cfg(test)]
mod tests;
