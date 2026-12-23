//! The task stores this atm has (ATM-1181), registered by each front end's `main` with the registry its runtime opens
//! projects' stores through ([`atm_db::StoreRegistry`]): jsongit's and sidedb's, each opening from the project's
//! configuration, and the local record. jsongit's run the git they are registered with, the runtime's (the machine's
//! in a real run, a test's scripted one in the test runtime): no one else gives a store git.

use std::sync::Arc;

use atm_common::ProjectConfig;
use atm_common::project_config::STORE_KEY;
use atm_db::{JsonGitLocalRecord, JsonGitStore, LocalRecord, SidedbStore, Store};
use atm_fs::git::Git;

/// The registry a front end's `main` fills with [`register_known_stores`] and gives its runtime.
pub use atm_db::StoreRegistry;

/// The key of the store a project names none for: jsongit's, the task files.
pub const DEFAULT_STORE: &str = JsonGitStore::KEY;

/// `registry` with the stores this atm has registered, jsongit's and sidedb's, and the local record, jsongit's claims
/// store, for every store until a task's worker syncs with it (A7); jsongit's running `git`.
#[must_use]
pub fn register_known_stores(mut registry: StoreRegistry, git: &Git) -> StoreRegistry {
    let store_git = git.clone();
    registry.register(
        JsonGitStore::KEY,
        Arc::new(move |config: &ProjectConfig| {
            Ok(Box::new(JsonGitStore::open(config, &store_git)?) as Box<dyn Store>)
        }),
    );
    let record_git = git.clone();
    registry.register_local_record(Arc::new(move |config: &ProjectConfig| {
        Ok(Arc::new(JsonGitLocalRecord::open(config, &record_git)?) as Arc<dyn LocalRecord>)
    }));
    registry.register(
        SidedbStore::KEY,
        Arc::new(|config: &ProjectConfig| {
            Ok(Box::new(SidedbStore::open(config)?) as Box<dyn Store>)
        }),
    );
    registry
}

/// The key of the store `config` names (its `store`), [`DEFAULT_STORE`] when it names none.
#[must_use]
pub fn store_key(config: &ProjectConfig) -> &str {
    config.get(STORE_KEY).unwrap_or(DEFAULT_STORE)
}

#[cfg(test)]
mod tests;
