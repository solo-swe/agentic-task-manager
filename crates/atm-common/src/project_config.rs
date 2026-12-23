//! A project's configuration (ADR-013 §5, ATM-929): `key = value`s, as its config file has them, and where the project
//! is, which whoever opens it adds (the file scheme: the folder it found). The same for everyone working on the project.
//! Each part's factory reads its own key and says what its value may be: atm-db the store (`store`), atm-vcs the version
//! control (`vcs`), atm-review the review store (`reviews`); a key left out is that part's default.
//!
//! ```text
//! store = json-git
//! # store = sidedb, and store.database = atm, store.sync_interval = 60 (ADR-017)
//! vcs = git
//! reviews = folder
//! # reviews = sidedb, and reviews.database = atm-reviews, reviews.sync_interval = 60 (ADR-017 §1)
//! ```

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
/// The keys a project's config file may have.
pub const FILE_KEYS: [&str; 7] = [
    STORE_KEY,
    STORE_DATABASE_KEY,
    STORE_SYNC_INTERVAL_KEY,
    VCS_KEY,
    REVIEWS_KEY,
    REVIEWS_DATABASE_KEY,
    REVIEWS_SYNC_INTERVAL_KEY,
];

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
