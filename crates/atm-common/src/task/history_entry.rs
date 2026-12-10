//! One entry of a task's histories, read where it is stored: an attempt (`{from, to, by, outcome}`), a block
//! (`{from, to, on}`), a review round (`{from, to, decision}`), a sprint it was in (`{sprint, from, to}`), or a failure
//! from before notes (`{at, reason}`). As everywhere on a task, a field of the wrong type reads as absent.

use serde_json::{Map, Value};

use crate::Instant;

/// A borrowed entry of one of a task's histories; which fields it has depends on the history.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HistoryEntry<'a>(&'a Map<String, Value>);

impl<'a> HistoryEntry<'a> {
    pub(super) fn new(stored: &'a Map<String, Value>) -> Self {
        Self(stored)
    }

    fn text(self, field: &str) -> Option<&'a str> {
        self.0.get(field).and_then(Value::as_str)
    }

    fn instant(self, field: &str) -> Option<Instant> {
        self.text(field).and_then(Instant::parse)
    }

    /// When the stretch began; none when that isn't a time.
    #[must_use]
    pub fn from(self) -> Option<Instant> {
        self.instant("from")
    }

    /// When it ended; none while it goes on, or when that isn't a time.
    #[must_use]
    pub fn to(self) -> Option<Instant> {
        self.instant("to")
    }

    /// Who worked an attempt.
    #[must_use]
    pub fn by(self) -> Option<&'a str> {
        self.text("by")
    }

    /// Who or what a block waited on (`user`, a task).
    #[must_use]
    pub fn on(self) -> Option<&'a str> {
        self.text("on")
    }

    /// The sprint a sprint-history entry names.
    #[must_use]
    pub fn sprint(self) -> Option<&'a str> {
        self.text("sprint")
    }

    /// When a failure happened.
    #[must_use]
    pub fn at(self) -> Option<Instant> {
        self.instant("at")
    }

    /// Why a failure happened.
    #[must_use]
    pub fn reason(self) -> Option<&'a str> {
        self.text("reason")
    }
}

#[cfg(test)]
mod tests;
