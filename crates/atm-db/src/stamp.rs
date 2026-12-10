//! What a store's data is made of now ([`crate::Store::stamp`]), cheap to read without reading it.

use atm_common::FileStamp;
use serde::Serialize;

use crate::working::WorkingCopy;

/// One of the clone's working copies and its task file's stamp (none without one there). Served as `[copy, stamp]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CopyStamp(pub WorkingCopy, pub Option<FileStamp>);

/// What a store's data is made of now: per part, the stamp of the file holding it, none for a part not there (a
/// store without files has none of them). It changes when the data does; what depends on a part (an `ETag`, a cache)
/// compares that part's.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct StoreStamp {
    /// The task file: the project's settings and working tasks
    pub tasks: Option<FileStamp>,
    pub archive: Option<FileStamp>,
    /// The coordination record the working copies share
    pub claims: Option<FileStamp>,
    /// What is checked out: git's `HEAD`
    pub head: Option<FileStamp>,
    /// Each working copy's task file, main first
    pub copies: Vec<CopyStamp>,
    /// The inbox (ATM-761): a summary counts its open items
    pub inbox: Option<FileStamp>,
}

impl StoreStamp {
    /// Whether the store has task data to read: a task file
    #[must_use]
    pub fn has_tasks(&self) -> bool {
        self.tasks.is_some()
    }

    /// What the project's task data alone is made of: its task file and archive.
    #[must_use]
    pub fn task_data(&self) -> (Option<FileStamp>, Option<FileStamp>) {
        (self.tasks, self.archive)
    }
}

#[cfg(test)]
mod tests;
