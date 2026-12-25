pub mod feed;
pub mod lines;
pub mod scalar;

use std::time::Duration;

use atm_common::project_config::StoreSyncing;
use atm_common::{Error, ProjectConfig, Result};
use sidedb::{Database, LoroSqliteDatabase, Repository, Settings, SyncControl};

/// The name of a sidedb database, in a clone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatabaseName(String);

impl DatabaseName {
    /// The database `name` names; `default` for none or an empty name.
    #[must_use]
    pub fn or(name: Option<&str>, default: &str) -> Self {
        Self(
            name.filter(|n| !n.trim().is_empty())
                .unwrap_or(default)
                .trim()
                .to_string(),
        )
    }

    /// Its text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The database `name` of `repo`, its handle syncing as `syncing` says: on sidedb's schedule, or only when asked
/// (`sync()`), never on a write, a followed feed or its drop.
///
/// # Errors
/// No such database, or one that can't be opened.
pub fn open_database<R: Repository<Database = LoroSqliteDatabase>>(
    repo: &R,
    name: &DatabaseName,
    syncing: StoreSyncing,
) -> sidedb::Result<LoroSqliteDatabase> {
    match syncing {
        StoreSyncing::OnSchedule => repo.database(name.as_str()),
        StoreSyncing::WhenAsked => repo
            .database_with(name.as_str())
            .sync(SyncControl::Manual)
            .build(),
    }
}

const DEFAULT_BACKOFF_CAP: Duration = Duration::from_mins(15);

/// How often a sidedb store syncs on this machine (its `sync_interval` key, ADR-017 §6): the replica's schedule, kept
/// by sidedb per replica and never synced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncInterval(Duration);

impl SyncInterval {
    /// The interval `text` gives, in whole seconds.
    ///
    /// # Errors
    /// `Invalid` for text that isn't a whole number of seconds, or one shorter than sidedb's shortest interval.
    pub fn parse(text: &str) -> Result<Self> {
        let shortest = sidedb::SyncPolicy::MIN_INTERVAL;
        let interval = text
            .trim()
            .parse::<u64>()
            .map(Duration::from_secs)
            .map_err(|_| Error::Invalid(format!("{text:?} isn't a whole number of seconds")))?;
        if interval < shortest {
            return Err(Error::Invalid(format!(
                "{text:?} is shorter than sidedb's shortest interval, {} s",
                shortest.as_secs()
            )));
        }
        Ok(Self(interval))
    }

    /// The interval `config` sets under `key`: none when it sets none, or a value that isn't one, read as missing
    /// (`atm doctor` names it, [`SyncInterval::problem`]).
    #[must_use]
    pub fn of(config: &ProjectConfig, key: &str) -> Option<Self> {
        Self::parse(config.get(key)?).ok()
    }

    /// What is wrong with the interval `config` sets under `key`, in `atm doctor`'s words; none when it sets none or a
    /// good one.
    #[must_use]
    pub fn problem(config: &ProjectConfig, key: &str) -> Option<String> {
        Self::parse(config.get(key)?)
            .err()
            .map(|e| format!("{key}: {e}"))
    }

    /// Its length.
    #[must_use]
    pub fn duration(self) -> Duration {
        self.0
    }

    /// The settings that put a replica on it: its interval, and a backoff cap no shorter than it. sidedb refuses an
    /// interval longer than the cap (15 minutes unless set, its `SyncPolicy::backoff_cap`), so a longer interval raises
    /// the cap with it; a shorter one keeps sidedb's (ATM-1275).
    #[must_use]
    pub fn settings(self) -> Settings {
        Settings::new()
            .sync_every(self.0)
            .backoff_cap(self.0.max(DEFAULT_BACKOFF_CAP))
    }

    /// Put the replica of `db` on it. A replica that can't take it (read-only) keeps its own: the schedule only says
    /// when syncs run, and never stops a command.
    pub fn schedule(interval: Option<Self>, db: &LoroSqliteDatabase) {
        if let Some(interval) = interval {
            let _ = db.update(&interval.settings());
        }
    }
}

#[cfg(test)]
mod tests {
    use atm_common::{ConfigValues, ProjectConfig};
    use sidedb::{Database, InMemoryRepository, Repository};

    use super::{DatabaseName, SyncInterval};

    #[test]
    fn a_sync_interval_is_whole_seconds_no_shorter_than_sidedbs_shortest() {
        let shortest = sidedb::SyncPolicy::MIN_INTERVAL.as_secs();
        for good in [shortest.to_string(), "300".into(), " 3600 ".into()] {
            let interval = SyncInterval::parse(&good).unwrap();
            assert_eq!(
                interval.duration().as_secs(),
                good.trim().parse::<u64>().unwrap()
            );
        }
        let too_short = (shortest.saturating_sub(1)).to_string();
        for bad in ["", "soon", "1.5", "-60", "60s", too_short.as_str()] {
            assert!(SyncInterval::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_configurations_interval_is_read_by_its_key_and_a_bad_one_named() {
        let key = "store.sync_interval";
        let of = |value: Option<&str>| {
            let values: Vec<(&str, &str)> = value.map(|v| (key, v)).into_iter().collect();
            ProjectConfig::of(ConfigValues::of(&values).unwrap())
        };
        let odd = of(Some("soon"));
        assert_eq!(SyncInterval::of(&odd, key), None);
        assert!(SyncInterval::problem(&odd, key).is_some_and(|p| p.starts_with(key)));
        let good = of(Some("300"));
        assert_eq!(
            SyncInterval::of(&good, key).map(|i| i.duration().as_secs()),
            Some(300)
        );
        assert_eq!(SyncInterval::problem(&good, key), None);
        assert_eq!(SyncInterval::problem(&of(None), key), None);
    }

    #[test]
    fn a_replica_is_put_on_its_interval() {
        let repo = InMemoryRepository::new();
        let db = repo.create("notes").unwrap();
        SyncInterval::schedule(None, &db);
        SyncInterval::schedule(Some(SyncInterval::parse("300").unwrap()), &db);
    }

    #[test]
    fn sidedb_takes_an_interval_at_and_past_its_default_backoff_cap() {
        let repo = InMemoryRepository::new();
        let db = repo.create("notes").unwrap();
        let shortest = sidedb::SyncPolicy::MIN_INTERVAL.as_secs().to_string();
        for seconds in [shortest.as_str(), "300", "900", "901", "3600", "86400"] {
            let interval = SyncInterval::parse(seconds).unwrap();
            assert!(db.update(&interval.settings()).is_ok(), "{seconds} s");
        }
        let fresh = repo.create("other").unwrap();
        let alone = sidedb::Settings::new().sync_every(std::time::Duration::from_secs(3600));
        assert!(
            fresh.update(&alone).is_err(),
            "sidedb refuses it without the cap"
        );
    }

    #[test]
    fn a_database_is_the_one_named_or_the_default_for_none() {
        for (name, kept) in [
            (Some(" x "), "x"),
            (Some(" "), "atm"),
            (Some(""), "atm"),
            (None, "atm"),
        ] {
            assert_eq!(DatabaseName::or(name, "atm").as_str(), kept, "{name:?}");
        }
    }
}
