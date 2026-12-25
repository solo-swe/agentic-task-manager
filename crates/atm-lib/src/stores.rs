use atm_common::ProjectConfig;
use atm_common::project_config::STORE_KEY;

pub use atm_db::{DEFAULT_STORE, StoreRegistry, register_known_stores};

/// The key of the store `config` names (its `store`), [`DEFAULT_STORE`] when it names none.
#[must_use]
pub fn store_key(config: &ProjectConfig) -> &str {
    config.get(STORE_KEY).unwrap_or(DEFAULT_STORE)
}

#[cfg(test)]
mod tests;
