//! A field two replicas wrote apart that no rule settled (ATM-1219), for a person to settle: kept on every replica of a
//! store that syncs (the items store on sidedb, its ADR-010) until settled. A store that doesn't sync has none.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Actor, Instant, TaskId};

/// Which clash: the store's own name for it, as text, compared and handed back, never read by atm.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(transparent)]
pub struct ClashId(String);

impl ClashId {
    #[must_use]
    pub fn of(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The task field that clashed, by its name in the task's record (`name`, `description`, `priority`, …).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(transparent)]
pub struct ClashField(String);

impl ClashField {
    #[must_use]
    pub fn of(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A value of a clashed field, as the store keeps it: a field holds one of these whole, a list or a map too.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(untagged)]
pub enum ClashValue {
    Flag(bool),
    Whole(i64),
    Number(f64),
    Text(String),
    List(Vec<ClashValue>),
    Map(BTreeMap<String, ClashValue>),
}

/// One replica's write of the field: its value (none: it unset it), who wrote it and when, as their clock said.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct ClashSide {
    pub value: Option<ClashValue>,
    pub author: Option<Actor>,
    pub at: Option<Instant>,
}

/// A task's field whose writes clashed: the value the merge kept for now, and every side's write.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct FieldClash {
    pub id: ClashId,
    pub task: TaskId,
    pub field: ClashField,
    pub kept: Option<ClashValue>,
    pub sides: Vec<ClashSide>,
}
