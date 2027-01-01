use atm_common::merge_rule::resolve;
use atm_common::task_page::ListCount;
use atm_common::{ChangeCursor, ClockedRecord, Error, Project, ProjectUid, Result, Task, TaskId};

use super::shared::SharedMemoryStore;
use crate::change_set::{ChangeSet, TaskPlace};
use crate::interface::Dao;
use crate::listing::{
    HeldTasks, count_of, entry_value, listed, live, page_of, project_value, task_value_for,
};
use crate::record_query::{ChangeBatch, Field, FieldCounts, Page, Query};
use crate::settings_entry::{self, SettingsEntry};

pub struct MemoryTaskDao {
    shared: SharedMemoryStore,
    place: TaskPlace,
}

impl MemoryTaskDao {
    #[must_use]
    pub fn new(shared: SharedMemoryStore, place: TaskPlace) -> Self {
        Self { shared, place }
    }

    fn held(&self, id: &TaskId) -> Result<Task> {
        self.read(id)?
            .ok_or_else(|| Error::NotFound(format!("no {} task {id}", self.place.name())))
    }

    fn in_place(&self, query: &Query) -> Query {
        match self.place {
            TaskPlace::Working => query.clone(),
            TaskPlace::Archive => query.clone().in_places(&[TaskPlace::Archive]),
        }
    }

    fn kept(&self, id: &TaskId) -> Option<Task> {
        self.shared.read_data(|data| match self.place {
            TaskPlace::Working => data.record.task(id).cloned(),
            TaskPlace::Archive => crate::jsongit::files::last_with_id(&data.archive, id).cloned(),
        })
    }

    fn written(&self, changes: ChangeSet, id: &TaskId) -> Result<Task> {
        write_once(&self.shared, changes)?;
        self.kept(id)
            .ok_or_else(|| Error::NotFound(format!("no {} task {id}", self.place.name())))
    }
}

fn write_once(shared: &SharedMemoryStore, changes: ChangeSet) -> Result<()> {
    let mut once = Some(changes);
    shared.write_data(|data| {
        data.write_changes(&mut || {
            once.take()
                .ok_or_else(|| Error::failed("the change ran twice"))
        })
    })
}

impl Dao<Task> for MemoryTaskDao {
    type Id = TaskId;
    type Position = ListCount;

    fn create(&mut self, record: &Task) -> Result<Task> {
        let mut task = record.clone();
        let id = task.id().cloned().unwrap_or_else(TaskId::new_uuid);
        task.set_id(&id);
        let mut changes = ChangeSet::default();
        match (self.kept(&id), self.place) {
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
        Ok(self.kept(id).filter(|task| !task.is_deleted()))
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
        write_once(&self.shared, changes)
    }

    fn list(&self, query: &Query, after: Option<&ListCount>) -> Result<Page<Task, ListCount>> {
        let query = &self.in_place(query);
        query.search(after)?;
        self.shared.read_data(|data| {
            let working = data
                .record
                .tasks()
                .iter()
                .filter(|_| query.asks_place(TaskPlace::Working));
            let archived = data
                .archive
                .iter()
                .filter(|_| query.asks_place(TaskPlace::Archive));
            let held = HeldTasks::of(live(data.record.tasks()), &data.vocabulary);
            let asked = query.without_place().without_text();
            page_of(
                listed(query, working.chain(archived)).filter(|task| query.finds(task)),
                task_value_for(&asked, None, &held),
                &asked,
                after,
            )
        })
    }

    fn count(&self, query: &Query, by: Option<Field>) -> Result<FieldCounts> {
        let query = &self.in_place(query);
        query.search::<ListCount>(None)?;
        self.shared.read_data(|data| {
            let working = data
                .record
                .tasks()
                .iter()
                .filter(|_| query.asks_place(TaskPlace::Working));
            let archived = data
                .archive
                .iter()
                .filter(|_| query.asks_place(TaskPlace::Archive));
            let held = HeldTasks::of(live(data.record.tasks()), &data.vocabulary);
            let asked = query.without_place().without_text();
            count_of(
                listed(query, working.chain(archived)).filter(|task| query.finds(task)),
                task_value_for(&asked, by, &held),
                &asked,
                by,
            )
        })
    }

    fn changes(&self, since: &ChangeCursor) -> Result<ChangeBatch<Task, TaskId>> {
        Ok(ChangeBatch::of_whole_data(since, self.shared.cursor()))
    }
}

pub struct MemoryEntryDao<T> {
    shared: SharedMemoryStore,
    entry: std::marker::PhantomData<T>,
}

impl<T: SettingsEntry> MemoryEntryDao<T> {
    #[must_use]
    pub fn new(shared: SharedMemoryStore) -> Self {
        Self {
            shared,
            entry: std::marker::PhantomData,
        }
    }

    fn held(&self) -> Vec<T> {
        self.shared.read_data(|data| T::held(&data.record))
    }

    fn keep(&self, entries: &[T]) -> Result<()> {
        self.shared.write_data(|data| {
            let held = data.record.with_tasks(Vec::new());
            let mut after = held.clone();
            T::put(&mut after, entries);
            let mut changes = ChangeSet::default();
            changes.change_settings(&held, &after);
            let mut once = Some(changes);
            data.write_changes(&mut || {
                once.take()
                    .ok_or_else(|| Error::failed("the change ran twice"))
            })
        })
    }

    fn written(&self, entries: &[T], id: &T::Id) -> Result<T> {
        self.keep(entries)?;
        settings_entry::written(&self.held(), id)
    }
}

impl<T: SettingsEntry> Dao<T> for MemoryEntryDao<T> {
    type Id = T::Id;
    type Position = ListCount;

    fn create(&mut self, record: &T) -> Result<T> {
        let entries = settings_entry::with_created(self.held(), record)?;
        self.written(&entries, record.entry_id())
    }

    fn read(&self, id: &T::Id) -> Result<Option<T>> {
        Ok(settings_entry::find(&self.held(), id).cloned())
    }

    fn update(&mut self, record: &T) -> Result<T> {
        let entries = settings_entry::with_updated(self.held(), record)?;
        self.written(&entries, record.entry_id())
    }

    fn delete(&mut self, id: &T::Id) -> Result<()> {
        let entries = settings_entry::without(self.held(), id)?;
        self.keep(&entries)
    }

    fn list(&self, query: &Query, after: Option<&ListCount>) -> Result<Page<T, ListCount>> {
        page_of(&self.held(), entry_value, query, after)
    }

    fn count(&self, query: &Query, by: Option<Field>) -> Result<FieldCounts> {
        count_of(&self.held(), entry_value, query, by)
    }

    fn changes(&self, since: &ChangeCursor) -> Result<ChangeBatch<T, T::Id>> {
        Ok(ChangeBatch::of_whole_data(since, self.shared.cursor()))
    }
}

pub struct MemoryProjectDao {
    shared: SharedMemoryStore,
}

impl MemoryProjectDao {
    #[must_use]
    pub fn new(shared: SharedMemoryStore) -> Self {
        Self { shared }
    }

    fn stored(&self) -> Option<Project> {
        self.shared.read_data(|data| {
            (data.exists && !data.record.info().is_empty()).then(|| data.record.info().clone())
        })
    }

    fn written(&self, project: &Project) -> Result<Project> {
        self.shared.write_data(|data| {
            let held = data.record.with_tasks(Vec::new());
            let mut after = held.clone();
            after.set_info(project.clone());
            if data.exists {
                let mut changes = ChangeSet::default();
                changes.change_settings(&held, &after);
                let mut once = Some(changes);
                data.write_changes(&mut || {
                    once.take()
                        .ok_or_else(|| Error::failed("the change ran twice"))
                })
            } else {
                data.create(&after)
            }
        })?;
        self.stored()
            .ok_or_else(|| Error::failed("the project's settings weren't kept"))
    }
}

fn id_of(project: &Project) -> Result<&ProjectUid> {
    project
        .id()
        .ok_or_else(|| Error::Invalid("a project without an ID can't be kept".into()))
}

impl Dao<Project> for MemoryProjectDao {
    type Id = ProjectUid;
    type Position = ListCount;

    fn create(&mut self, record: &Project) -> Result<Project> {
        let id = id_of(record)?;
        if self.stored().is_some() {
            return Err(Error::Conflict(format!(
                "a project is kept already: {id} can't be made"
            )));
        }
        self.written(record)
    }

    fn read(&self, id: &ProjectUid) -> Result<Option<Project>> {
        Ok(self.stored().filter(|project| project.id() == Some(id)))
    }

    fn update(&mut self, record: &Project) -> Result<Project> {
        let id = id_of(record)?;
        if !self
            .stored()
            .is_some_and(|project| crate::listing::named(&project, id))
        {
            return Err(Error::NotFound(format!("no project {id}")));
        }
        self.written(record)
    }

    fn delete(&mut self, id: &ProjectUid) -> Result<()> {
        Err(Error::Invalid(format!(
            "the project {id} can't be deleted from its own task data"
        )))
    }

    fn list(&self, query: &Query, after: Option<&ListCount>) -> Result<Page<Project, ListCount>> {
        page_of(&self.stored(), project_value, query, after)
    }

    fn count(&self, query: &Query, by: Option<Field>) -> Result<FieldCounts> {
        count_of(&self.stored(), project_value, query, by)
    }

    fn changes(&self, since: &ChangeCursor) -> Result<ChangeBatch<Project, ProjectUid>> {
        Ok(ChangeBatch::of_whole_data(since, self.shared.cursor()))
    }
}
