//! One entry of a task's histories, as stored: an attempt (`{from, to, by, outcome}`), a block (`{from, to, on}`), a
//! review round (`{from, to, outcome}`), a sprint it was in (`{sprint, from, to}`), or a failure from before notes
//! (`{at, reason}`). As everywhere on a task, a field of the wrong type reads as absent and is written back as it was.

use serde::{Deserialize, Serialize};

use crate::Instant;
use crate::ids::SprintId;
use crate::stored::{StoredLayout, lenient, stored_record};

/// An entry of one of a task's histories; which fields it has depends on the history. Its fields are written in the
/// order declared here, which is the order the task file has always had them in.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct HistoryEntry {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    sprint: Option<SprintId>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    from: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    to: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    on: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    outcome: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    by: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    reason: Option<String>,
    #[serde(skip)]
    layout: StoredLayout,
}

stored_record!(HistoryEntry, Serialize);

impl HistoryEntry {
    /// A stretch from `from` to `to`: who or what it waited on (`on`, a block) or how it ended (`outcome`).
    pub(super) fn interval(
        from: Instant,
        to: Instant,
        on: Option<&str>,
        outcome: Option<&str>,
    ) -> Self {
        Self {
            from: Some(from),
            to: Some(to),
            on: on.map(String::from),
            outcome: outcome.map(String::from),
            ..Self::default()
        }
    }

    /// A stay in `sprint` from `from`, still going.
    pub(super) fn stay(sprint: SprintId, from: Instant) -> Self {
        Self {
            sprint: Some(sprint),
            from: Some(from),
            ..Self::default()
        }
    }

    /// Who worked an attempt is `by`.
    pub(super) fn worked_by(&mut self, by: String) {
        self.by = Some(by);
    }

    /// Whether it still goes on: no end is written (one that isn't a time is an end still).
    pub(super) fn is_open(&self) -> bool {
        self.to.is_none() && !self.layout.had("to")
    }

    /// It ended at `at`: written after what it had.
    pub(super) fn end(&mut self, at: Instant) {
        self.to = Some(at);
    }

    /// The sprint it names is called `name` now.
    pub(super) fn rename_sprint(&mut self, name: SprintId) {
        self.sprint = Some(name);
    }

    /// Whether it has nothing at all, of any type (`{}`).
    pub(super) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// When the stretch began; none when that isn't a time.
    #[must_use]
    pub fn from(&self) -> Option<Instant> {
        self.from
    }

    /// When it ended; none while it goes on, or when that isn't a time.
    #[must_use]
    pub fn to(&self) -> Option<Instant> {
        self.to
    }

    /// Who worked an attempt.
    #[must_use]
    pub fn by(&self) -> Option<&str> {
        self.by.as_deref()
    }

    /// Who or what a block waited on (`user`, a task).
    #[must_use]
    pub fn on(&self) -> Option<&str> {
        self.on.as_deref()
    }

    /// How an attempt ended (`lapsed`), or what a review round decided.
    #[must_use]
    pub fn outcome(&self) -> Option<&str> {
        self.outcome.as_deref()
    }

    /// The sprint a sprint-history entry names.
    #[must_use]
    pub fn sprint(&self) -> Option<&SprintId> {
        self.sprint.as_ref()
    }

    /// When a failure happened.
    #[must_use]
    pub fn at(&self) -> Option<Instant> {
        self.at
    }

    /// Why a failure happened.
    #[must_use]
    pub fn reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }
}

#[cfg(test)]
mod tests;
