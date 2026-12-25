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
/// The key saying when the project's stores sync ([`StoreSyncing`]). Its opener sets it; a config file doesn't.
pub const SYNC_KEY: &str = "sync";

/// When a project's stores sync with their remote: on their own schedule, as every write is pushed when one is due (a
/// command's, so its writes leave with it), or only when atm asks (`atm service`'s, which syncs its projects itself, so
/// no request waits on a push).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StoreSyncing {
    #[default]
    OnSchedule,
    WhenAsked,
}

impl StoreSyncing {
    const WHEN_ASKED: &'static str = "when_asked";
    const ON_SCHEDULE: &'static str = "on_schedule";

    fn of_value(value: Option<&str>) -> Self {
        match value {
            Some(Self::WHEN_ASKED) => Self::WhenAsked,
            _ => Self::OnSchedule,
        }
    }

    const fn value(self) -> &'static str {
        match self {
            Self::OnSchedule => Self::ON_SCHEDULE,
            Self::WhenAsked => Self::WHEN_ASKED,
        }
    }
}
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

    /// The same, its stores syncing as `syncing` says.
    #[must_use]
    pub fn syncing(self, syncing: StoreSyncing) -> Self {
        self.with(SYNC_KEY, syncing.value())
    }

    /// When its stores sync: on their schedule unless its opener said otherwise.
    #[must_use]
    pub fn store_syncing(&self) -> StoreSyncing {
        StoreSyncing::of_value(self.get(SYNC_KEY))
    }

    /// The keys its file has that this atm doesn't know (a newer atm's, or a typo), for `atm doctor` to name.
    #[must_use]
    pub fn unknown_keys(&self) -> Vec<String> {
        self.0
            .unknown_keys(&FILE_KEYS)
            .into_iter()
            .filter(|key| key != ROOT_KEY && key != SYNC_KEY)
            .collect()
    }
}

#[cfg(test)]
mod tests;
