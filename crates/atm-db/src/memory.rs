//! A store in memory: for atm-lib's tests, and other tools' that shouldn't need files.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

use atm_common::inbox::Inbox;
use atm_common::{ProjectInfo, ProjectRecord, Result, Revision, Task, TaskId, Vocabulary};
use serde_json::{Map, Value};

use crate::interface::Store;
use crate::stamp::{CopyStamp, StoreStamp};

mod local;
mod shared;

use crate::subscription::{OnChange, Subscription};
use crate::working::{ChangeData, WorkLocation, WorkingCopy};
pub use local::MemoryLocalRecord;
pub use shared::SharedMemoryStore;

/// Task data held in memory.
#[derive(Debug, Clone)]
pub struct MemoryStore {
    record: ProjectRecord,
    archive: Vec<Task>,
    vocabulary: Vocabulary,
    listeners: Listeners,
    here: WorkLocation,
    /// The inbox and its archive a test seeds in the inbox's own shape, which the project opens as its inbox
    /// collection's items ([`MemoryStore::holding_inbox`])
    inbox: Inbox,
    inbox_archive: Inbox,
    /// Whether it holds task data: a project's store before `atm db init` holds none, until it is created
    exists: bool,
    /// The clone's other working copies (git worktrees): each one's folder, branch and task data
    copies: Vec<LinkedCopy>,
    /// How many times each part was written: its revision ([`Store::stamp`])
    writes: PartWrites,
    /// What it says of tasks on branches of their own ([`Store::task_branches`]): supported, unless a test plays a
    /// store that keeps the shared branch only
    task_branches: crate::TaskBranchSupport,
    /// Whether it keeps an archive ([`Store::archive_support`]): it does, unless a test plays a store that needs none
    /// (the sidedb store)
    archive_support: crate::ArchiveSupport,
    /// Whether a status's ID may change ([`Store::status_ids`]): it may, unless a test plays a store that fixes them
    /// (the sidedb store)
    status_ids: crate::StatusIdSupport,
    /// What it derives and keeps itself ([`Store::ready_tasks`], [`Store::sprint_counts`]): none, unless a test plays a
    /// store that does (the sidedb store)
    derived: DerivedData,
}

/// What a memory store answers as a store deriving its ready tasks and keeping its sprints' counts would.
#[derive(Debug, Clone, Default)]
struct DerivedData {
    ready: Option<Vec<atm_common::TaskId>>,
    counts: Option<std::collections::BTreeMap<atm_common::SprintId, atm_common::KindCounts>>,
    /// What a store that syncs says of its syncing ([`Store::sync_status`], ATM-1215)
    sync: Option<atm_common::sync_status::SyncStatus>,
    /// The clashes a store that syncs lists ([`Store::clashes`], ATM-1219), each gone once settled
    /// none: it plays a store that keeps no clashes (the JSON store)
    clashes: Option<Vec<atm_common::clash::FieldClash>>,
    /// Each task's revisions, newest first, as a store that records its writes keeps them ([`Store::task_history`],
    /// ATM-1245); none: it plays a store that keeps no history (the JSON store)
    history:
        Option<std::collections::HashMap<TaskId, Vec<atm_common::revision_history::TaskRevision>>>,
    /// The page a store with an index answers every query with ([`Store::task_page`], ATM-1252), and the queries it was
    /// asked, for a test to read; none: it plays a store that keeps no index (the JSON store)
    page: Option<(
        crate::TaskIdPage,
        std::sync::Arc<std::sync::Mutex<Vec<crate::TaskPageQuery>>>,
    )>,
    /// Whether it answers the lazy reads ([`Store::settings_record`], [`Store::read_tasks`], [`Store::tasks_naming`],
    /// ATM-1254) from what it holds, as a store reading a task alone would; it doesn't, unless a test plays one
    lazy: bool,
}

/// How many times each part of a memory store was written since it was made.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct PartWrites {
    tasks: u64,
    archive: u64,
}

/// Another working copy of the clone a memory store plays the main one of.
#[derive(Debug, Clone)]
struct LinkedCopy {
    folder: String,
    branch: Option<atm_common::BranchName>,
    store: MemoryStore,
}

/// Who is told of a memory store's changes: each live subscription's callback, by a number of its own. A clone of the
/// store is another store, with none.
#[derive(Default)]
pub(crate) struct Listeners(Arc<Mutex<Vec<(u64, OnChange)>>>, Arc<AtomicU64>);

impl Clone for Listeners {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl std::fmt::Debug for Listeners {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Listeners({})", lock(&self.0).len())
    }
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A memory store's subscription: dropping it takes its callback off the list.
struct MemorySubscription {
    listeners: Weak<Mutex<Vec<(u64, OnChange)>>>,
    id: u64,
}

impl Drop for MemorySubscription {
    fn drop(&mut self) {
        if let Some(listeners) = self.listeners.upgrade() {
            lock(&listeners).retain(|(id, _)| *id != self.id);
        }
    }
}

impl Listeners {
    pub(crate) fn add(&self, on_change: OnChange) -> Subscription {
        let id = self.1.fetch_add(1, Ordering::Relaxed);
        lock(&self.0).push((id, on_change));
        Subscription::new(MemorySubscription {
            listeners: Arc::downgrade(&self.0),
            id,
        })
    }

    /// The same subscribers, to tell once the lock their owner is under is let go (a clone has none).
    pub(crate) fn clone_shared(&self) -> Self {
        Self(Arc::clone(&self.0), Arc::clone(&self.1))
    }

    /// Tell each one, on the writer's thread, without holding the list's lock.
    pub(crate) fn tell(&self) {
        let callbacks: Vec<OnChange> = lock(&self.0).iter().map(|(_, c)| Arc::clone(c)).collect();
        for on_change in callbacks {
            on_change();
        }
    }
}

impl MemoryStore {
    /// A store with these working and archived tasks, and the settings a task file's `meta` holding `meta` gives.
    ///
    /// # Errors
    /// When `meta`'s vocabularies can't work.
    pub fn new(tasks: Vec<Task>, archive: Vec<Task>, meta: &Map<String, Value>) -> Result<Self> {
        let info: ProjectInfo = serde_json::from_value(Value::Object(meta.clone()))
            .map_err(|e| atm_common::Error::failed(e.to_string()))?;
        Ok(Self {
            vocabulary: Vocabulary::of_info(&info)?,
            record: ProjectRecord::of(info, tasks),
            archive,
            listeners: Listeners::default(),
            here: WorkLocation {
                worktree: None,
                branch: None,
            },
            inbox: Inbox::empty(),
            inbox_archive: Inbox::empty(),
            exists: true,
            copies: Vec::new(),
            writes: PartWrites::default(),
            task_branches: crate::TaskBranchSupport::Supported,
            archive_support: crate::ArchiveSupport::Kept,
            status_ids: crate::StatusIdSupport::Changeable,
            derived: DerivedData::default(),
        })
    }

    /// The same store, answering as one that derives its ready tasks would: these, whatever its tasks say.
    #[must_use]
    pub fn with_ready(mut self, ready: Vec<atm_common::TaskId>) -> Self {
        self.derived.ready = Some(ready);
        self
    }

    /// The same store, answering as one that keeps its sprints' counts would: these, whatever its tasks say.
    #[must_use]
    pub fn with_sprint_counts(
        mut self,
        counts: std::collections::BTreeMap<atm_common::SprintId, atm_common::KindCounts>,
    ) -> Self {
        self.derived.counts = Some(counts);
        self
    }

    /// The same store, answering as one that syncs would: this of its syncing (ATM-1215).
    #[must_use]
    pub fn with_sync_status(mut self, status: atm_common::sync_status::SyncStatus) -> Self {
        self.derived.sync = Some(status);
        self
    }

    /// The same store, listing these clashes as one that syncs would (ATM-1219): each settled one goes, writing
    /// nothing else.
    #[must_use]
    pub fn with_clashes(mut self, clashes: Vec<atm_common::clash::FieldClash>) -> Self {
        self.derived.clashes = Some(clashes);
        self
    }

    /// The same store, keeping a history as one that records its writes would (ATM-1245): these revisions of each
    /// task, newest first, whatever it writes; a task it holds with none listed has none.
    #[must_use]
    pub fn with_history(
        mut self,
        history: impl IntoIterator<Item = (TaskId, Vec<atm_common::revision_history::TaskRevision>)>,
    ) -> Self {
        self.derived.history = Some(history.into_iter().collect());
        self
    }

    /// The same store, answering every page asked of it with `answer`, as one with an index would (ATM-1252), each
    /// query it is asked kept in `asked`.
    #[must_use]
    pub fn with_page(
        mut self,
        answer: crate::TaskIdPage,
        asked: std::sync::Arc<std::sync::Mutex<Vec<crate::TaskPageQuery>>>,
    ) -> Self {
        self.derived.page = Some((answer, asked));
        self
    }

    /// The same store, answering the lazy reads from what it holds, as a store that reads a task alone would (the sidedb
    /// store, ATM-1254).
    #[must_use]
    pub fn reading_lazily(mut self) -> Self {
        self.derived.lazy = true;
        self
    }

    /// The same store, saying this of tasks on branches of their own (ATM-1132).
    #[must_use]
    pub fn with_task_branches(mut self, support: crate::TaskBranchSupport) -> Self {
        self.task_branches = support;
        self
    }

    /// The same store, saying this of an archive (ATM-1083).
    #[must_use]
    pub fn with_archive_support(mut self, support: crate::ArchiveSupport) -> Self {
        self.archive_support = support;
        self
    }

    /// The same store, saying this of its statuses' IDs (ATM-1086).
    #[must_use]
    pub fn with_status_ids(mut self, support: crate::StatusIdSupport) -> Self {
        self.status_ids = support;
        self
    }

    /// A store holding no task data yet, as a project's before `atm db init`: its first data is what
    /// [`Store::create`] writes.
    ///
    /// # Panics
    /// Never: the default vocabularies always work.
    #[must_use]
    pub fn without_data() -> Self {
        let mut store = Self::new(Vec::new(), Vec::new(), &Map::new()).expect("the defaults work");
        store.exists = false;
        store
    }

    /// The same store with this inbox and inbox archive, in the inbox's own shape: what its project opens as the
    /// inbox collection's items ([`MemoryStore::holding_inbox`]).
    #[must_use]
    pub fn with_inbox(mut self, inbox: Inbox, archive: Inbox) -> Self {
        self.inbox = inbox;
        self.inbox_archive = archive;
        self
    }

    /// The same store holding the inbox it was given ([`MemoryStore::with_inbox`]) as the `inbox` collection's items
    /// (ADR-020): each item a task ([`atm_common::inbox::InboxItem::to_task`]) saying it is the inbox's, the archive's
    /// archived. What a project in memory opens, as `atm db migrate` rewrites a project's inbox files (ATM-1170).
    #[must_use]
    pub fn holding_inbox(mut self) -> Self {
        let items = |inbox: &Inbox| -> Vec<Task> {
            inbox
                .items()
                .iter()
                .map(|item| {
                    let mut task = item.to_task(&TaskId::new_uuid());
                    task.set_collection(atm_common::Collection::Inbox);
                    task
                })
                .collect()
        };
        self.record.tasks_mut().extend(items(&self.inbox));
        self.archive.extend(items(&self.inbox_archive));
        self.inbox = Inbox::empty();
        self.inbox_archive = Inbox::empty();
        self
    }

    /// The same store, as the working copy in this folder, on this branch: so a test can play one worktree of a clone
    /// whose local record ([`MemoryLocalRecord::with_claims`]) another worktree wrote (T-202). Without it, the store is
    /// in no working copy; a folder or a branch that isn't one is none.
    #[must_use]
    pub fn with_here(mut self, worktree: &str, branch: &str) -> Self {
        self.here = WorkLocation {
            worktree: atm_common::WorktreePath::parse(worktree).ok(),
            branch: atm_common::BranchName::parse(branch).ok(),
        };
        self
    }

    /// The same store as the main working copy of a clone (in `with_here`'s folder) that has another working copy in
    /// `folder`, on `branch` (none: a detached head), holding `store`'s task data. Called again, it adds another.
    #[must_use]
    pub fn with_copy(mut self, folder: &str, branch: Option<&str>, store: MemoryStore) -> Self {
        self.copies.push(LinkedCopy {
            folder: folder.into(),
            branch: branch.and_then(|b| atm_common::BranchName::parse(b).ok()),
            store,
        });
        self
    }

    /// The store of the working copy in `folder`: this one's, or another copy's.
    fn copy_at(&self, folder: &str) -> Option<&Self> {
        if self
            .here
            .worktree
            .as_ref()
            .is_some_and(|here| here.as_str() == folder)
        {
            return Some(self);
        }
        self.copies
            .iter()
            .find(|c| c.folder == folder)
            .map(|c| &c.store)
    }

    /// The clone's working copies, main first (this one, then those `with_copy` added); none when it has no other:
    /// what the memory scheme's local record lists.
    #[must_use]
    pub fn working_copies(&self) -> Vec<WorkingCopy> {
        if self.copies.is_empty() {
            return Vec::new();
        }
        let main = WorkingCopy {
            path: self
                .here
                .worktree
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default(),
            branch: self.here.branch.clone(),
            main: true,
        };
        std::iter::once(main)
            .chain(self.copies.iter().map(|c| WorkingCopy {
                path: c.folder.clone(),
                branch: c.branch.clone(),
                main: false,
            }))
            .collect()
    }

    fn tasks(&self) -> impl Iterator<Item = &Task> {
        self.record.tasks().iter()
    }
}

impl Store for MemoryStore {
    fn vocabulary(&self) -> Result<&Vocabulary> {
        Ok(&self.vocabulary)
    }

    fn list_tasks(&self) -> Result<Vec<&Task>> {
        Ok(self.tasks().collect())
    }

    fn get_task(&self, id: &atm_common::TaskId) -> Result<Option<&Task>> {
        Ok(self.tasks().find(|t| t.id() == Some(id)))
    }

    fn working_copy(&self) -> Option<&std::path::Path> {
        self.here
            .worktree
            .as_ref()
            .map(|here| std::path::Path::new(here.as_str()))
    }

    fn archive_support(&self) -> crate::ArchiveSupport {
        self.archive_support
    }

    fn status_ids(&self) -> crate::StatusIdSupport {
        self.status_ids
    }

    fn task_branches(&self) -> crate::TaskBranchSupport {
        self.task_branches
    }

    fn exists(&self) -> bool {
        self.exists
    }

    fn create(&mut self, record: &ProjectRecord) -> Result<()> {
        if self.exists {
            return Err(atm_common::Error::failed(
                "the project has task data already",
            ));
        }
        self.vocabulary = Vocabulary::of_record(record)?;
        self.record = record.clone();
        self.exists = true;
        self.writes.tasks += 1;
        self.listeners.tell();
        Ok(())
    }

    fn get_archived_task(&self, id: &atm_common::TaskId) -> Result<Option<&Task>> {
        Ok(crate::jsongit::files::last_with_id(&self.archive, id))
    }

    fn list_archived(&self) -> Result<Vec<&Task>> {
        Ok(self.archive.iter().collect())
    }

    fn record(&self) -> Result<&ProjectRecord> {
        Ok(&self.record)
    }

    fn copy_tasks(&self, folder: &str) -> Vec<Task> {
        self.copy_at(folder)
            .map(|s| s.tasks().cloned().collect())
            .unwrap_or_default()
    }

    fn copy_store(&self, folder: &str) -> Result<Box<dyn Store>> {
        self.copy_at(folder)
            .map(|s| Box::new(s.clone()) as Box<dyn Store>)
            .ok_or_else(|| atm_common::Error::failed(format!("no working copy in {folder}")))
    }

    fn stored_size(&self) -> crate::interface::StoredSize {
        crate::interface::StoredSize::default()
    }

    fn change(&mut self, change: &mut dyn FnMut(&mut ChangeData) -> Result<()>) -> Result<()> {
        let archive = ProjectRecord::of(atm_common::ProjectInfo::default(), self.archive.clone());
        let mut work = ChangeData::new(
            self.record.clone(),
            self.here.clone(),
            atm_common::ByteCount::default(),
            Box::new(move || Ok(archive.clone())),
        );
        change(&mut work)?;
        if let Some(archive) = work.changed_archive() {
            self.archive = archive.tasks().to_vec();
            self.writes.archive += 1;
        }
        self.vocabulary = Vocabulary::of_record(&work.record)?;
        if work.record != self.record {
            self.record = std::mem::take(&mut work.record);
            self.writes.tasks += 1;
        }
        self.listeners.tell();
        work.take_deferred().map_or(Ok(()), Err)
    }

    fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        Ok(self.listeners.add(on_change))
    }

    fn ready_tasks(&self) -> Option<Result<Vec<atm_common::TaskId>>> {
        self.derived.ready.clone().map(Ok)
    }

    fn task_page(&self, query: &crate::TaskPageQuery) -> Option<Result<crate::TaskIdPage>> {
        let (answer, asked) = self.derived.page.as_ref()?;
        asked
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(query.clone());
        Some(Ok(answer.clone()))
    }

    fn settings_record(&self) -> Option<Result<ProjectRecord>> {
        self.derived
            .lazy
            .then(|| Ok(self.record.with_tasks(Vec::new())))
    }

    fn read_tasks(&self, ids: &[TaskId]) -> Option<Result<Vec<Task>>> {
        self.derived.lazy.then(|| {
            Ok(self
                .record
                .tasks()
                .iter()
                .filter(|t| t.id().is_some_and(|id| ids.contains(id)))
                .cloned()
                .collect())
        })
    }

    fn tasks_naming(&self, id: &TaskId) -> Option<Result<Vec<Task>>> {
        let names = |t: &Task| {
            t.dependencies()
                .chain(t.related())
                .chain(t.duplicate_of())
                .any(|r| r == id)
        };
        self.derived.lazy.then(|| {
            Ok(self
                .record
                .tasks()
                .iter()
                .filter(|t| names(t))
                .cloned()
                .collect())
        })
    }

    fn sprint_counts(
        &self,
    ) -> Option<Result<std::collections::BTreeMap<atm_common::SprintId, atm_common::KindCounts>>>
    {
        self.derived.counts.clone().map(Ok)
    }

    fn sync_status(&self) -> Option<Result<atm_common::sync_status::SyncStatus>> {
        self.derived.sync.clone().map(Ok)
    }

    fn clashes(&self) -> Result<Vec<atm_common::clash::FieldClash>> {
        Ok(self.derived.clashes.clone().unwrap_or_default())
    }

    /// The task's listed revisions, the newest `limit`; a task it doesn't hold is `NotFound`, as sidedb's
    fn task_history(
        &self,
        id: &TaskId,
        limit: std::num::NonZeroU32,
    ) -> Option<Result<atm_common::revision_history::TaskRevisions>> {
        let history = self.derived.history.as_ref()?;
        if self.record.task(id).is_none() {
            return Some(Err(atm_common::Error::NotFound(format!("no task {id}"))));
        }
        let revisions = history.get(id).cloned().unwrap_or_default();
        Some(Ok(atm_common::revision_history::TaskRevisions::newest(
            revisions, limit, false,
        )))
    }

    /// The clash goes; one it doesn't list (settled already) is a conflict, as sidedb's. A store playing one without
    /// clashes refuses it as the default does
    fn settle(
        &mut self,
        clash: &atm_common::clash::ClashId,
        _value: Option<&atm_common::clash::ClashValue>,
    ) -> Result<()> {
        let Some(clashes) = self.derived.clashes.as_mut() else {
            return Err(atm_common::Error::NotFound(format!(
                "no clash {}: this project's store keeps none",
                clash.as_str()
            )));
        };
        let before = clashes.len();
        clashes.retain(|c| &c.id != clash);
        if clashes.len() == before {
            return Err(atm_common::Error::Conflict(format!(
                "the clash {} changed or was settled since",
                clash.as_str()
            )));
        }
        self.writes.tasks += 1;
        self.listeners.tell();
        Ok(())
    }

    /// Each part's revision is how many times it was written; a store without task data has none.
    fn stamp(&self) -> StoreStamp {
        if !self.exists {
            return StoreStamp::default();
        }
        let copies = self
            .working_copies()
            .into_iter()
            .map(|copy| {
                let writes = self.copy_at(&copy.path).map(|s| s.writes.tasks);
                CopyStamp(copy, writes.map(Revision::counted))
            })
            .collect();
        StoreStamp {
            tasks: Some(Revision::counted(self.writes.tasks)),
            archive: Some(Revision::counted(self.writes.archive)),
            claims: None,
            head: None,
            copies,
            // Its inbox's items are its tasks', stamped with them
            inbox: None,
            size: atm_common::ByteCount::of_text(&atm_common::json_text::to_json(&self.record)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn task(v: Value) -> Task {
        serde_json::from_value(v).expect("a task")
    }

    fn record(v: Value) -> ProjectRecord {
        serde_json::from_value(v).expect("a record")
    }

    /// A memory store keeps nothing measurable: no size (what every store promises is `interface::tests`)
    #[test]
    fn a_memory_store_has_no_stored_size() {
        let store =
            MemoryStore::new(vec![task(json!({"id": "T-2"}))], Vec::new(), &Map::new()).unwrap();
        assert_eq!(store.stored_size(), crate::interface::StoredSize::default());
    }

    /// Each part's revision moves with that part's writes only, so what depends on one part (a page's tasks) isn't
    /// moved by another's; a store without data has none, and its size is its working tasks'. The claims are the local
    /// record's ([`MemoryLocalRecord`]), the inbox a store of its own (ADR-019).
    #[test]
    fn each_parts_revision_moves_with_its_own_writes_only() {
        assert_eq!(MemoryStore::without_data().stamp(), StoreStamp::default());
        let mut store = MemoryStore::new(Vec::new(), Vec::new(), &Map::new()).unwrap();
        let at = |n| Some(Revision::counted(n));
        let first = store.stamp();
        assert_eq!(
            (
                first.tasks.clone(),
                first.archive.clone(),
                first.claims.clone(),
                first.inbox.clone()
            ),
            (at(0), at(0), None, None)
        );
        assert!(first.has_tasks() && first.head.is_none() && first.copies.is_empty());
        let stored = atm_common::json_text::to_json(store.record().unwrap());
        assert_eq!(first.size, atm_common::ByteCount::of_text(&stored));
        store.change(&mut |_| Ok(())).unwrap();
        assert_eq!(
            store.stamp(),
            first,
            "a change that changes nothing moves nothing"
        );
        store
            .change(&mut |work| {
                work.tasks().push(task(json!({"id": "T-1"})));
                Ok(())
            })
            .unwrap();
        let added = store.stamp();
        assert_eq!((added.tasks, added.claims), (at(1), None));
        assert!(added.size > first.size);
        let mut created = MemoryStore::without_data();
        created.create(&record(json!({"tasks": []}))).unwrap();
        assert_eq!(
            created.stamp().tasks,
            at(1),
            "its first data is its first write"
        );
    }

    /// A clone's other working copies are stamped by their own task data, main first
    #[test]
    fn each_working_copy_is_stamped_by_its_own_task_writes() {
        let empty = || MemoryStore::new(Vec::new(), Vec::new(), &Map::new()).unwrap();
        let mut other = empty();
        other
            .change(&mut |work| {
                work.tasks().push(task(json!({"id": "T-2"})));
                Ok(())
            })
            .unwrap();
        let main = empty()
            .with_here("/repo", "main")
            .with_copy("/wt/a", Some("agent-a"), other);
        let copies: Vec<(String, Option<Revision>)> = main
            .stamp()
            .copies
            .into_iter()
            .map(|CopyStamp(copy, revision)| (copy.path, revision))
            .collect();
        assert_eq!(
            copies,
            [
                ("/repo".to_string(), Some(Revision::counted(0))),
                ("/wt/a".to_string(), Some(Revision::counted(1)))
            ]
        );
    }

    #[test]
    fn a_change_is_made_in_the_working_copy_the_store_was_given() {
        let here = |store: &mut MemoryStore| {
            let mut seen = None;
            store
                .change(&mut |work| {
                    seen = Some(work.here().clone());
                    Ok(())
                })
                .unwrap();
            seen.unwrap()
        };
        let mut none = MemoryStore::new(Vec::new(), Vec::new(), &Map::new()).unwrap();
        assert_eq!(
            here(&mut none),
            WorkLocation {
                worktree: None,
                branch: None
            }
        );
        let mut linked = none.with_here("/wt/agent-2", "agent-2");
        assert_eq!(
            here(&mut linked),
            WorkLocation {
                worktree: Some(atm_common::WorktreePath::parse("/wt/agent-2").unwrap()),
                branch: Some(atm_common::BranchName::parse("agent-2").unwrap())
            }
        );
    }

    /// T-555: a memory store is told by its own writes; a failed one, a clone's or a dropped subscription's isn't
    #[test]
    fn a_memory_store_tells_its_writes_to_its_subscriptions() {
        let mut store = MemoryStore::new(Vec::new(), Vec::new(), &Map::new()).unwrap();
        let (on_change, received) = crate::test_support::told();
        let subscription = store.subscribe(on_change).unwrap();
        let mut clone = store.clone();
        clone.change(&mut |_| Ok(())).unwrap();
        assert!(received.try_recv().is_err(), "a clone is another store");
        let _ = store.change(&mut |_| Err(atm_common::Error::failed("no")));
        assert!(received.try_recv().is_err(), "nothing written");
        store
            .change(&mut |work| {
                work.tasks().push(task(json!({"id": "T-1"})));
                Ok(())
            })
            .unwrap();
        assert!(received.try_recv().is_ok(), "told, on the writer's thread");
        drop(subscription);
        store.change(&mut |_| Ok(())).unwrap();
        assert!(received.try_recv().is_err(), "nothing once dropped");
        // Shown with how many listen; a subscription that outlives its store is dropped all the same
        let (on_change, _received) = crate::test_support::told();
        let outliving = store.subscribe(on_change).unwrap();
        assert!(format!("{store:?}").contains("Listeners(1)"), "{store:?}");
        drop(store);
        drop(outliving);
    }

    /// A store without data, as a project's before `atm db init`: its first data is what it is created with, once
    #[test]
    fn a_store_without_data_is_created_once_with_its_first_data() {
        let mut store = MemoryStore::without_data();
        assert!(!store.exists());
        let (on_change, received) = crate::test_support::told();
        let _subscription = store.subscribe(on_change).unwrap();
        let bad = record(json!({"meta": {"types": []}, "tasks": []}));
        assert!(store.create(&bad).is_err());
        assert!(
            !store.exists(),
            "vocabularies that can't work: nothing created"
        );
        let first =
            json!({"meta": {"project": "x", "default_priority": "P1"}, "tasks": [{"id": "T-1"}]});
        store.create(&record(first.clone())).unwrap();
        assert!(store.exists() && received.try_recv().is_ok());
        assert_eq!(json!(store.record().unwrap()), first);
        let first = record(first);
        assert_eq!(store.vocabulary().unwrap().default_priority, "P1");
        assert_eq!(
            store.create(&first).unwrap_err().to_string(),
            "the project has task data already"
        );
        assert!(
            MemoryStore::new(Vec::new(), Vec::new(), &Map::new())
                .unwrap()
                .exists()
        );
    }

    /// The main working copy of a clone with others: each listed, main first, with its tasks and as a store of its own
    #[test]
    fn a_main_working_copy_lists_the_others_with_their_tasks() {
        let empty = || MemoryStore::new(Vec::new(), Vec::new(), &Map::new()).unwrap();
        assert!(
            empty().working_copies().is_empty(),
            "a clone without others"
        );
        let other =
            MemoryStore::new(vec![task(json!({"id": "T-2"}))], Vec::new(), &Map::new()).unwrap();
        let main = MemoryStore::new(vec![task(json!({"id": "T-1"}))], Vec::new(), &Map::new())
            .unwrap()
            .with_here("/repo", "main")
            .with_copy("/wt/a", Some("agent-a"), other)
            .with_copy("/wt/b", None, empty());
        assert_eq!(
            json!(main.working_copies()),
            json!([
                {"path": "/repo", "branch": "main", "main": true},
                {"path": "/wt/a", "branch": "agent-a", "main": false},
                {"path": "/wt/b", "branch": null, "main": false},
            ])
        );
        assert_eq!(main.copy_tasks("/repo"), [task(json!({"id": "T-1"}))]);
        assert_eq!(main.copy_tasks("/wt/a"), [task(json!({"id": "T-2"}))]);
        assert_eq!(main.copy_tasks("/elsewhere"), Vec::<Task>::new());
        let a = main.copy_store("/wt/a").unwrap();
        let t2 = atm_common::TaskId::parse("T-2").unwrap();
        assert!(a.get_task(&t2).unwrap().is_some());
        assert_eq!(
            main.copy_store("/elsewhere").err().unwrap().to_string(),
            "no working copy in /elsewhere"
        );
    }
}
