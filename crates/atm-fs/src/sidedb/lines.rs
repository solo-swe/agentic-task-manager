//! What a store on sidedb writes: the lines of one import, in sidedb's line format, each the changes to one item (one
//! it creates, of a kind, or one it holds). A change to an item writes only the fields that changed ([`field_ops`]).

use std::collections::BTreeMap;

use serde::{Serialize, Serializer};
use sidedb::{Database, ItemId, Items, LinkId, LoroSqliteDatabase, Scalar};

/// An ID as its text: how sidedb's import names an item or a link.
fn as_text<T: std::fmt::Display, S: Serializer>(id: &T, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(id)
}

/// The item a line of an import changes: one it creates, of a kind, or one it updates.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LineTarget {
    Create(&'static str),
    Update(#[serde(serialize_with = "as_text")] ItemId),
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

/// The op that sets `field` to `value`: a text field (`is_text`) as an edit of its text, anything else set whole.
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

/// Write `lines` to `db` as one import: the IDs of the items it created, in their lines' order. No lines import
/// nothing.
///
/// # Errors
/// sidedb's, when it refuses the import (a line its schema refuses, an item it hasn't): nothing is written then.
pub fn import(db: &LoroSqliteDatabase, lines: &[ImportLine]) -> sidedb::Result<Vec<ItemId>> {
    if lines.is_empty() {
        return Ok(Vec::new());
    }
    let text: String = lines
        .iter()
        .map(atm_common::json_text::to_json_line)
        .collect();
    db.items().import(&mut text.as_bytes())
}

#[cfg(test)]
mod tests;
