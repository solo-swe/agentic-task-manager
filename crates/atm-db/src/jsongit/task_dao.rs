use atm_common::merge_rule::resolve;
use atm_common::task_page::ListCount;
use atm_common::{ChangeCursor, ClockedRecord, Error, Result, Task, TaskId};

use super::files::last_with_id;
use super::task_files::TaskFiles;
use crate::change_set::{ChangeSet, TaskPlace};
use crate::interface::Dao;
use crate::listing::{HeldTasks, count_of, listed, live, page_of, task_value_for};
use crate::record_query::{ChangeBatch, Field, FieldCounts, Page, Query};

pub struct JsonGitTaskDao<'a> {
    files: &'a TaskFiles,
    place: TaskPlace,
}

impl<'a> JsonGitTaskDao<'a> {
    #[must_use]
    pub fn new(files: &'a TaskFiles, place: TaskPlace) -> Self {
        Self { files, place }
    }

    fn held(&self, id: &TaskId) -> Result<Task> {
        self.read(id)?
            .ok_or_else(|| Error::NotFound(format!("no {} task {id}", self.place.name())))
    }

    fn written(&self, changes: ChangeSet, id: &TaskId) -> Result<Task> {
        self.files.write_change_set(changes)?;
        self.kept(id)?
            .ok_or_else(|| Error::NotFound(format!("no {} task {id}", self.place.name())))
    }

    fn kept(&self, id: &TaskId) -> Result<Option<Task>> {
        match self.place {
            TaskPlace::Working => Ok(self
                .files
                .snapshot()?
                .file
                .tasks()
                .find(|t| t.id() == Some(id))
                .cloned()),
            TaskPlace::Archive => Ok(last_with_id(&self.files.archive()?, id).cloned()),
        }
    }

    fn in_place(&self, query: &Query) -> Query {
        match self.place {
            TaskPlace::Working => query.clone(),
            TaskPlace::Archive => query.clone().in_places(&[TaskPlace::Archive]),
        }
    }
}

impl Dao<Task> for JsonGitTaskDao<'_> {
    type Id = TaskId;
    type Position = ListCount;

    fn create(&mut self, record: &Task) -> Result<Task> {
        let mut task = record.clone();
        let id = task.id().cloned().unwrap_or_else(TaskId::new_uuid);
        task.set_id(&id);
        let mut changes = ChangeSet::default();
        match (self.kept(&id)?, self.place) {
            (Some(kept), _) if !kept.is_deleted() => {
                return Err(Error::Conflict(format!("a task {id} is kept already")));
            }
            (Some(deleted), TaskPlace::Working) => {
                changes.update(deleted.clone(), resolve(&deleted, &task));
            }
            (Some(deleted), TaskPlace::Archive) => {
                changes.update_archived(deleted.clone(), resolve(&deleted, &task));
            }
            (None, TaskPlace::Working) => changes.create(task),
            (None, TaskPlace::Archive) => changes.create_archived(task),
        }
        self.written(changes, &id)
    }

    fn read(&self, id: &TaskId) -> Result<Option<Task>> {
        Ok(self.kept(id)?.filter(|task| !task.is_deleted()))
    }

    fn update(&mut self, record: &Task) -> Result<Task> {
        let id = record
            .id()
            .ok_or_else(|| Error::Invalid("a task without an ID can't be updated".into()))?
            .clone();
        let mut changes = ChangeSet::default();
        match self.place {
            TaskPlace::Working => changes.update(self.held(&id)?, record.clone()),
            TaskPlace::Archive => changes.update_archived(self.held(&id)?, record.clone()),
        }
        self.written(changes, &id)
    }

    fn delete(&mut self, id: &TaskId) -> Result<()> {
        let mut changes = ChangeSet::default();
        changes.remove(self.place, self.held(id)?, None);
        self.files.write_change_set(changes)
    }

    fn list(&self, query: &Query, after: Option<&ListCount>) -> Result<Page<Task, ListCount>> {
        let query = self.in_place(query);
        query.search(after)?;
        let snapshot = self.files.snapshot()?;
        let archive = if query.asks_place(TaskPlace::Archive) {
            Some(self.files.archive()?)
        } else {
            None
        };
        let working = snapshot
            .file
            .tasks()
            .filter(|_| query.asks_place(TaskPlace::Working));
        let archived = archive.iter().flat_map(|archive| archive.iter());
        let held = HeldTasks::of(live(snapshot.file.tasks()), &snapshot.file.vocabulary);
        let asked = query.without_place().without_text();
        page_of(
            listed(&query, working.chain(archived)).filter(|task| query.finds(task)),
            task_value_for(&asked, None, &held),
            &asked,
            after,
        )
    }

    fn count(&self, query: &Query, by: Option<Field>) -> Result<FieldCounts> {
        let query = self.in_place(query);
        query.search::<ListCount>(None)?;
        let snapshot = self.files.snapshot()?;
        let archive = if query.asks_place(TaskPlace::Archive) {
            Some(self.files.archive()?)
        } else {
            None
        };
        let working = snapshot
            .file
            .tasks()
            .filter(|_| query.asks_place(TaskPlace::Working));
        let archived = archive.iter().flat_map(|archive| archive.iter());
        let held = HeldTasks::of(live(snapshot.file.tasks()), &snapshot.file.vocabulary);
        let asked = query.without_place().without_text();
        count_of(
            listed(&query, working.chain(archived)).filter(|task| query.finds(task)),
            task_value_for(&asked, by, &held),
            &asked,
            by,
        )
    }

    fn changes(&self, since: &ChangeCursor) -> Result<ChangeBatch<Task, TaskId>> {
        Ok(ChangeBatch::of_whole_data(since, self.files.cursor()))
    }
}
