//! A project's task data in memory that every open of the project shares (ADR-013 §5, the `memory` scheme), as the
//! opens of a file store share its files: an open reads what the data is when it opens (as a file store reads its
//! files once), a change is made on the data as it is then and is what the next open reads, and each subscription is
//! told of every open's writes.

use std::path::Path;
use std::sync::{Arc, Mutex};

use atm_common::{ProjectRecord, Result, Task, Vocabulary};

use super::{Listeners, MemoryStore, lock};
use crate::interface::Store;
use crate::stamp::StoreStamp;
use crate::subscription::{OnChange, Subscription};
use crate::working::ChangeData;

/// One project's task data in memory, the same for every open of it.
#[derive(Clone)]
pub struct SharedMemoryStore {
    data: Arc<Mutex<MemoryStore>>,
    /// Told after each write, once the data's lock is let go: a subscriber may open the project again
    listeners: Arc<Listeners>,
}

impl SharedMemoryStore {
    /// `store`'s data, to be shared from now on.
    #[must_use]
    pub fn new(store: MemoryStore) -> Self {
        Self {
            data: Arc::new(Mutex::new(store)),
            listeners: Arc::new(Listeners::default()),
        }
    }

    /// The data opened: a store reading it as it is now, whose changes are made on it.
    #[must_use]
    pub fn open(&self) -> Box<dyn Store> {
        Box::new(MemoryStoreOpening {
            snapshot: lock(&self.data).clone(),
            shared: self.clone(),
        })
    }

    /// `write` made on the data as it is now; then this opening reads the data as written, and the subscriptions are
    /// told when anything was.
    fn write(
        &self,
        snapshot: &mut MemoryStore,
        write: impl FnOnce(&mut MemoryStore) -> Result<()>,
    ) -> Result<()> {
        let written = {
            let mut data = lock(&self.data);
            let result = write(&mut data);
            *snapshot = data.clone();
            result
        };
        self.listeners.tell();
        written
    }
}

/// One open of a [`SharedMemoryStore`]: the data as it was when opened, and the shared data its changes are made on.
struct MemoryStoreOpening {
    snapshot: MemoryStore,
    shared: SharedMemoryStore,
}

impl Store for MemoryStoreOpening {
    fn vocabulary(&self) -> Result<&Vocabulary> {
        self.snapshot.vocabulary()
    }

    fn list_tasks(&self) -> Result<Vec<&Task>> {
        self.snapshot.list_tasks()
    }

    fn get_task(&self, id: &atm_common::TaskId) -> Result<Option<&Task>> {
        self.snapshot.get_task(id)
    }

    fn get_archived_task(&self, id: &atm_common::TaskId) -> Result<Option<&Task>> {
        self.snapshot.get_archived_task(id)
    }

    fn list_archived(&self) -> Result<Vec<&Task>> {
        self.snapshot.list_archived()
    }

    fn working_copy(&self) -> Option<&Path> {
        self.snapshot.working_copy()
    }

    fn archive_support(&self) -> crate::ArchiveSupport {
        self.snapshot.archive_support()
    }

    fn status_ids(&self) -> crate::StatusIdSupport {
        self.snapshot.status_ids()
    }

    fn task_branches(&self) -> crate::TaskBranchSupport {
        self.snapshot.task_branches()
    }

    fn record(&self) -> Result<&ProjectRecord> {
        self.snapshot.record()
    }

    fn stored_size(&self) -> crate::interface::StoredSize {
        self.snapshot.stored_size()
    }

    fn change(&mut self, change: &mut dyn FnMut(&mut ChangeData) -> Result<()>) -> Result<()> {
        let shared = self.shared.clone();
        shared.write(&mut self.snapshot, |data| data.change(change))
    }

    fn exists(&self) -> bool {
        self.snapshot.exists()
    }

    fn create(&mut self, record: &ProjectRecord) -> Result<()> {
        let shared = self.shared.clone();
        shared.write(&mut self.snapshot, |data| data.create(record))
    }

    /// What the data is made of now, not when it was opened: as a file store's stamp reads its files now
    fn stamp(&self) -> StoreStamp {
        lock(&self.shared.data).stamp()
    }

    fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        Ok(self.shared.listeners.add(on_change))
    }

    fn ready_tasks(&self) -> Option<Result<Vec<atm_common::TaskId>>> {
        self.snapshot.ready_tasks()
    }

    fn task_page(&self, query: &crate::TaskPageQuery) -> Option<Result<crate::TaskIdPage>> {
        self.snapshot.task_page(query)
    }

    fn settings_record(&self) -> Option<Result<ProjectRecord>> {
        self.snapshot.settings_record()
    }

    fn read_tasks(&self, ids: &[atm_common::TaskId]) -> Option<Result<Vec<Task>>> {
        self.snapshot.read_tasks(ids)
    }

    fn tasks_naming(&self, id: &atm_common::TaskId) -> Option<Result<Vec<Task>>> {
        self.snapshot.tasks_naming(id)
    }

    fn sprint_counts(
        &self,
    ) -> Option<Result<std::collections::BTreeMap<atm_common::SprintId, atm_common::KindCounts>>>
    {
        self.snapshot.sprint_counts()
    }

    fn sync_status(&self) -> Option<Result<atm_common::sync_status::SyncStatus>> {
        self.snapshot.sync_status()
    }

    fn clashes(&self) -> Result<Vec<atm_common::clash::FieldClash>> {
        self.snapshot.clashes()
    }

    fn task_history(
        &self,
        id: &atm_common::TaskId,
        limit: std::num::NonZeroU32,
    ) -> Option<Result<atm_common::revision_history::TaskRevisions>> {
        self.snapshot.task_history(id, limit)
    }

    fn settle(
        &mut self,
        clash: &atm_common::clash::ClashId,
        value: Option<&atm_common::clash::ClashValue>,
    ) -> Result<()> {
        let shared = self.shared.clone();
        shared.write(&mut self.snapshot, |data| data.settle(clash, value))
    }

    fn copy_tasks(&self, folder: &str) -> Vec<Task> {
        self.snapshot.copy_tasks(folder)
    }

    fn copy_store(&self, folder: &str) -> Result<Box<dyn Store>> {
        self.snapshot.copy_store(folder)
    }
}

#[cfg(test)]
mod tests;
