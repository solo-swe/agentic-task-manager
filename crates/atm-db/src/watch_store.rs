//! Where an agent's review watches keep what they know between watches (ATM-624, ATM-642, ATM-708): the user's own,
//! never in a project. Per project and agent ([`WatchKey`]): the watch's cursor and the inbox's, each running watch's
//! lease, and when atm last reminded the agent that none ran; per project, the files each commit changed, as git said
//! once (ATM-708). What they are is atm-common's [`WatchCursor`] and [`WatchReminder`]; how a watch reads and moves
//! them, atm-lib's.
//!
//! What a watch keeps is a help, never in its way: a store that can't keep something only means the next watch starts
//! from now, or atm reminds the agent once more.
//!
//! Its backends: files in the state folder ([`FileWatchStore`]) and memory ([`MemoryWatchStore`], for tests and a
//! runtime that keeps nothing).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use atm_common::review_watch::{WatchCursor, WatchReader, WatchReminder};
use atm_common::{Actor, Instant};

mod files;
mod memory;

pub use files::FileWatchStore;
pub use memory::MemoryWatchStore;

/// Whose watch on which project: an agent's, on the project at a folder (none, a project in memory).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchKey {
    pub project: Option<PathBuf>,
    pub agent: Actor,
}

impl WatchKey {
    /// The key as one text, what a backend files what it keeps under.
    fn text(&self) -> String {
        format!(
            "{}\u{0}{}",
            project_text(self.project.as_deref()),
            self.agent
        )
    }
}

/// A project's folder as text: none for a project in memory.
fn project_text(project: Option<&Path>) -> String {
    project.map(|p| p.display().to_string()).unwrap_or_default()
}

/// The files each commit changed (by its full ID), as git said.
pub type CommitFiles = HashMap<String, Vec<String>>;

/// A change of a cursor: it gets the one kept, if any, and gives the one to keep.
pub type CursorChange<'a> = &'a mut dyn FnMut(Option<WatchCursor>) -> WatchCursor;

/// What an agent's review watches keep, somewhere.
pub trait WatchStore: Send + Sync {
    /// `reader`'s cursor for `key`, with when it was written (an older atm's, when it was kept); none when there is
    /// none, or it can't be read.
    fn cursor(&self, key: &WatchKey, reader: WatchReader) -> Option<WatchCursor>;

    /// Keep the cursor `change` makes of the one kept, in one step no other change interleaves with (two watches of
    /// the agent at once, ATM-663, R12).
    fn keep_cursor(&self, key: &WatchKey, reader: WatchReader, change: CursorChange<'_>);

    /// A running watch's lease (ATM-642), its holder's (one per watch: its process), known to run until `until`.
    fn renew_lease(&self, key: &WatchKey, holder: u32, until: Instant);

    /// The lease of `holder`'s watch, which ended.
    fn release_lease(&self, key: &WatchKey, holder: u32);

    /// Whether any watch of `key` holds its lease at `now`. Leases that ran out are dropped on the way: their watches
    /// were killed.
    fn any_lease_holds(&self, key: &WatchKey, now: Instant) -> bool;

    /// When atm last reminded the agent that it wasn't watching; none when it hasn't, or that can't be read.
    fn reminder(&self, key: &WatchKey) -> Option<WatchReminder>;

    /// Keep when atm reminded the agent.
    fn keep_reminder(&self, key: &WatchKey, reminder: &WatchReminder);

    /// The files each commit of the project at `project` changed, as known; none when that can't be read.
    fn commit_files(&self, project: Option<&Path>) -> CommitFiles;

    /// Keep the files each commit of the project at `project` changed.
    fn keep_commit_files(&self, project: Option<&Path>, files: &CommitFiles);
}

/// Whether a lease reading `text` (its end, in seconds since 1970) still holds at `now`.
pub(crate) fn holds(text: Option<&str>, now: Instant) -> bool {
    text.and_then(|t| t.trim().parse::<i64>().ok())
        .is_some_and(|until| Instant::from_unix_seconds(until) > now)
}

#[cfg(test)]
mod tests;
