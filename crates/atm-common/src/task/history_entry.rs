//! One entry of a task's histories, as stored: an attempt (`{from, to, by, outcome}`), a block (`{from, to, on}`), a
//! review round (`{from, to, outcome}`), a sprint it was in (`{sprint, from, to}`), or a failure from before notes
//! (`{at, reason}`). As everywhere on a task, a field of the wrong type reads as absent and is written back as it was.

use serde::{Deserialize, Serialize};

use super::{BlockedOn, Outcome};
use crate::ids::SprintId;
use crate::json_record::{Layout, json_record, lenient};
use crate::{Actor, Instant};

/// An entry of one of a task's histories; which fields it has depends on the history. Its fields are written in the
/// order declared here, which is the order the task file has always had them in.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(remote = "Self")]
pub struct HistoryEntry {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = SprintId)]
    sprint: Option<SprintId>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    from: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    to: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = BlockedOn)]
    on: Option<BlockedOn>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Outcome)]
    outcome: Option<Outcome>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Actor)]
    by: Option<Actor>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    reason: Option<String>,
    #[serde(skip)]
    layout: Layout,
}

json_record!(HistoryEntry, Serialize);

impl HistoryEntry {
    /// A stretch from `from` to `to`: who or what it waited on (`on`, a block) or how it ended (`outcome`).
    pub(super) fn interval(
        from: Instant,
        to: Instant,
        on: Option<BlockedOn>,
        outcome: Option<Outcome>,
    ) -> Self {
        Self {
            from: Some(from),
            to: Some(to),
            on,
            outcome,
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
    pub(super) fn worked_by(&mut self, by: Actor) {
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
    pub fn by(&self) -> Option<&Actor> {
        self.by.as_ref()
    }

    /// Who a block waited on.
    #[must_use]
    pub fn on(&self) -> Option<BlockedOn> {
        self.on
    }

    /// How an attempt ended (`lapsed`), or what a review round decided.
    #[must_use]
    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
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
