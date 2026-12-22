//! A local record in memory ([`LocalRecord`], ATM-1079): the memory scheme's projects', for tests. Clones share it, as
//! every open of a memory project is the same project.

use std::sync::{Arc, Mutex};

use atm_common::{CoordinationRecord, Result, Revision};
use serde_json::{Map, Value};

use super::{Listeners, lock};
use crate::local_record::{LocalChange, LocalRecord};
use crate::subscription::{OnChange, Subscription};
use crate::working::WorkingCopy;

/// A local record held in memory: the record, the clone's working copies, and how many times it was written (its
/// revision).
#[derive(Debug, Clone, Default)]
pub struct MemoryLocalRecord(Arc<Mutex<LocalState>>);

#[derive(Debug, Default)]
struct LocalState {
    record: CoordinationRecord,
    copies: Vec<WorkingCopy>,
    writes: u64,
    listeners: Listeners,
}

impl MemoryLocalRecord {
    /// The same record, listing these working copies (a memory store's, [`crate::MemoryStore::working_copies`]).
    #[must_use]
    pub fn with_copies(self, copies: Vec<WorkingCopy>) -> Self {
        lock(&self.0).copies = copies;
        self
    }

    /// The same record, holding what a claims store's file holding `stored` would give (as read: what isn't a record
    /// reads as empty).
    #[must_use]
    pub fn with_claims(self, stored: &Map<String, Value>) -> Self {
        lock(&self.0).record =
            serde_json::from_value(Value::Object(stored.clone())).unwrap_or_default();
        self
    }
}

impl LocalRecord for MemoryLocalRecord {
    fn read(&self) -> CoordinationRecord {
        lock(&self.0).record.clone()
    }

    fn working_copies(&self) -> Vec<WorkingCopy> {
        lock(&self.0).copies.clone()
    }

    fn revision(&self) -> Option<Revision> {
        Some(Revision::counted(lock(&self.0).writes))
    }

    /// Nothing to lock: one test's project is changed by one command at a time.
    fn hold(&self) -> Result<LocalChange> {
        Ok(LocalChange::new(self.read(), None))
    }

    /// A change is kept and counted, and each subscriber told, on the writer's thread.
    fn write(&self, change: LocalChange) -> Result<()> {
        if !change.changed() {
            return Ok(());
        }
        let listeners = {
            let mut state = lock(&self.0);
            state.record = change.record;
            state.writes += 1;
            state.listeners.clone_shared()
        };
        listeners.tell();
        Ok(())
    }

    fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        Ok(lock(&self.0).listeners.add(on_change))
    }
}

#[cfg(test)]
mod tests;
