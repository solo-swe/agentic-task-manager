use std::path::Path;
use std::sync::{Arc, Mutex};

use atm_common::{ProjectRecord, Result, Task, Vocabulary};

use super::{Listeners, MemoryStore, lock};
use crate::interface::Store;
use crate::stamp::StoreStamp;
use crate::subscription::{OnChange, Subscription};

/// One project's task data in memory, the same for every open of it.
#[derive(Clone)]
pub struct SharedMemoryStore {
    data: Arc<Mutex<MemoryStore>>,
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

    fn here(&self) -> crate::working::WorkLocation {
        self.snapshot.here()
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

    fn write_changes(
        &mut self,
        changes: &mut dyn FnMut() -> Result<crate::ChangeSet>,
    ) -> Result<()> {
        let shared = self.shared.clone();
        shared.write(&mut self.snapshot, |data| data.write_changes(changes))
    }

    fn exists(&self) -> bool {
        self.snapshot.exists()
    }

    fn create(&mut self, record: &ProjectRecord) -> Result<()> {
        let shared = self.shared.clone();
        shared.write(&mut self.snapshot, |data| data.create(record))
    }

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

    fn tasks_numbered(&self, number: u64) -> Option<Result<Vec<Task>>> {
        self.snapshot.tasks_numbered(number)
    }

    fn highest_numbered(&self) -> Option<Result<Vec<Task>>> {
        self.snapshot.highest_numbered()
    }

    fn tasks_holding(&self, value: &crate::HeldValue) -> Option<Result<Vec<Task>>> {
        self.snapshot.tasks_holding(value)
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

    fn config_problems(&self) -> Vec<String> {
        self.snapshot.config_problems()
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
