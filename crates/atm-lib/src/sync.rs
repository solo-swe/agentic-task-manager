use atm_common::project_config::ProjectStores;
use atm_common::sync_status::{SyncOutcome, SyncUrgency};
use atm_common::{Error, Result};

use crate::project::Project;
use crate::store_switch::StoreSwitch;

/// What a sync did: each of the project's stores answers in its own words, the stores the clone followed the upstream
/// into first, if it did, and the switch it can't follow yet, if there is one ([`sync_with_upstream`]).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct SyncReport {
    pub tasks: SyncOutcome,
    pub reviews: SyncOutcome,
    pub followed: Option<ProjectStores>,
    pub waiting: Option<StoreSwitch>,
}

/// A step of a sync, in the order a sync takes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncStep {
    /// Whether the project moved to other stores upstream, followed when it did.
    Upstream,
    Tasks,
    Reviews,
}

/// Whoever watches a sync: told as each step starts and ends. `()` watches nothing.
pub trait SyncProgress {
    fn started(&self, step: SyncStep);
    fn finished(&self, step: SyncStep);
}

impl SyncProgress for () {
    fn started(&self, _: SyncStep) {}
    fn finished(&self, _: SyncStep) {}
}

fn step<T>(progress: &dyn SyncProgress, step: SyncStep, run: impl FnOnce() -> T) -> T {
    progress.started(step);
    let done = run();
    progress.finished(step);
    done
}

/// `atm sync`: a store switch the upstream made followed first ([`crate::store_switch::follow_upstream`]), then the
/// project's stores synced now, on the stores it followed into when it did, each step told to `progress`.
///
/// # Errors
/// What following refuses; a store's sync failed.
pub fn sync_with_upstream(project: &Project, progress: &dyn SyncProgress) -> Result<SyncReport> {
    let followed = step(progress, SyncStep::Upstream, || {
        crate::store_switch::follow_upstream(project)
    })?;
    let reopened = match (&followed, project.root()) {
        (Some(_), Some(root)) => Some(
            project
                .runtime()
                .open_project(&atm_common::ProjectAddress::of_folder(root))?,
        ),
        _ => None,
    };
    let synced = reopened.as_ref().unwrap_or(project);
    let mut report = sync(synced, SyncUrgency::Now, progress)?;
    report.followed = followed;
    report.waiting = synced.store_switch();
    Ok(report)
}

/// `project`'s stores synced with their remotes as `urgency` says, as each does it: now (`atm sync`), or only those
/// due (after a command), each told to `progress`. Each store is synced whatever the other's sync does.
///
/// # Errors
/// A store's sync failed (offline, the remote refused): what each store did, the one that synced named.
pub fn sync(
    project: &Project,
    urgency: SyncUrgency,
    progress: &dyn SyncProgress,
) -> Result<SyncReport> {
    let tasks = step(progress, SyncStep::Tasks, || {
        project.store().replica().sync(urgency)
    });
    let reviews = step(progress, SyncStep::Reviews, || {
        project
            .review_store()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .sync(urgency)
    });
    if matches!(tasks, Ok(SyncOutcome::Synced)) || matches!(reviews, Ok(SyncOutcome::Synced)) {
        crate::store_switch::record_first_sync(project)?;
    }
    report_of(tasks, reviews)
}

fn report_of(tasks: Result<SyncOutcome>, reviews: Result<SyncOutcome>) -> Result<SyncReport> {
    match (tasks, reviews) {
        (Ok(tasks), Ok(reviews)) => Ok(SyncReport {
            tasks,
            reviews,
            followed: None,
            waiting: None,
        }),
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
