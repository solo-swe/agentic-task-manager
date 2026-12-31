use std::path::{Path, PathBuf};

use crate::ConfigValues;

/// The key naming the project's store.
pub const STORE_KEY: &str = "store";
/// The key naming the sidedb database a `sidedb` store keeps the project in (ADR-017 §2): `atm` when left out.
pub const STORE_DATABASE_KEY: &str = "store.database";
/// The key setting how often a `sidedb` store syncs on this machine, in whole seconds (ADR-017 §6, ATM-1082): sidedb's
/// own schedule (a minute) when left out.
pub const STORE_SYNC_INTERVAL_KEY: &str = "store.sync_interval";
/// The key naming the project's version control.
pub const VCS_KEY: &str = "vcs";
/// The key naming the project's review store.
pub const REVIEWS_KEY: &str = "reviews";
/// The key naming the sidedb database a `sidedb` review store keeps the project's reviews in (ADR-017 §1, ATM-1084):
/// `atm-reviews` when left out.
pub const REVIEWS_DATABASE_KEY: &str = "reviews.database";
/// The key setting how often a `sidedb` review store syncs on this machine, in whole seconds: sidedb's own schedule
/// when left out.
pub const REVIEWS_SYNC_INTERVAL_KEY: &str = "reviews.sync_interval";
/// The key saying where the project is: its working copy's top folder. Its opener sets it; a config file doesn't.
pub const ROOT_KEY: &str = "root";
/// The key naming which of its store's projects the project is, by its ID: needed only where the store holds more
/// than one.
pub const PROJECT_KEY: &str = "project";
/// The keys a project's config file may have.
pub const FILE_KEYS: [&str; 8] = [
    PROJECT_KEY,
    STORE_KEY,
    STORE_DATABASE_KEY,
    STORE_SYNC_INTERVAL_KEY,
    VCS_KEY,
    REVIEWS_KEY,
    REVIEWS_DATABASE_KEY,
    REVIEWS_SYNC_INTERVAL_KEY,
];

/// The two stores a project's data is kept in, by their keys: its task store's and its review store's.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProjectStores {
    pub store: String,
    pub reviews: String,
}

impl ProjectStores {
    /// `config` naming these stores.
    #[must_use]
    pub fn applied_to(&self, config: &ProjectConfig) -> ProjectConfig {
        config
            .clone()
            .with(STORE_KEY, &self.store)
            .with(REVIEWS_KEY, &self.reviews)
    }
}

/// Where a clone's data is (ADR-022 §8), kept on its machine alone: the stores it is in, and while the clone follows a
/// switch it hasn't pulled yet, the stores its checked-out configuration still names.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DataLocation {
    pub stores: ProjectStores,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until_pulled: Option<ProjectStores>,
}

/// A project's configuration: keys and their values.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectConfig(ConfigValues);

impl ProjectConfig {
    /// The configuration these values say.
    #[must_use]
    pub fn of(values: ConfigValues) -> Self {
        Self(values)
    }

    /// Key `key`'s value, if it is set.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key)
    }

    /// The same, `key` set to `value`.
    ///
    /// # Panics
    /// `key` isn't a configuration key: the caller's constant is wrong.
    #[must_use]
    pub fn with(self, key: &'static str, value: &str) -> Self {
        Self(self.0.with(key, value))
    }

    /// The same, the project at `root`.
    #[must_use]
    pub fn at(self, root: &Path) -> Self {
        self.with(ROOT_KEY, &root.to_string_lossy())
    }

    /// Where the project is: its working copy's top folder; none for a project nowhere on disk.
    #[must_use]
    pub fn root(&self) -> Option<PathBuf> {
        self.get(ROOT_KEY).map(PathBuf::from)
    }

    /// The keys its file has that this atm doesn't know (a newer atm's, or a typo), for `atm doctor` to name.
    #[must_use]
    pub fn unknown_keys(&self) -> Vec<String> {
        self.0
            .unknown_keys(&FILE_KEYS)
            .into_iter()
            .filter(|key| key != ROOT_KEY)
            .collect()
    }
}

#[cfg(test)]
mod tests;
