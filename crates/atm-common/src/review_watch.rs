//! What an agent's review watch keeps between watches (ATM-624, ATM-642, ATM-708): where it was, and when atm last
//! reminded the agent that none ran. Kept by atm-db's `WatchStore`; how a watch reads and moves them is atm-lib's.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::Instant;
use crate::review::{ReviewRef, Status};

/// Where a watch was (ATM-624): every comment it told or passed over, and each review's status as it last saw it. The
/// next watch starts from there, so what came while none was watching is told, once: a harness may end a watch at any
/// time (Claude Code's after 5 minutes).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchCursor {
    pub seen: Vec<String>,
    pub statuses: HashMap<String, Status>,
    /// When it was written, on the runtime's clock, which stamps the reviews too (ATM-953); an older atm's cursor
    /// has none, and its store says when it was kept instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub written: Option<Instant>,
}

/// Which of an agent's cursors on a project: its watch's, or its inbox's (ATM-708), what it has read of what was told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WatchReader {
    Watch,
    Inbox,
}

/// When atm last reminded the agent that it wasn't watching, and what had changed then. `at` is kept in seconds since
/// 1970, as it has always been kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchReminder {
    at: i64,
    pub changed: Vec<ReviewRef>,
    /// The open reviews no one listens to that atm has named to the agent (ATM-1157): each once, as the agent's
    /// identity is its session's. Kept apart from `at`, which only the reminder to watch moves.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub orphans_named: Vec<ReviewRef>,
}

impl WatchReminder {
    #[must_use]
    pub fn new(at: Instant, changed: Vec<ReviewRef>) -> Self {
        Self {
            at: at.unix_seconds(),
            changed,
            orphans_named: Vec::new(),
        }
    }

    #[must_use]
    pub fn at(&self) -> Instant {
        Instant::from_unix_seconds(self.at)
    }
}

#[cfg(test)]
mod tests;
