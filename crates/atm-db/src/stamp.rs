//! What a store's data is made of now ([`crate::Store::stamp`]), cheap to read without reading it.

use atm_common::Revision;
use serde::Serialize;

use crate::working::WorkingCopy;

/// One of the clone's working copies and its task data's revision (none without any there). Served as `[copy,
/// revision]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CopyStamp(pub WorkingCopy, pub Option<Revision>);

/// What a store's data is made of now: per part, the revision it is at, none for a part not there. A file store's
/// are its files' ([`Revision::of_file`]); a memory store counts its writes. It changes when the data does; what
/// depends on a part (an `ETag`, a cache) compares that part's.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct StoreStamp {
    /// The project's settings and working tasks
    pub tasks: Option<Revision>,
    pub archive: Option<Revision>,
    /// The coordination record the working copies share
    pub claims: Option<Revision>,
    /// What is checked out: git's `HEAD`
    pub head: Option<Revision>,
    /// Each working copy's task data, main first
    pub copies: Vec<CopyStamp>,
    /// The inbox (ATM-761): a summary counts its open items
    pub inbox: Option<Revision>,
    /// How large the working tasks are as stored: what is too large to serve is refused unread
    pub size: atm_common::ByteCount,
}

impl StoreStamp {
    /// Whether the store has task data to read
    #[must_use]
    pub fn has_tasks(&self) -> bool {
        self.tasks.is_some()
    }

    /// What the project's task data alone is made of: its working tasks and archive.
    #[must_use]
    pub fn task_data(&self) -> (Option<Revision>, Option<Revision>) {
        (self.tasks.clone(), self.archive.clone())
    }
}

#[cfg(test)]
mod tests;
