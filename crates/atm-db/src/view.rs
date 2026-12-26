use atm_common::{
    Collection, Project, ProjectUid, Release, ReleaseId, Result, Sprint, SprintId, Task, TaskId,
};

use crate::interface::{Dao, Store};
use crate::record_query::{Field, FieldValue, Page, Query};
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

impl<D: Dao<Task>> Dao<Task> for CollectionTaskDao<D> {
    type Id = D::Id;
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
        let in_collection = query.clone().eq(
            Field::named("collection"),
            FieldValue::Text(self.collection.name().to_owned()),
        );
        self.dao.list(&in_collection, after)
    }
}

#[cfg(test)]
mod tests;
