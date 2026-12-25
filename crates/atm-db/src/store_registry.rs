use std::collections::BTreeMap;
use std::sync::Arc;

use atm_common::project_config::StoreSyncing;
use atm_common::{Error, ProjectConfig, Result};

use crate::{LocalRecord, Store};

/// What opens a store of one implementation: given the project's configuration, the store it says.
pub type StoreFactory = Arc<dyn Fn(&ProjectConfig) -> Result<Box<dyn Store>> + Send + Sync>;

/// What opens a project's local record (its clone's claims, ATM-1079), whatever its store: given the project's
/// configuration.
pub type LocalRecordFactory =
    Arc<dyn Fn(&ProjectConfig) -> Result<Arc<dyn LocalRecord>> + Send + Sync>;

/// The store implementations atm can open, by key, what opens a project's local record, and when the stores it opens
/// sync.
#[derive(Clone, Default)]
pub struct StoreRegistry {
    factories: BTreeMap<String, StoreFactory>,
    local_record: Option<LocalRecordFactory>,
    syncing: StoreSyncing,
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

    /// The same, the stores it opens syncing as `syncing` says.
    #[must_use]
    pub fn syncing(mut self, syncing: StoreSyncing) -> Self {
        self.syncing = syncing;
        self
    }

    /// When the stores it opens sync.
    #[must_use]
    pub fn store_syncing(&self) -> StoreSyncing {
        self.syncing
    }

    /// A project's local record is opened by `factory` from now on.
    pub fn register_local_record(&mut self, factory: LocalRecordFactory) {
        self.local_record = Some(factory);
    }

    /// The local record of the project `config` says, opened by the factory registered for it.
    ///
    /// # Errors
    /// `Invalid` when none is registered; what the factory refuses.
    pub fn open_local_record(&self, config: &ProjectConfig) -> Result<Arc<dyn LocalRecord>> {
        let factory = self.local_record.as_ref().ok_or_else(|| {
            Error::Invalid("atm has no local record to open a project with".into())
        })?;
        factory(config)
    }
}

#[cfg(test)]
mod tests;
