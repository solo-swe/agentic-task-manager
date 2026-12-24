//! Filtered views of a store (ADR-020): a store holds every item of a project, each of one collection (its
//! `collection`), and a [`StoreView`] shows one collection of it, as a store of its own. The rules work on a view as
//! they would on a store of that collection's tasks alone: its record holds them and its settings say the collection,
//! and what a change adds is of the collection.
//!
//! The views of one store share it ([`SharedStore`]). Each keeps its own filtered copy of the store's data, built on
//! first use and again after its own writes; after a write through another view of the same store,
//! [`StoreView::refresh`] makes it read the store again.

use std::cell::{OnceCell, Ref, RefCell};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use atm_common::search::SearchText;
use atm_common::{
    Actor, BranchName, Collection, KindCounts, ProjectRecord, Result, SprintId, Task, TaskId,
    Vocabulary,
};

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
    /// The store's folder, which a view answers with a copy of: it can't lend the store's beyond a borrow of it
    working_copy: Option<PathBuf>,
    snapshot: OnceCell<Result<ViewSnapshot>>,
    archive: OnceCell<Result<Vec<Task>>>,
}

/// The view's copy of its collection's part of the store's data.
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

    /// Those of `tasks` of this view's collection, as its record holds them.
    fn own(&self, tasks: Vec<Task>) -> Vec<Task> {
        tasks
            .into_iter()
            .filter(|task| task.collection() == self.collection)
            .collect()
    }

    /// Whether the store holds a task of this view's with the ID `id`.
    fn holds(&self, id: &TaskId) -> bool {
        self.snapshot()
            .is_ok_and(|snapshot| snapshot.record.task(id).is_some())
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

    fn working_copy(&self) -> Option<&Path> {
        self.working_copy.as_deref()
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

    fn sync(&self) -> Result<()> {
        self.base().sync()
    }

    fn ready_tasks(&self) -> Option<Result<Vec<TaskId>>> {
        let ready = self.base().ready_tasks()?;
        Some(ready.map(|ids| ids.into_iter().filter(|id| self.holds(id)).collect()))
    }

    /// The store's search (its index, where it keeps one), keeping this collection's tasks: those found read by ID where
    /// the store reads lazily (ATM-1255), so no copy of its data is made for it
    fn search(&self, text: &SearchText) -> Result<Vec<TaskId>> {
        let found = self.base().search(text)?;
        if let Some(read) = self.read_tasks(&found) {
            let own: std::collections::HashSet<TaskId> =
                read?.into_iter().filter_map(|t| t.id().cloned()).collect();
            return Ok(found.into_iter().filter(|id| own.contains(id)).collect());
        }
        Ok(found.into_iter().filter(|id| self.holds(id)).collect())
    }

    /// The store's page, of this collection's tasks
    fn task_page(&self, query: &TaskPageQuery) -> Option<Result<TaskIdPage>> {
        self.base().task_page(&TaskPageQuery {
            collection: self.collection,
            ..query.clone()
        })
    }

    /// The store's settings, as this collection's record has them
    fn settings_record(&self) -> Option<Result<ProjectRecord>> {
        let settings = self.base().settings_record()?;
        Some(settings.map(|record| collection_record(&record, self.collection)))
    }

    /// The store's, of this collection
    fn read_tasks(&self, ids: &[TaskId]) -> Option<Result<Vec<Task>>> {
        let read = self.base().read_tasks(ids)?;
        Some(read.map(|tasks| self.own(tasks)))
    }

    /// The store's, of this collection
    fn tasks_naming(&self, id: &TaskId) -> Option<Result<Vec<Task>>> {
        let naming = self.base().tasks_naming(id)?;
        Some(naming.map(|tasks| self.own(tasks)))
    }

    fn write_as(&mut self, author: &Actor) {
        self.shared.store.borrow_mut().write_as(author);
    }

    /// The store's counts, for a collection with sprints: only its tasks are in one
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

    /// The store's: both collections sync together
    fn sync_status(&self) -> Option<Result<atm_common::sync_status::SyncStatus>> {
        self.base().sync_status()
    }

    /// The store's, keeping this collection's tasks
    fn clashes(&self) -> Result<Vec<atm_common::clash::FieldClash>> {
        let clashes = self.base().clashes()?;
        Ok(clashes
            .into_iter()
            .filter(|c| self.holds(&c.task))
            .collect())
    }

    /// The store's, for a task of this collection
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
