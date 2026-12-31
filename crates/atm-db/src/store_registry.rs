use std::collections::BTreeMap;
use std::sync::Arc;

use atm_common::{Actor, Error, ProjectConfig, Result};

use crate::LocalRecord;
use crate::task_store::TaskStore;

/// What opens a store of one implementation: given the project's configuration and who writes through it (none: no
/// one named), the store it says. A store that records each change's author records theirs.
pub type StoreFactory =
    Arc<dyn Fn(&ProjectConfig, Option<&Actor>) -> Result<TaskStore> + Send + Sync>;

/// What opens a project's local record (its clone's claims, ATM-1079), whatever its store: given the project's
/// configuration.
pub type LocalRecordFactory =
    Arc<dyn Fn(&ProjectConfig) -> Result<Arc<dyn LocalRecord>> + Send + Sync>;

/// A step only the user can take before a store can be used: what, and how, in words.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, specta::Type)]
#[serde(transparent)]
pub struct UserStep(String);

impl UserStep {
    /// The step `words` say.
    #[must_use]
    pub fn new(words: &str) -> Self {
        Self(words.to_string())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What a store needs before a clone can use it (ADR-022 §9): nothing, an atm build that has it, or a step only the
/// user can take. atm never installs, fetches or runs anything for a store by itself.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, specta::Type)]
#[serde(tag = "kind", content = "step", rename_all = "snake_case")]
pub enum StoreReadiness {
    Ready,
    NeedsAtm,
    NeedsUser(UserStep),
}

/// The store implementations atm can open, by key, and what opens a project's local record.
#[derive(Clone, Default)]
pub struct StoreRegistry {
    factories: BTreeMap<String, StoreFactory>,
    steps: BTreeMap<String, UserStep>,
    local_record: Option<LocalRecordFactory>,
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

    /// The store `key` names can be used only once the user has taken `step`.
    pub fn require_step(&mut self, key: &str, step: UserStep) {
        self.steps.insert(key.to_string(), step);
    }

    /// What the store `key` names needs before use: another atm when none is registered under it, the user's step
    /// when one is required, nothing otherwise.
    #[must_use]
    pub fn readiness(&self, key: &str) -> StoreReadiness {
        if !self.factories.contains_key(key) {
            return StoreReadiness::NeedsAtm;
        }
        self.steps.get(key).map_or(StoreReadiness::Ready, |step| {
            StoreReadiness::NeedsUser(step.clone())
        })
    }

    /// The store `store_key` names, opened by its factory with `store_params`, the project's configuration, writing as
    /// `author`.
    ///
    /// # Errors
    /// `Invalid` for a key no implementation is registered under, naming those that are; what the factory refuses.
    pub fn open_store(
        &self,
        store_key: &str,
        store_params: &ProjectConfig,
        author: Option<&Actor>,
    ) -> Result<TaskStore> {
        let factory = self.factories.get(store_key).ok_or_else(|| {
            let known: Vec<&str> = self.keys().collect();
            Error::Invalid(format!(
                "the store {store_key:?} isn't one atm knows ({})",
                known.join(", ")
            ))
        })?;
        factory(store_params, author)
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
