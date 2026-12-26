use atm_common::task_page::ListCount;
use atm_common::{Error, Result, Task, TaskId};

use super::JsonGitStore;
use super::paths::Paths;
use crate::change_set::{ChangeSet, TaskPlace};
use crate::interface::Dao;
use crate::listing::{page_of, task_value};
use crate::record_query::{Page, Query};

pub struct JsonGitTaskDao {
    store: JsonGitStore,
}

impl JsonGitTaskDao {
    #[must_use]
    pub fn new(paths: Paths) -> Self {
        Self {
            store: JsonGitStore::new(paths),
        }
    }

    fn tasks(&self) -> Result<Vec<&Task>> {
        Ok(self.store.loaded()?.tasks().collect())
    }

    fn tasks_in(&self, query: &Query) -> Result<Vec<&Task>> {
        let mut held = Vec::new();
        if query.asks_place(TaskPlace::Working) {
            held.extend(self.tasks()?);
        }
        if query.asks_place(TaskPlace::Archive) {
            held.extend(self.store.archive()?);
        }
        Ok(held)
    }

    fn held(&self, id: &TaskId) -> Result<Task> {
        self.tasks()?
            .into_iter()
            .find(|t| t.id() == Some(id))
            .cloned()
            .ok_or_else(|| Error::NotFound(format!("no working task {id}")))
    }

    fn written(&mut self, changes: ChangeSet, id: &TaskId) -> Result<Task> {
        self.store.write_change_set(changes)?;
        self.held(id)
    }
}

impl Dao<Task> for JsonGitTaskDao {
    type Id = TaskId;
    type Position = ListCount;

    fn create(&mut self, record: &Task) -> Result<Task> {
        let mut task = record.clone();
        let id = task.id().cloned().unwrap_or_else(TaskId::new_uuid);
        task.set_id(&id);
        if self.read(&id)?.is_some() {
            return Err(Error::Conflict(format!("a task {id} is kept already")));
        }
        let mut changes = ChangeSet::default();
        changes.create(task);
        self.written(changes, &id)
    }

    fn read(&self, id: &TaskId) -> Result<Option<Task>> {
        let working = self.tasks()?.into_iter().find(|t| t.id() == Some(id));
        match working {
            Some(task) => Ok(Some(task.clone())),
            None => Ok(super::files::last_with_id(self.store.archive()?, id).cloned()),
        }
    }

    fn update(&mut self, record: &Task) -> Result<Task> {
        let id = record
            .id()
            .ok_or_else(|| Error::Invalid("a task without an ID can't be updated".into()))?
            .clone();
        let mut changes = ChangeSet::default();
        changes.update(self.held(&id)?, record.clone());
        self.written(changes, &id)
    }

    fn delete(&mut self, id: &TaskId) -> Result<()> {
        let mut changes = ChangeSet::default();
        changes.remove(TaskPlace::Working, self.held(id)?, None);
        self.store.write_change_set(changes)
    }

    fn list(&self, query: &Query, after: Option<&ListCount>) -> Result<Page<Task, ListCount>> {
        Ok(page_of(
            self.tasks_in(query)?,
            task_value,
            &query.without_place(),
            after,
        ))
    }
}
