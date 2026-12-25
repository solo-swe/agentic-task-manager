use std::cell::{OnceCell, Ref, RefCell};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use atm_common::search::SearchText;
use atm_common::{
    Actor, BranchName, Collection, KindCounts, ProjectRecord, Result, SprintId, Task, TaskId,
    Vocabulary,
};

use crate::change_set::ChangeSet;
use crate::interface::{
    ArchiveSupport, Problems, Store, StoredData, StoredSize, TaskBranchSupport,
};
use crate::page_query::{TaskIdPage, TaskPageQuery};
use crate::stamp::StoreStamp;
use crate::subscription::{OnChange, Subscription};
use crate::working::{ChangeData, collection_record};

/// A store its views share: the one store of a project's items.
pub struct SharedStore {
    store: RefCell<Box<dyn Store>>,
}

impl SharedStore {
    /// `store`, to be shared by its views.
    #[must_use]
    pub fn new(store: Box<dyn Store>) -> Rc<Self> {
        Rc::new(Self {
            store: RefCell::new(store),
        })
    }

    /// The view of `collection`'s items of this store.
    #[must_use]
    pub fn filtered_view(self: &Rc<Self>, collection: Collection) -> StoreView {
        StoreView {
            working_copy: self.store().working_copy().map(Path::to_path_buf),
            shared: Rc::clone(self),
            collection,
            snapshot: OnceCell::new(),
            archive: OnceCell::new(),
        }
    }

    /// The store itself, unfiltered: every item as stored.
    #[must_use]
    pub fn store(&self) -> Ref<'_, Box<dyn Store>> {
        self.store.borrow()
    }
}

/// One collection's items of a shared store, as a store of their own (ADR-020).
pub struct StoreView {
    shared: Rc<SharedStore>,
    collection: Collection,
    working_copy: Option<PathBuf>,
    snapshot: OnceCell<Result<ViewSnapshot>>,
    archive: OnceCell<Result<Vec<Task>>>,
}

struct ViewSnapshot {
    record: ProjectRecord,
    vocabulary: Vocabulary,
}

impl StoreView {
    /// The collection it shows.
    #[must_use]
    pub fn collection(&self) -> Collection {
        self.collection
    }

    /// The store it is a view of.
    #[must_use]
    pub fn shared(&self) -> &Rc<SharedStore> {
        &self.shared
    }

    /// It reads the store again on next use: after a write through another view of the same store.
    pub fn refresh(&mut self) {
        self.snapshot = OnceCell::new();
        self.archive = OnceCell::new();
    }

    fn base(&self) -> Ref<'_, Box<dyn Store>> {
        self.shared.store.borrow()
    }

    fn snapshot(&self) -> Result<&ViewSnapshot> {
        self.snapshot
            .get_or_init(|| {
                let base = self.base();
                let record = collection_record(base.record()?, self.collection);
                let vocabulary = if self.collection == Collection::Tasks {
                    base.vocabulary()?.clone()
                } else {
                    Vocabulary::of_record(&record)?
                };
                Ok(ViewSnapshot { record, vocabulary })
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    fn archived(&self) -> Result<&[Task]> {
        self.archive
            .get_or_init(|| {
                Ok(self
                    .base()
                    .list_archived()?
                    .into_iter()
                    .filter(|task| task.collection() == self.collection)
                    .cloned()
                    .collect())
            })
            .as_deref()
            .map_err(Clone::clone)
    }

    fn own(&self, tasks: Vec<Task>) -> Vec<Task> {
        tasks
            .into_iter()
            .filter(|task| task.collection() == self.collection)
            .collect()
    }

    fn holds(&self, id: &TaskId) -> bool {
        match self.read_tasks(std::slice::from_ref(id)) {
            Some(read) => read.is_ok_and(|tasks| !tasks.is_empty()),
            None => self
                .snapshot()
                .is_ok_and(|snapshot| snapshot.record.task(id).is_some()),
        }
    }
}

impl Store for StoreView {
    fn vocabulary(&self) -> Result<&Vocabulary> {
        Ok(&self.snapshot()?.vocabulary)
    }

    fn list_tasks(&self) -> Result<Vec<&Task>> {
        Ok(self.snapshot()?.record.tasks().iter().collect())
    }

    fn get_task(&self, id: &TaskId) -> Result<Option<&Task>> {
        Ok(self.snapshot()?.record.task(id))
    }

    fn get_archived_task(&self, id: &TaskId) -> Result<Option<&Task>> {
        Ok(self
            .archived()?
            .iter()
            .rev()
            .find(|task| task.id() == Some(id)))
    }

    fn list_archived(&self) -> Result<Vec<&Task>> {
        Ok(self.archived()?.iter().collect())
    }

    fn archive_record(&self) -> Result<ProjectRecord> {
        let tasks = self.archived()?.to_vec();
        Ok(self.base().archive_record()?.with_tasks(tasks))
    }

    fn working_copy(&self) -> Option<&Path> {
        self.working_copy.as_deref()
    }

    fn here(&self) -> crate::working::WorkLocation {
        self.base().here()
    }

    fn record(&self) -> Result<&ProjectRecord> {
        Ok(&self.snapshot()?.record)
    }

    fn stored_size(&self) -> StoredSize {
        self.base().stored_size()
    }

    fn change(&mut self, change: &mut dyn FnMut(&mut ChangeData) -> Result<()>) -> Result<()> {
        let collection = self.collection;
        let done = self
            .shared
            .store
            .borrow_mut()
            .change(&mut |data: &mut ChangeData| {
                let mut part = data.part(collection);
                change(&mut part)?;
                data.absorb(part, collection)
            });
        self.refresh();
        done
    }

    fn write_changes(&mut self, changes: &mut dyn FnMut() -> Result<ChangeSet>) -> Result<()> {
        let done = self.shared.store.borrow_mut().write_changes(changes);
        self.refresh();
        done
    }

    fn exists(&self) -> bool {
        self.base().exists()
    }

    fn create(&mut self, record: &ProjectRecord) -> Result<()> {
        let done = self.shared.store.borrow_mut().create(record);
        self.refresh();
        done
    }

    fn raw(&self) -> Result<StoredData> {
        self.base().raw()
    }

    fn problems(&self) -> Result<Problems> {
        let mut problems = self.base().problems()?;
        problems
            .tasks
            .retain(|id, _| TaskId::parse(id).map_or(true, |id| self.holds(&id)));
        Ok(problems)
    }

    fn branch(&self) -> Option<BranchName> {
        self.base().branch()
    }

    fn task_branches(&self) -> TaskBranchSupport {
        self.base().task_branches()
    }

    fn archive_support(&self) -> ArchiveSupport {
        self.base().archive_support()
    }

    fn status_ids(&self) -> crate::StatusIdSupport {
        self.base().status_ids()
    }

    fn sync(&self) -> Result<atm_common::sync_status::SyncOutcome> {
        self.base().sync()
    }

    fn data_files(&self) -> Vec<String> {
        self.base().data_files()
    }

    fn config_problems(&self) -> Vec<String> {
        self.base().config_problems()
    }

    fn ready_tasks(&self) -> Option<Result<Vec<TaskId>>> {
        let ready = self.base().ready_tasks()?;
        Some(ready.map(|ids| ids.into_iter().filter(|id| self.holds(id)).collect()))
    }

    fn search(&self, text: &SearchText) -> Result<Vec<TaskId>> {
        let found = self.base().search(text)?;
        if let Some(read) = self.read_tasks(&found) {
            let own: std::collections::HashSet<TaskId> =
                read?.into_iter().filter_map(|t| t.id().cloned()).collect();
            return Ok(found.into_iter().filter(|id| own.contains(id)).collect());
        }
        Ok(found.into_iter().filter(|id| self.holds(id)).collect())
    }

    fn task_page(&self, query: &TaskPageQuery) -> Option<Result<TaskIdPage>> {
        self.base().task_page(&TaskPageQuery {
            collection: self.collection,
            ..query.clone()
        })
    }

    fn settings_record(&self) -> Option<Result<ProjectRecord>> {
        let settings = self.base().settings_record()?;
        Some(settings.map(|record| collection_record(&record, self.collection)))
    }

    fn read_tasks(&self, ids: &[TaskId]) -> Option<Result<Vec<Task>>> {
        let read = self.base().read_tasks(ids)?;
        Some(read.map(|tasks| self.own(tasks)))
    }

    fn tasks_naming(&self, id: &TaskId) -> Option<Result<Vec<Task>>> {
        let naming = self.base().tasks_naming(id)?;
        Some(naming.map(|tasks| self.own(tasks)))
    }

    fn tasks_numbered(&self, number: u64) -> Option<Result<Vec<Task>>> {
        let numbered = self.base().tasks_numbered(number)?;
        Some(numbered.map(|tasks| self.own(tasks)))
    }

    fn tasks_holding(&self, value: &crate::HeldValue) -> Option<Result<Vec<Task>>> {
        let holding = self.base().tasks_holding(value)?;
        Some(holding.map(|tasks| self.own(tasks)))
    }

    fn highest_numbered(&self) -> Option<Result<Vec<Task>>> {
        let highest = self.base().highest_numbered()?;
        Some(highest.map(|tasks| self.own(tasks)))
    }

    fn write_as(&mut self, author: &Actor) {
        self.shared.store.borrow_mut().write_as(author);
    }

    fn sprint_counts(&self) -> Option<Result<BTreeMap<SprintId, KindCounts>>> {
        if !self
            .collection
            .policy()
            .has(atm_common::collection::Feature::Sprints)
        {
            return None;
        }
        self.base().sprint_counts()
    }

    fn sync_status(&self) -> Option<Result<atm_common::sync_status::SyncStatus>> {
        self.base().sync_status()
    }

    fn clashes(&self) -> Result<Vec<atm_common::clash::FieldClash>> {
        let clashes = self.base().clashes()?;
        Ok(clashes
            .into_iter()
            .filter(|c| self.holds(&c.task))
            .collect())
    }

    fn task_history(
        &self,
        id: &atm_common::TaskId,
        limit: std::num::NonZeroU32,
    ) -> Option<Result<atm_common::revision_history::TaskRevisions>> {
        let history = self.base().task_history(id, limit)?;
        Some(if self.holds(id) {
            history
        } else {
            Err(atm_common::Error::NotFound(format!("no task {id}")))
        })
    }

    fn settle(
        &mut self,
        clash: &atm_common::clash::ClashId,
        value: Option<&atm_common::clash::ClashValue>,
    ) -> Result<()> {
        let done = self.shared.store.borrow_mut().settle(clash, value);
        self.refresh();
        done
    }

    fn stamp(&self) -> StoreStamp {
        self.base().stamp()
    }

    fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        self.base().subscribe(on_change)
    }

    fn copy_tasks(&self, folder: &str) -> Vec<Task> {
        self.base()
            .copy_tasks(folder)
            .into_iter()
            .filter(|task| task.collection() == self.collection)
            .collect()
    }

    fn copy_store(&self, folder: &str) -> Result<Box<dyn Store>> {
        let copy = self.base().copy_store(folder)?;
        Ok(Box::new(
            SharedStore::new(copy).filtered_view(self.collection),
        ))
    }
}

#[cfg(test)]
mod tests;
