//! `atm sync` (ADR-017 §6, ATM-1082): push the project's changes and pull others' now, for a store that syncs itself.
//! Otherwise sidedb syncs on its own schedule: in the service's change feed ([`follow_listed`]), and after a command's
//! write when one is due.

use std::sync::Arc;

use atm_common::Result;
pub use atm_db::SyncSummary;
use atm_db::open::StoreKind;

use crate::project::Project;
use crate::runtime::AtmRuntime;
use crate::{OnChange, Subscription};

/// What a sync of the project's task data did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "sync", rename_all = "snake_case")]
pub enum SyncOutcome {
    /// Its store synced: what came in and went out.
    Synced(SyncSummary),
    /// Its store doesn't sync itself: its task files travel with git (a pull, a push).
    WithGit,
}

/// Sync the project's task data now.
///
/// # Errors
/// No task data, no remote to sync with, or the remote failed.
pub fn sync(project: &mut Project) -> Result<SyncOutcome> {
    match project.store_mut().sync() {
        Some(summary) => summary.map(SyncOutcome::Synced),
        None => Ok(SyncOutcome::WithGit),
    }
}

/// Follow the change feed of each project on sidedb that the workspaces list now, until the subscription is dropped:
/// the feed syncs whenever the replica's schedule says one is due, so following it is the background sync (`atm
/// service`). A project that can't be opened, or whose store is files in git, is left out; `on_change` is told of each
/// change the feeds bring.
pub fn follow_listed(runtime: &AtmRuntime, on_change: &OnChange) -> Subscription {
    let workspaces = runtime.workspaces();
    let mut followed = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for id in workspaces.ids() {
        let Some(workspace) = workspaces.get(&id) else {
            continue;
        };
        for entry in workspace.entries() {
            let Ok(project) = workspace.project(&entry) else {
                continue;
            };
            // Once each, whichever workspaces list it
            let on_sidedb = matches!(StoreKind::of(project.config()), Ok(StoreKind::Sidedb));
            if !on_sidedb || !seen.insert(project.config().root()) {
                continue;
            }
            if let Ok(feed) = project.store().subscribe(Arc::clone(on_change)) {
                followed.push(feed);
            }
        }
    }
    Subscription::merged(followed)
}

#[cfg(test)]
mod integration_tests;
#[cfg(test)]
mod tests;
