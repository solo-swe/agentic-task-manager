//! A project's syncing as the dashboard's sync line reads it (ATM-1215): where it stands, when it last worked, what the
//! last failure said and whether writes wait to go out, from its store's record of it. A project whose store doesn't
//! sync (the JSON store, shared through git) has none, and the page shows no line.

use atm_common::Result;
use atm_common::sync_status::SyncStatus;
use serde::Serialize;

use crate::project::Project;

/// The answer of the sync route and the app's `project_sync`: the project's sync status, none when its store doesn't
/// sync.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct SyncAnswer {
    pub sync: Option<SyncStatus>,
}

/// The project's sync status, as its store records it.
///
/// # Errors
/// The store's record of its syncing can't be read.
pub fn sync_answer(project: &Project) -> Result<SyncAnswer> {
    Ok(SyncAnswer {
        sync: project.store().sync_status().transpose()?,
    })
}

#[cfg(test)]
mod tests;
