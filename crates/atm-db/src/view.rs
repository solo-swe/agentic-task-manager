use atm_common::task_page::ListCount;
use atm_common::{
    ChangeCursor, Collection, Project, ProjectUid, Release, ReleaseId, Result, Sprint, SprintId,
    Task, TaskId,
};

use crate::interface::{Dao, Store};
use crate::record_query::{Change, ChangeBatch, Field, FieldValue, Page, Query};
use crate::task_store::TaskStore;

#[derive(Clone, Copy)]
pub struct StoreView<'a> {
    store: &'a TaskStore,
    collection: Collection,
}

impl<'a> StoreView<'a> {
    #[must_use]
    pub fn new(store: &'a TaskStore, collection: Collection) -> Self {
        Self { store, collection }
    }

    #[must_use]
    pub fn collection(&self) -> Collection {
        self.collection
    }

    #[must_use]
    pub fn store(&self) -> &'a dyn Store {
        self.store.store()
    }

    /// # Errors
    /// When the task data can't be opened.
    pub fn task_dao(&self) -> Result<impl Dao<Task, Id = TaskId> + 'a> {
        Ok(CollectionTaskDao {
            dao: self.store.task_dao()?,
            collection: self.collection,
        })
    }

    /// # Errors
    /// When the task data can't be opened.
    pub fn project_dao(&self) -> Result<impl Dao<Project, Id = ProjectUid> + 'a> {
        self.store.project_dao()
    }

    /// # Errors
    /// When the task data can't be opened.
    pub fn sprint_dao(&self) -> Result<impl Dao<Sprint, Id = SprintId> + 'a> {
        self.store.sprint_dao()
    }

    /// # Errors
    /// When the task data can't be opened.
    pub fn release_dao(&self) -> Result<impl Dao<Release, Id = ReleaseId> + 'a> {
        self.store.release_dao()
    }
}

struct CollectionTaskDao<D> {
    dao: D,
    collection: Collection,
}

impl<D: Dao<Task, Id = TaskId>> Dao<Task> for CollectionTaskDao<D> {
    type Id = TaskId;
    type Position = D::Position;

    fn create(&mut self, record: &Task) -> Result<Task> {
        self.dao.create(record)
    }

    fn read(&self, id: &Self::Id) -> Result<Option<Task>> {
        self.dao.read(id)
    }

    fn update(&mut self, record: &Task) -> Result<Task> {
        self.dao.update(record)
    }

    fn delete(&mut self, id: &Self::Id) -> Result<()> {
        self.dao.delete(id)
    }

    fn list(
        &self,
        query: &Query,
        after: Option<&Self::Position>,
    ) -> Result<Page<Task, Self::Position>> {
        self.dao.list(&self.in_collection(query), after)
    }

    fn count(&self, query: &Query) -> Result<ListCount> {
        self.dao.count(&self.in_collection(query))
    }

    fn changes(&self, since: &ChangeCursor) -> Result<ChangeBatch<Task, Self::Id>> {
        let batch = self.dao.changes(since)?;
        let changes = batch
            .changes
            .into_iter()
            .map(|change| match change {
                Change::Kept(task) if task.collection() != self.collection => {
                    task.id().cloned().map_or(Change::Reset, Change::Removed)
                }
                other => other,
            })
            .collect();
        Ok(ChangeBatch {
            changes,
            cursor: batch.cursor,
        })
    }
}

impl<D> CollectionTaskDao<D> {
    fn in_collection(&self, query: &Query) -> Query {
        query.clone().eq(
            Field::named("collection"),
            FieldValue::Text(self.collection.name().to_owned()),
        )
    }
}

#[cfg(test)]
mod tests;
