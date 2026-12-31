use atm_common::sync_status::{SyncOutcome, SyncUrgency};
use atm_common::{Error, Result};

use crate::project::Project;

/// What a sync did: each of the project's stores answers in its own words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct SyncReport {
    pub tasks: SyncOutcome,
    pub reviews: SyncOutcome,
}

/// `project`'s stores synced with their remotes as `urgency` says, as each does it: now (`atm sync`), or only those
/// due (after a command). Each store is synced whatever the other's sync does.
///
/// # Errors
/// A store's sync failed (offline, the remote refused): what each store did, the one that synced named.
pub fn sync(project: &Project, urgency: SyncUrgency) -> Result<SyncReport> {
    let tasks = project.store().replica().sync(urgency);
    let reviews = project
        .review_store()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .sync(urgency);
    if matches!(tasks, Ok(SyncOutcome::Synced)) || matches!(reviews, Ok(SyncOutcome::Synced)) {
        crate::store_switch::synced_in(project)?;
    }
    report_of(tasks, reviews)
}

fn report_of(tasks: Result<SyncOutcome>, reviews: Result<SyncOutcome>) -> Result<SyncReport> {
    match (tasks, reviews) {
        (Ok(tasks), Ok(reviews)) => Ok(SyncReport { tasks, reviews }),
        (Ok(SyncOutcome::Synced), Err(failed)) => Err(Error::failed(format!(
            "the tasks synced with the remote, but the reviews didn't: {failed}"
        ))),
        (Err(failed), Ok(SyncOutcome::Synced)) => Err(Error::failed(format!(
            "the reviews synced with the remote, but the tasks didn't: {failed}"
        ))),
        (Err(failed), Err(also)) if failed.to_string() != also.to_string() => Err(Error::failed(
            format!("neither the tasks nor the reviews synced: {failed}, and {also}"),
        )),
        (Err(failed), _) | (_, Err(failed)) => Err(failed),
    }
}

#[cfg(test)]
mod tests;
