use atm_common::Result;
use atm_common::sync_status::{SyncOutcome, SyncUrgency};

use crate::project::Project;

/// What a sync did: each of the project's stores answers in its own words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct SyncReport {
    pub tasks: SyncOutcome,
    pub reviews: SyncOutcome,
}

/// `project`'s stores synced with their remotes as `urgency` says, as each does it: now (`atm sync`), or only those
/// due (after a command).
///
/// # Errors
/// A store's sync failed (offline, the remote refused).
pub fn sync(project: &Project, urgency: SyncUrgency) -> Result<SyncReport> {
    let tasks = project.store().replica().sync(urgency)?;
    let reviews = project
        .review_store()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .sync(urgency)?;
    Ok(SyncReport { tasks, reviews })
}

#[cfg(test)]
mod tests;
