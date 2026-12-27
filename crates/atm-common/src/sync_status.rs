use serde::Serialize;

use crate::Instant;

/// What the store records of its syncing, as of its last sync, and where that leaves it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct SyncStatus {
    pub state: SyncState,
    /// When a sync last worked: none before the first.
    pub last_success: Option<Instant>,
    /// The latest sync that failed, kept after a later one works.
    pub last_failure: Option<SyncFailure>,
    pub writes: WriteQueue,
}

/// A sync that failed: when, and what the remote or the transport said (offline, a push refused, …).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct SyncFailure {
    pub at: Instant,
    pub message: String,
}

/// The writes this replica holds that no sync has sent yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum WriteQueue {
    /// Every write has gone out.
    Empty,
    /// Some wait for the next sync that works.
    Waiting,
}

/// Where syncing stands, as the sync line says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum SyncState {
    /// The last sync worked: no failure since the last success.
    Synced,
    /// The last sync failed: a failure later than the last success, or one with no success ever.
    Offline,
    /// The last sync failed because the remote refuses to hold the store's data: no later sync works there.
    Refused,
    /// No sync has run yet, worked or failed.
    NeverSynced,
}

/// What a failed sync's failure was, as the store tells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncFailureKind {
    /// The remote refuses to hold the store's data, whatever the next sync does.
    Refused,
    /// Anything else: the remote out of reach, a push that lost a race; a later sync may work.
    Other,
}

/// What a store did when asked to sync, in its own words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", content = "why", rename_all = "snake_case")]
pub enum SyncOutcome {
    Synced,
    NothingToSync(&'static str),
}

/// A time as the store records it: milliseconds since 1970-01-01T00:00:00Z, finer than an [`Instant`], so that two
/// syncs in one second are still told apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SyncTime(i64);

impl SyncTime {
    #[must_use]
    pub const fn from_unix_millis(millis: i64) -> Self {
        Self(millis)
    }
}

impl SyncStatus {
    /// The status of a replica whose last sync worked at `last_success` and whose latest failure was `last_failure`
    /// (when, what was said, and its kind): offline when that failure is later than the last success (Hakan,
    /// ATM-1215), refused when it was the remote refusing the data (ATM-1372).
    #[must_use]
    pub fn of(
        last_success: Option<SyncTime>,
        last_failure: Option<(SyncTime, String, SyncFailureKind)>,
        writes: WriteQueue,
    ) -> Self {
        let failing = |kind: SyncFailureKind| match kind {
            SyncFailureKind::Refused => SyncState::Refused,
            SyncFailureKind::Other => SyncState::Offline,
        };
        let state = match (last_success, &last_failure) {
            (None, None) => SyncState::NeverSynced,
            (None, Some((_, _, kind))) => failing(*kind),
            (Some(success), Some((failed, _, kind))) if *failed > success => failing(*kind),
            (Some(_), _) => SyncState::Synced,
        };
        Self {
            state,
            last_success: last_success.map(|t| Instant::from_unix_millis(t.0)),
            last_failure: last_failure.map(|(at, message, _)| SyncFailure {
                at: Instant::from_unix_millis(at.0),
                message,
            }),
            writes,
        }
    }
}

#[cfg(test)]
mod tests;
