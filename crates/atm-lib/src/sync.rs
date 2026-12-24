//! `atm sync` (docs/git-ref-store-design.md §2.2, ADR-017): a project on sidedb synced with its remote now, its tasks
//! and its reviews, for a person or an agent who wants the others' changes, or theirs out, without waiting on sidedb's
//! schedule. A project on the task files has nothing of atm's to sync: git carries its data, pushed and pulled.

use atm_common::Result;
use atm_db::SidedbStore;
use atm_review::open::ReviewStoreKind;

use crate::project::Project;

/// What carries a project's data to its remote.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DataCarrier {
    /// sidedb's sync, which `sync` ran now (its tasks, its reviews or both are on sidedb).
    Sidedb,
    /// git: the task files and the review folders go with the project's pushes and pulls.
    Git,
}

/// Sync `project`'s stores on sidedb with the remote now; what carries its data.
///
/// # Errors
/// A configuration naming an unknown review store, or a sync that fails (no remote, offline, refused).
pub fn sync(project: &Project) -> Result<DataCarrier> {
    let config = project.config();
    let tasks = crate::stores::store_key(config) == SidedbStore::KEY;
    let reviews = ReviewStoreKind::of(config)? == ReviewStoreKind::Sidedb;
    if !tasks && !reviews {
        return Ok(DataCarrier::Git);
    }
    if tasks {
        project.store().sync()?;
    }
    if reviews {
        project
            .review_store()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .sync()?;
    }
    Ok(DataCarrier::Sidedb)
}

#[cfg(test)]
mod tests;
