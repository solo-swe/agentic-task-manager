use atm_common::task_page::ListCount;
use atm_common::{ChangeCursor, Error, Result, Task, TaskId};

use crate::interface::Dao;
use crate::record_query::{ChangeBatch, Field, FieldCounts, Page, Query};

pub struct SidedbArchiveDao {
    cursor: ChangeCursor,
}

impl SidedbArchiveDao {
    #[must_use]
    pub fn new(cursor: ChangeCursor) -> Self {
        Self { cursor }
    }
}

fn kept_none() -> Error {
    Error::failed(super::NO_ARCHIVE)
}

impl Dao<Task> for SidedbArchiveDao {
    type Id = TaskId;
    type Position = ListCount;

    fn create(&mut self, _record: &Task) -> Result<Task> {
        Err(kept_none())
    }

    fn read(&self, _id: &TaskId) -> Result<Option<Task>> {
        Ok(None)
    }

    fn update(&mut self, _record: &Task) -> Result<Task> {
        Err(kept_none())
    }

    fn delete(&mut self, id: &TaskId) -> Result<()> {
        Err(Error::NotFound(format!("no archived task {id}")))
    }

    fn list(&self, _query: &Query, _after: Option<&ListCount>) -> Result<Page<Task, ListCount>> {
        Ok(Page {
            entries: Vec::new(),
            next: None,
        })
    }

    fn count(&self, _query: &Query, _by: Option<Field>) -> Result<FieldCounts> {
        Ok(FieldCounts::default())
    }

    fn changes(&self, since: &ChangeCursor) -> Result<ChangeBatch<Task, TaskId>> {
        Ok(ChangeBatch::of_whole_data(since, self.cursor.clone()))
    }
}

#[cfg(test)]
mod tests;
