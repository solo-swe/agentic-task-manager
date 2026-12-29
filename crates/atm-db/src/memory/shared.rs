use std::sync::{Arc, Mutex};

use atm_common::clash::{ClashId, ClashValue, FieldClash};
use atm_common::sync_status::{SyncOutcome, SyncStatus, SyncUrgency};
use atm_common::{Project, ProjectRecord, ProjectUid, Result, Task, TaskId};

use super::dao::{MemoryEntryDao, MemoryProjectDao, MemoryTaskDao};
use super::{Listeners, MemoryStore, lock};
use crate::interface::{Dao, Store};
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
    fn refresh(&mut self) -> Result<()> {
        self.snapshot = self.shared.read_data(MemoryStore::clone);
        Ok(())
    }

    fn task_dao(&self) -> Result<impl Dao<Task, Id = TaskId> + '_> {
        Ok(MemoryTaskDao::new(
            self.shared.clone(),
            crate::TaskPlace::Working,
        ))
    }

    fn archive_dao(&self) -> Result<impl Dao<Task, Id = TaskId> + '_> {
        Ok(MemoryTaskDao::new(
            self.shared.clone(),
            crate::TaskPlace::Archive,
        ))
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

    fn capabilities(&self) -> crate::StoreCapabilities {
        self.snapshot.capabilities()
    }

    fn stored_size(&self) -> crate::interface::StoredSize {
        crate::interface::StoredSize::default()
    }

    fn exists(&self) -> bool {
        self.snapshot.exists()
    }

    fn create(&mut self, record: &ProjectRecord) -> Result<()> {
        let shared = self.shared.clone();
        shared.write(&mut self.snapshot, |data| data.create(record))
    }

    fn cursor(&self) -> Result<atm_common::ChangeCursor> {
        Ok(self.shared.cursor())
    }

    fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        Ok(self.shared.listeners.add(on_change))
    }

    fn replica(&self) -> crate::ReplicaSupport<'_> {
        if self.snapshot.keeps_a_replica() {
            crate::ReplicaSupport::Kept(self)
        } else {
            crate::ReplicaSupport::NotKept("this store keeps nothing to sync")
        }
    }

    fn doctor(&self) -> crate::StorageReport {
        self.snapshot.doctor()
    }

    fn task_history(
        &self,
        id: &atm_common::TaskId,
        limit: std::num::NonZeroU32,
    ) -> Option<Result<atm_common::revision_history::TaskRevisions>> {
        self.snapshot.task_history(id, limit)
    }
}

impl MemoryStoreOpening {
    pub(crate) fn working_copy_revision(&self, folder: &str) -> Option<atm_common::Revision> {
        self.shared.read_data(|data| data.copy_revision(folder))
    }

    pub(crate) fn working_copy_tasks(&self, folder: &str) -> Vec<Task> {
        self.snapshot.copy_tasks(folder)
    }

    pub(crate) fn working_copy_store(&self, folder: &str) -> Result<TaskStore> {
        self.snapshot
            .copy_at(folder)
            .map(|copy| SharedMemoryStore::new(copy.clone()).open())
            .ok_or_else(|| atm_common::Error::failed(format!("no working copy in {folder}")))
    }
}

impl crate::Replica for MemoryStoreOpening {
    fn sync(&self, _urgency: SyncUrgency) -> Result<SyncOutcome> {
        Ok(SyncOutcome::Synced)
    }

    fn sync_status(&self) -> Result<SyncStatus> {
        Ok(self.snapshot.sync_status())
    }

    fn clashes(&self) -> Result<Vec<FieldClash>> {
        Ok(self.snapshot.clashes())
    }

    fn settle(&self, clash: &ClashId, _value: Option<&ClashValue>) -> Result<()> {
        self.shared.write_data(|data| data.settle(clash))
    }
}

#[cfg(test)]
impl crate::test_support::ChangeSetStore for MemoryStoreOpening {
    fn write_changes(
        &mut self,
        changes: &mut dyn FnMut() -> Result<crate::ChangeSet>,
    ) -> Result<()> {
        let shared = self.shared.clone();
        shared.write(&mut self.snapshot, |data| data.write_changes(changes))
    }

    fn archive_record(&self) -> Result<ProjectRecord> {
        Ok(ProjectRecord::of(
            atm_common::Project::default(),
            self.snapshot.archive.clone(),
        ))
    }
}

#[cfg(test)]
mod tests;
