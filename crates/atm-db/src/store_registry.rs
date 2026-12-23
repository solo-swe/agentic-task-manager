//! The task stores atm can open, each by the key a project's configuration names it by (ATM-1181): an implementation
//! registers a factory under its key, and [`StoreRegistry::open_store`] opens the one a project names, given the
//! project's configuration, which the implementation alone reads (a file name, a database, a sync interval). The
//! registry knows none of them: each front end's `main` registers those atm has (atm-lib's `register_known_stores`).

use std::collections::BTreeMap;
use std::sync::Arc;

use atm_common::{Error, ProjectConfig, Result};

use crate::Store;

/// What opens a store of one implementation: given the project's configuration, the store it says.
pub type StoreFactory = Arc<dyn Fn(&ProjectConfig) -> Result<Box<dyn Store>> + Send + Sync>;

/// The store implementations atm can open, by key.
#[derive(Clone, Default)]
pub struct StoreRegistry {
    factories: BTreeMap<String, StoreFactory>,
}

impl std::fmt::Debug for StoreRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StoreRegistry")
            .field("keys", &self.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl StoreRegistry {
    /// The stores `key` names are opened by `factory` from now on (in place of one registered under it before).
    pub fn register(&mut self, key: &str, factory: StoreFactory) {
        self.factories.insert(key.to_string(), factory);
    }

    /// The keys registered, in order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.factories.keys().map(String::as_str)
    }

    /// The store `store_key` names, opened by its factory with `store_params`, the project's configuration.
    ///
    /// # Errors
    /// `Invalid` for a key no implementation is registered under, naming those that are; what the factory refuses.
    pub fn open_store(
        &self,
        store_key: &str,
        store_params: &ProjectConfig,
    ) -> Result<Box<dyn Store>> {
        let factory = self.factories.get(store_key).ok_or_else(|| {
            let known: Vec<&str> = self.keys().collect();
            Error::Invalid(format!(
                "the store {store_key:?} isn't one atm knows ({})",
                known.join(", ")
            ))
        })?;
        factory(store_params)
    }
}

#[cfg(test)]
mod tests;
