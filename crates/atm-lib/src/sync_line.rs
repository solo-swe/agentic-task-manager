use atm_common::Result;
use atm_common::sync_status::SyncStatus;
use atm_db::ReplicaSupport;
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
        sync: match project.store().replica() {
            ReplicaSupport::Kept(replica) => Some(replica.sync_status()?),
            ReplicaSupport::NotKept(_) => None,
        },
    })
}

#[cfg(test)]
mod tests;
