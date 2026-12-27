use std::path::Path;
use std::sync::{Arc, Mutex};

use atm_common::{Project, ProjectRecord, ProjectUid, Result, Task, TaskId, Vocabulary};

use super::dao::{MemoryEntryDao, MemoryProjectDao, MemoryTaskDao};
use super::{Listeners, MemoryStore, lock};
use crate::held_tasks;
use crate::interface::{Dao, Store};
use crate::stamp::StoreStamp;
use crate::subscription::{OnChange, Subscription};
use crate::task_store::TaskStore;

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
    pub fn open(&self) -> TaskStore {
        TaskStore::Memory(Box::new(MemoryStoreOpening {
            snapshot: lock(&self.data).clone(),
            shared: self.clone(),
        }))
    }

    fn write(
        &self,
        snapshot: &mut MemoryStore,
        write: impl FnOnce(&mut MemoryStore) -> Result<()>,
    ) -> Result<()> {
        self.write_data(|data| {
            let result = write(data);
            *snapshot = data.clone();
            result
        })
    }

    pub(super) fn write_data(
        &self,
        write: impl FnOnce(&mut MemoryStore) -> Result<()>,
    ) -> Result<()> {
        let written = write(&mut lock(&self.data));
        self.listeners.tell();
        written
    }

    pub(super) fn read_data<T>(&self, read: impl FnOnce(&MemoryStore) -> T) -> T {
        read(&lock(&self.data))
    }

    pub(super) fn cursor(&self) -> atm_common::ChangeCursor {
        self.read_data(MemoryStore::cursor)
    }
}

pub struct MemoryStoreOpening {
    snapshot: MemoryStore,
    shared: SharedMemoryStore,
}

impl Store for MemoryStoreOpening {
    fn forget_reads(&mut self) {
        self.snapshot = self.shared.read_data(MemoryStore::clone);
    }

    fn check_folder(&self) -> Result<()> {
        Ok(())
    }

    fn vocabulary(&self) -> Result<&Vocabulary> {
        Ok(&self.snapshot.vocabulary)
    }

    fn task_dao(&self) -> Result<impl Dao<Task, Id = TaskId> + '_> {
        Ok(MemoryTaskDao::new(self.shared.clone()))
    }

    fn project_dao(&self) -> Result<impl Dao<Project, Id = ProjectUid> + '_> {
        Ok(MemoryProjectDao::new(self.shared.clone()))
    }

    fn sprint_dao(&self) -> Result<impl Dao<atm_common::Sprint, Id = atm_common::SprintId> + '_> {
        Ok(MemoryEntryDao::new(self.shared.clone()))
    }

    fn release_dao(
        &self,
    ) -> Result<impl Dao<atm_common::Release, Id = atm_common::ReleaseId> + '_> {
        Ok(MemoryEntryDao::new(self.shared.clone()))
    }

    fn get_task(&self, id: &atm_common::TaskId) -> Result<Option<Task>> {
        Ok(self.snapshot.record.task(id).cloned())
    }

    fn search(&self, text: &atm_common::search::SearchText) -> Result<Vec<TaskId>> {
        Ok(held_tasks::matching(self.snapshot.record.tasks(), text))
    }

    fn get_archived_task(&self, id: &atm_common::TaskId) -> Result<Option<&Task>> {
        Ok(crate::jsongit::files::last_with_id(
            &self.snapshot.archive,
            id,
        ))
    }

    fn list_archived(&self) -> Result<Vec<&Task>> {
        Ok(self.snapshot.archive.iter().collect())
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

    fn project_record(&self) -> Result<ProjectRecord> {
        Ok(ProjectRecord::of(
            self.snapshot.record.info().clone(),
            Vec::new(),
        ))
    }

    fn stored_size(&self) -> crate::interface::StoredSize {
        crate::interface::StoredSize::default()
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

    fn cursor(&self) -> Result<atm_common::ChangeCursor> {
        Ok(self.shared.cursor())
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

    fn settings_record(&self) -> Result<ProjectRecord> {
        Ok(self.snapshot.record.with_tasks(Vec::new()))
    }

    fn read_tasks(&self, ids: &[atm_common::TaskId]) -> Result<Vec<Task>> {
        Ok(held_tasks::with_ids(self.snapshot.record.tasks(), ids))
    }

    fn tasks_naming(&self, ids: &[atm_common::TaskId]) -> Result<Vec<Task>> {
        Ok(held_tasks::naming(self.snapshot.record.tasks(), ids))
    }

    fn tasks_numbered(&self, number: u64) -> Result<Vec<Task>> {
        Ok(held_tasks::numbered(self.snapshot.record.tasks(), number))
    }

    fn highest_numbered(&self) -> Result<Vec<Task>> {
        Ok(held_tasks::highest_numbered(self.snapshot.record.tasks()))
    }

    fn tasks_holding(&self, value: &crate::HeldValue) -> Result<Vec<Task>> {
        Ok(held_tasks::holding(self.snapshot.record.tasks(), value))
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
        Ok(self.snapshot.derived.clashes.clone().unwrap_or_default())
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

    fn copy_store(&self, folder: &str) -> Result<TaskStore> {
        self.snapshot
            .copy_at(folder)
            .map(|copy| SharedMemoryStore::new(copy.clone()).open())
            .ok_or_else(|| atm_common::Error::failed(format!("no working copy in {folder}")))
    }
}

#[cfg(test)]
mod tests;
