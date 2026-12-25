use atm_common::Result;
use atm_common::sync_status::SyncOutcome;

use crate::project::Project;

/// What `atm sync` did: each of the project's stores answers in its own words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct SyncReport {
    pub tasks: SyncOutcome,
    pub reviews: SyncOutcome,
}

/// `project`'s stores synced with their remotes now, as each does it.
///
/// # Errors
/// A store's sync failed (offline, the remote refused).
pub fn sync(project: &Project) -> Result<SyncReport> {
    let tasks = project.store().sync()?;
    let reviews = project
        .review_store()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .sync()?;
    Ok(SyncReport { tasks, reviews })
}

#[cfg(test)]
mod tests;
