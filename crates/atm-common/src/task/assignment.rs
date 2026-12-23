//! Who is on a task (ADR-017 §4, ATM-1085): its owner, the person answerable for it, and its worker, who works on it
//! now, an agent session or a person; and the worker's heartbeat, when it was last seen. They inform and never refuse:
//! the loop skips a task with a live worker other than itself, and taking a task with one takes it over.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{Actor, Instant};

/// A worker counts as gone this long after its last heartbeat (ADR-017 §4).
pub const WORKER_GONE_AFTER: Duration = Duration::from_mins(30);

/// A heartbeat is renewed once it is this old: by the worker's commands, and by its running review watch.
pub const BEAT_EVERY: Duration = Duration::from_mins(10);

/// A watch's heartbeat says its worker listens for this long: a running watch renews it every [`BEAT_EVERY`].
pub const LISTENING_FOR: Duration = Duration::from_mins(15);

/// Someone on a task, and since when: its owner or its worker. Two takes made apart keep the earlier (sidedb's rule).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct Assignment {
    who: Actor,
    since: Instant,
}

impl Assignment {
    #[must_use]
    pub fn new(who: Actor, since: Instant) -> Self {
        Self { who, since }
    }

    #[must_use]
    pub fn who(&self) -> &Actor {
        &self.who
    }

    #[must_use]
    pub fn since(&self) -> Instant {
        self.since
    }
}

/// What renewed a heartbeat: one of the worker's commands, or its running review watch, which says it listens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum HeartbeatSource {
    Command,
    Watch,
}

/// When a task's worker was last seen, and by what. Kept by a store that can carry it in time (sidedb); `json-git`
/// keeps it on the machine, never in `tasks.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct Heartbeat {
    at: Instant,
    from: HeartbeatSource,
}

impl Heartbeat {
    #[must_use]
    pub fn new(at: Instant, from: HeartbeatSource) -> Self {
        Self { at, from }
    }

    #[must_use]
    pub fn at(&self) -> Instant {
        self.at
    }

    #[must_use]
    pub fn from(&self) -> HeartbeatSource {
        self.from
    }

    /// Whether `from` renews it at `now`: once it is [`BEAT_EVERY`] old; a watch at once over a command's (it says its
    /// worker listens from then), a command never over a watch's still listening (the watch renews that first).
    #[must_use]
    pub fn due_at(&self, now: Instant, from: HeartbeatSource) -> bool {
        let old = now
            .duration_since(self.at)
            .is_some_and(|age| age >= BEAT_EVERY);
        match from {
            HeartbeatSource::Watch => old || self.from != HeartbeatSource::Watch,
            HeartbeatSource::Command => old && !self.listening_at(now),
        }
    }

    /// Whether its worker is still there at `now`: seen within [`WORKER_GONE_AFTER`]. One dated later than now (another
    /// machine's clock ahead) counts within as far ahead, never further: a heartbeat dated years ahead holds no task.
    #[must_use]
    pub fn alive_at(&self, now: Instant) -> bool {
        let gone = WORKER_GONE_AFTER;
        match now.duration_since(self.at) {
            Some(ago) => ago < gone,
            None => self
                .at
                .duration_since(now)
                .is_some_and(|ahead| ahead < gone),
        }
    }

    /// Whether its worker listens for its reviews at `now`: a watch renewed it within [`LISTENING_FOR`].
    #[must_use]
    pub fn listening_at(&self, now: Instant) -> bool {
        // One dated ahead, as `alive_at`: within as far ahead
        let within = match now.duration_since(self.at) {
            Some(ago) => ago < LISTENING_FOR,
            None => self
                .at
                .duration_since(now)
                .is_some_and(|ahead| ahead < LISTENING_FOR),
        };
        self.from == HeartbeatSource::Watch && within
    }
}

#[cfg(test)]
mod tests;
