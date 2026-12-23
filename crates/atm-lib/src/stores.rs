//! The task stores this atm has (ATM-1181), registered by each front end's `main` with the registry its runtime opens
//! projects' stores through ([`atm_db::StoreRegistry`]): jsongit's and sidedb's, each opening from the project's
//! configuration alone (jsongit runs the machine's git itself).

use std::sync::Arc;

use atm_common::ProjectConfig;
use atm_common::project_config::STORE_KEY;
use atm_db::{JsonGitStore, SidedbStore, Store};

/// The registry a front end's `main` fills with [`register_known_stores`] and gives its runtime.
pub use atm_db::StoreRegistry;

/// The key of the store a project names none for: jsongit's, the task files.
pub const DEFAULT_STORE: &str = JsonGitStore::KEY;

/// `registry` with the stores this atm has registered: jsongit's and sidedb's.
#[must_use]
pub fn register_known_stores(mut registry: StoreRegistry) -> StoreRegistry {
    registry.register(
        JsonGitStore::KEY,
        Arc::new(|config: &ProjectConfig| {
            Ok(Box::new(JsonGitStore::open(config)?) as Box<dyn Store>)
        }),
    );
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
