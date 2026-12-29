use atm_common::{
    Actor, ChangeCursor, Error, Project, ProjectUid, Release, ReleaseId, Result, Sprint, SprintId,
    Task, TaskId,
};
use sidedb::GitRepository;

use crate::interface::{Dao, Store};
use crate::jsongit::JsonGitStore;
use crate::memory::MemoryStoreOpening;
use crate::record_query::{ChangeBatch, Field, FieldCounts, Page, Query};
use crate::sidedb::SidedbStore;

pub enum TaskStore {
    JsonGit(Box<JsonGitStore>),
    Sidedb(Box<SidedbStore<GitRepository>>),
    Memory(Box<MemoryStoreOpening>),
}

impl TaskStore {
    #[must_use]
    pub fn store(&self) -> &dyn Store {
        match self {
            Self::JsonGit(store) => &**store,
            Self::Sidedb(store) => &**store,
            Self::Memory(store) => &**store,
        }
    }

    pub fn store_mut(&mut self) -> &mut dyn Store {
        match self {
            Self::JsonGit(store) => &mut **store,
            Self::Sidedb(store) => &mut **store,
            Self::Memory(store) => &mut **store,
        }
    }

    /// # Errors
    /// When the task data can't be opened.
    pub fn task_dao(&self) -> Result<impl Dao<Task, Id = TaskId> + '_> {
        Ok(match self {
            Self::JsonGit(store) => StoreVariant::JsonGit(store.task_dao()?),
            Self::Sidedb(store) => StoreVariant::Sidedb(store.task_dao()?),
            Self::Memory(store) => StoreVariant::Memory(store.task_dao()?),
        })
    }

    /// # Errors
    /// When the task data can't be opened.
    pub fn archive_dao(&self) -> Result<impl Dao<Task, Id = TaskId> + '_> {
        Ok(match self {
            Self::JsonGit(store) => StoreVariant::JsonGit(store.archive_dao()?),
            Self::Sidedb(store) => StoreVariant::Sidedb(store.archive_dao()?),
            Self::Memory(store) => StoreVariant::Memory(store.archive_dao()?),
        })
    }

    /// # Errors
    /// When the task data can't be opened.
    pub fn project_dao(&self) -> Result<impl Dao<Project, Id = ProjectUid> + '_> {
        Ok(match self {
            Self::JsonGit(store) => StoreVariant::JsonGit(store.project_dao()?),
            Self::Sidedb(store) => StoreVariant::Sidedb(store.project_dao()?),
            Self::Memory(store) => StoreVariant::Memory(store.project_dao()?),
        })
    }

    /// # Errors
    /// When the task data can't be opened.
    pub fn sprint_dao(&self) -> Result<impl Dao<Sprint, Id = SprintId> + '_> {
        Ok(match self {
            Self::JsonGit(store) => StoreVariant::JsonGit(store.sprint_dao()?),
            Self::Sidedb(store) => StoreVariant::Sidedb(store.sprint_dao()?),
            Self::Memory(store) => StoreVariant::Memory(store.sprint_dao()?),
        })
    }

    /// # Errors
    /// When the task data can't be opened.
    pub fn release_dao(&self) -> Result<impl Dao<Release, Id = ReleaseId> + '_> {
        Ok(match self {
            Self::JsonGit(store) => StoreVariant::JsonGit(store.release_dao()?),
            Self::Sidedb(store) => StoreVariant::Sidedb(store.release_dao()?),
            Self::Memory(store) => StoreVariant::Memory(store.release_dao()?),
        })
    }

    /// The same store, its writes by `author` from now on, for a store that records who wrote each change (ADR-017 §2);
    /// a store that doesn't keeps who did what in the data alone (`updated_by`).
    #[must_use]
    pub fn written_by(self, author: Option<&Actor>) -> Self {
        match self {
            Self::Sidedb(store) => Self::Sidedb(Box::new(store.written_by(author))),
            other => other,
        }
    }

    /// `work`'s writes, sent as one batch the way this store writes best: the files store writes each file once at the
    /// end, sidedb in one batch of its database, the memory store each as it comes. No all-or-nothing promise: a write
    /// that fails leaves the ones before it written.
    ///
    /// # Errors
    /// What `work` gives; the store can't be opened, or the writes held for the end can't be written.
    pub fn batch<T>(&self, work: impl FnOnce(&Self) -> Result<T>) -> Result<T> {
        match self {
            Self::JsonGit(store) => store.batch(|| work(self)),
            Self::Sidedb(store) => store.batch(|| work(self)),
            Self::Memory(_) => work(self),
        }
    }

    /// The paths, from the project's root, of the files the store keeps its data in, in the working tree: the files
    /// store's task files; none for a store that keeps no files there.
    #[must_use]
    pub fn data_files(&self) -> Vec<String> {
        match self {
            Self::JsonGit(_) => [
                atm_common::TASKS_FILE,
                atm_common::ARCHIVE_FILE,
                atm_common::inbox::INBOX_FILE,
                atm_common::inbox::INBOX_ARCHIVE_FILE,
            ]
            .iter()
            .map(|name| format!("{}/{name}", atm_common::TASK_DIR))
            .collect(),
            Self::Sidedb(_) | Self::Memory(_) => Vec::new(),
        }
    }

    /// The revision of the task data the clone's working copy at `folder` holds, for the `ETag`s: its task file's, for
    /// the files store; none for sidedb, whose one task list every working copy shares, or a copy without task data.
    #[must_use]
    pub fn working_copy_revision(&self, folder: &str) -> Option<atm_common::Revision> {
        match self {
            Self::JsonGit(store) => store.working_copy_revision(folder),
            Self::Sidedb(_) => None,
            Self::Memory(store) => store.working_copy_revision(folder),
        }
    }

    /// The tasks the clone's working copy at `folder` holds: the task file there, for the files store (entries that
    /// aren't tasks, or have no ID, left out); every task, for sidedb, which keeps one task list for every working
    /// copy; none when they can't be read.
    #[must_use]
    pub fn working_copy_tasks(&self, folder: &str) -> Vec<Task> {
        match self {
            Self::JsonGit(store) => store.working_copy_tasks(folder),
            Self::Sidedb(store) => store
                .task_dao()
                .and_then(|dao| crate::task_reads::every(&dao, &Query::new()))
                .unwrap_or_default(),
            Self::Memory(store) => store.working_copy_tasks(folder),
        }
    }

    /// The clone's working copy at `folder` as a store of its own, read tolerantly, for its tasks' derived values.
    ///
    /// # Errors
    /// For sidedb, which has no task data of a working copy's own, or a copy whose task folder fails its checks.
    pub fn working_copy_store(&self, folder: &str) -> Result<Self> {
        match self {
            Self::JsonGit(store) => store.working_copy_store(folder),
            Self::Sidedb(_) => Err(Error::failed(format!(
                "{folder}: a project whose tasks are in sidedb has one task list for every working copy"
            ))),
            Self::Memory(store) => store.working_copy_store(folder),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum StoreVariant<J, S, M> {
    JsonGit(J),
    Sidedb(S),
    Memory(M),
}

fn of_variant<T, P, V>(page: Result<Page<T, P>>, variant: impl Fn(P) -> V) -> Result<Page<T, V>> {
    page.map(|page| Page {
        entries: page.entries,
        next: page.next.map(variant),
    })
}

fn foreign_position() -> Error {
    Error::Invalid("a list's position came from another store".into())
}

impl<T, J, S, M> Dao<T> for StoreVariant<J, S, M>
where
    J: Dao<T>,
    S: Dao<T, Id = J::Id>,
    M: Dao<T, Id = J::Id>,
{
    type Id = J::Id;
    type Position = StoreVariant<J::Position, S::Position, M::Position>;

    fn create(&mut self, record: &T) -> Result<T> {
        match self {
            Self::JsonGit(dao) => dao.create(record),
            Self::Sidedb(dao) => dao.create(record),
            Self::Memory(dao) => dao.create(record),
        }
    }

    fn read(&self, id: &Self::Id) -> Result<Option<T>> {
        match self {
            Self::JsonGit(dao) => dao.read(id),
            Self::Sidedb(dao) => dao.read(id),
            Self::Memory(dao) => dao.read(id),
        }
    }

    fn update(&mut self, record: &T) -> Result<T> {
        match self {
            Self::JsonGit(dao) => dao.update(record),
            Self::Sidedb(dao) => dao.update(record),
            Self::Memory(dao) => dao.update(record),
        }
    }

    fn delete(&mut self, id: &Self::Id) -> Result<()> {
        match self {
            Self::JsonGit(dao) => dao.delete(id),
            Self::Sidedb(dao) => dao.delete(id),
            Self::Memory(dao) => dao.delete(id),
        }
    }

    fn list(
        &self,
        query: &Query,
        after: Option<&Self::Position>,
    ) -> Result<Page<T, Self::Position>> {
        match (self, after) {
            (Self::JsonGit(dao), None) => of_variant(dao.list(query, None), StoreVariant::JsonGit),
            (Self::JsonGit(dao), Some(StoreVariant::JsonGit(at))) => {
                of_variant(dao.list(query, Some(at)), StoreVariant::JsonGit)
            }
            (Self::Sidedb(dao), None) => of_variant(dao.list(query, None), StoreVariant::Sidedb),
            (Self::Sidedb(dao), Some(StoreVariant::Sidedb(at))) => {
                of_variant(dao.list(query, Some(at)), StoreVariant::Sidedb)
            }
            (Self::Memory(dao), None) => of_variant(dao.list(query, None), StoreVariant::Memory),
            (Self::Memory(dao), Some(StoreVariant::Memory(at))) => {
                of_variant(dao.list(query, Some(at)), StoreVariant::Memory)
            }
            _ => Err(foreign_position()),
        }
    }

    fn count(&self, query: &Query, by: Option<Field>) -> Result<FieldCounts> {
        match self {
            Self::JsonGit(dao) => dao.count(query, by),
            Self::Sidedb(dao) => dao.count(query, by),
            Self::Memory(dao) => dao.count(query, by),
        }
    }

    fn changes(&self, since: &ChangeCursor) -> Result<ChangeBatch<T, Self::Id>> {
        match self {
            Self::JsonGit(dao) => dao.changes(since),
            Self::Sidedb(dao) => dao.changes(since),
            Self::Memory(dao) => dao.changes(since),
        }
    }
}

#[cfg(test)]
mod tests;
