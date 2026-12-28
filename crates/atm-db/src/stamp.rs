use atm_common::Revision;
use serde::Serialize;

use crate::working::WorkingCopy;

/// One of the clone's working copies and its task data's revision (none without any there). Served as `[copy,
/// revision]`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct CopyStamp(pub WorkingCopy, pub Option<Revision>);

/// What a project's data is made of now: per part, the revision it is at, none for a part not there. It changes when
/// the data does; what depends on a part (an `ETag`, a cache) compares that part's.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize)]
pub struct StoreStamp {
    /// Where the project's task data stands: its store's cursor, every collection and the archive
    pub tasks: Option<Revision>,
    /// The coordination record the working copies share
    pub claims: Option<Revision>,
    /// What is checked out: the branch, or a detached `HEAD`'s commit
    pub head: Option<Revision>,
    /// Each working copy's task data, main first
    pub copies: Vec<CopyStamp>,
    /// How large the working tasks are as stored: what is too large to serve is refused unread
    pub size: atm_common::ByteCount,
}

impl StoreStamp {
    /// Whether the store has task data to read
    #[must_use]
    pub fn has_tasks(&self) -> bool {
        self.tasks.is_some()
    }
}

#[cfg(test)]
mod tests;
