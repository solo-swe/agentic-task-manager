//! A task's history as its store keeps it (ATM-1245, ADR-017 §7): each revision the store recorded of the task, who
//! wrote it, when, and which fields it changed. Only a store that records its writes keeps one (the items store on
//! sidedb); one writer's changes close together may be one revision there (the sidedb 0.4 spike), so a revision is
//! not always one atm command.

use std::num::NonZeroU32;

use serde::Serialize;

use crate::{Actor, Instant};

/// Which revision: the store's own name for it, as text, shown and handed back, never read by atm.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, specta::Type)]
#[serde(transparent)]
pub struct RevisionName(String);

impl RevisionName {
    #[must_use]
    pub fn of(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A field a revision changed, by its name in the task's record (`name`, `status`, …), or the store's own name for
/// what isn't a field (`links`, `deleted`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(transparent)]
pub struct RevisionField(String);

impl RevisionField {
    #[must_use]
    pub fn of(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One revision of a task: who wrote it (as they claimed; none when the writer recorded no one), when (none when it
/// recorded no time), and the fields it changed, in order (none when the store no longer knows them).
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct TaskRevision {
    pub name: RevisionName,
    pub author: Option<Actor>,
    pub at: Option<Instant>,
    pub changed: Option<Vec<RevisionField>>,
}

/// A task's latest revisions, newest first: as many as were asked for, whether there are older ones, and whether the
/// store trimmed its history (the revisions before the trim gone, their result kept as the task).
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct TaskRevisions {
    pub revisions: Vec<TaskRevision>,
    pub more: bool,
    pub trimmed: bool,
}

impl TaskRevisions {
    /// The newest `limit` of `revisions` (newest first), saying whether older ones are left out.
    #[must_use]
    pub fn newest(mut revisions: Vec<TaskRevision>, limit: NonZeroU32, trimmed: bool) -> Self {
        let keep = usize::try_from(limit.get()).unwrap_or(usize::MAX);
        let more = revisions.len() > keep;
        revisions.truncate(keep);
        Self {
            revisions,
            more,
            trimmed,
        }
    }
}

#[cfg(test)]
mod tests;
