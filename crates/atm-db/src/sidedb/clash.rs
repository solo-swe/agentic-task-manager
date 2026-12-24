//! sidedb's unsettled clashes (its ADR-010) as atm's (ATM-1219): a clash on a task's field, its sides by who wrote them,
//! and a value a person settles one with, as sidedb's scalars.

use atm_common::clash::{ClashField, ClashId, ClashSide, ClashValue, FieldClash};
use atm_common::{Actor, Instant, TaskId};
use sidedb::{Clash, Scalar};

/// sidedb's scalar as a clash's value: none for null.
#[must_use]
pub fn value_of(scalar: &Scalar) -> Option<ClashValue> {
    Some(match scalar {
        Scalar::Null => return None,
        Scalar::Bool(b) => ClashValue::Flag(*b),
        Scalar::Int(n) => ClashValue::Whole(*n),
        Scalar::Float(n) => ClashValue::Number(*n),
        Scalar::String(s) => ClashValue::Text(s.clone()),
        Scalar::List(items) => ClashValue::List(
            items
                .iter()
                .map(|s| value_of(s).unwrap_or(ClashValue::Text(String::new())))
                .collect(),
        ),
        Scalar::Map(map) => ClashValue::Map(
            map.iter()
                .filter_map(|(k, v)| Some((k.clone(), value_of(v)?)))
                .collect(),
        ),
    })
}

/// A clash's value as sidedb's scalar.
#[must_use]
pub fn scalar_of(value: &ClashValue) -> Scalar {
    match value {
        ClashValue::Flag(b) => Scalar::Bool(*b),
        ClashValue::Whole(n) => Scalar::Int(*n),
        ClashValue::Number(n) => Scalar::Float(*n),
        ClashValue::Text(s) => Scalar::String(s.clone()),
        ClashValue::List(items) => Scalar::List(items.iter().map(scalar_of).collect()),
        ClashValue::Map(map) => {
            Scalar::Map(map.iter().map(|(k, v)| (k.clone(), scalar_of(v))).collect())
        }
    }
}

/// sidedb's clash on the item of `task` as atm's.
#[must_use]
pub fn field_clash(clash: &Clash, task: TaskId) -> FieldClash {
    FieldClash {
        id: ClashId::of(clash.id.to_string()),
        task,
        field: ClashField::of(clash.field.clone()),
        kept: clash.kept.as_ref().and_then(value_of),
        sides: clash
            .sides
            .iter()
            .map(|side| ClashSide {
                value: side.value.as_ref().and_then(value_of),
                author: side.author.as_ref().map(|a| Actor::from(a.name.clone())),
                at: side.time.map(Instant::from_unix_millis),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests;
