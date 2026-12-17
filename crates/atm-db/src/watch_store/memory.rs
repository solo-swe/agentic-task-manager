//! What the watches keep, in memory: a test's, and a runtime's that keeps nothing.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use atm_common::Instant;
use atm_common::review_watch::{WatchCursor, WatchReader, WatchReminder};

use super::{CommitFiles, CursorChange, WatchKey, WatchStore, project_text};

/// What the watches keep, by key.
#[derive(Debug, Default)]
pub struct MemoryWatchStore {
    kept: Mutex<WatchRecords>,
}

#[derive(Debug, Default)]
struct WatchRecords {
    cursors: HashMap<(String, WatchReader), WatchCursor>,
    /// Each lease's end, by key and holder
    leases: HashMap<(String, u32), Instant>,
    reminders: HashMap<String, WatchReminder>,
    commits: HashMap<String, CommitFiles>,
}

impl MemoryWatchStore {
    fn kept(&self) -> MutexGuard<'_, WatchRecords> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl WatchStore for MemoryWatchStore {
    fn cursor(&self, key: &WatchKey, reader: WatchReader) -> Option<WatchCursor> {
        self.kept().cursors.get(&(key.text(), reader)).cloned()
    }

    fn keep_cursor(&self, key: &WatchKey, reader: WatchReader, change: CursorChange<'_>) {
        let mut kept = self.kept();
        let at = (key.text(), reader);
        let cursor = change(kept.cursors.get(&at).cloned());
        kept.cursors.insert(at, cursor);
    }

    fn renew_lease(&self, key: &WatchKey, holder: u32, until: Instant) {
        self.kept().leases.insert((key.text(), holder), until);
    }

    fn release_lease(&self, key: &WatchKey, holder: u32) {
        self.kept().leases.remove(&(key.text(), holder));
    }

    fn any_lease_holds(&self, key: &WatchKey, now: Instant) -> bool {
        let text = key.text();
        let mut kept = self.kept();
        kept.leases
            .retain(|(of, _), until| *of != text || *until > now);
        kept.leases.keys().any(|(of, _)| *of == text)
    }

    fn reminder(&self, key: &WatchKey) -> Option<WatchReminder> {
        self.kept().reminders.get(&key.text()).cloned()
    }

    fn keep_reminder(&self, key: &WatchKey, reminder: &WatchReminder) {
        self.kept().reminders.insert(key.text(), reminder.clone());
    }

    fn commit_files(&self, project: Option<&Path>) -> CommitFiles {
        self.kept()
            .commits
            .get(&project_text(project))
            .cloned()
            .unwrap_or_default()
    }

    fn keep_commit_files(&self, project: Option<&Path>, files: &CommitFiles) {
        self.kept()
            .commits
            .insert(project_text(project), files.clone());
    }
}
