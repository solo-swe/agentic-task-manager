//! A store in memory (the Python atm's `db/memory.py`): for atm-lib's tests, and other tools' that shouldn't need files.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

use atm_common::{Result, Task, Vocabulary};
use serde_json::{Map, Value, json};

use crate::interface::Store;
use crate::subscription::{OnChange, Subscription};
use crate::working::{ChangeData, WorkLocation};

/// Task data held in memory.
#[derive(Debug, Clone)]
pub struct MemoryStore {
    document: Value,
    archive: Vec<Task>,
    claims_store: Map<String, Value>,
    vocabulary: Vocabulary,
    listeners: Listeners,
    here: WorkLocation,
    /// The inbox and its archive (ATM-759)
    inbox: Value,
    inbox_archive: Value,
    /// Whether it holds task data: a project's store before `atm db init` holds none, until it is created
    exists: bool,
    /// The clone's other working copies (git worktrees): each one's folder, branch and task data
    copies: Vec<WorkingCopy>,
}

/// Another working copy of the clone a memory store plays the main one of.
#[derive(Debug, Clone)]
struct WorkingCopy {
    folder: String,
    branch: Option<String>,
    store: MemoryStore,
}

/// Who is told of a memory store's changes: each live subscription's callback, by a number of its own. A clone of the
/// store is another store, with none.
#[derive(Default)]
struct Listeners(Arc<Mutex<Vec<(u64, OnChange)>>>, Arc<AtomicU64>);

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

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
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
    fn add(&self, on_change: OnChange) -> Subscription {
        let id = self.1.fetch_add(1, Ordering::Relaxed);
        lock(&self.0).push((id, on_change));
        Subscription::new(MemorySubscription {
            listeners: Arc::downgrade(&self.0),
            id,
        })
    }

    /// Tell each one, on the writer's thread, without holding the list's lock.
    fn tell(&self) {
        let callbacks: Vec<OnChange> = lock(&self.0).iter().map(|(_, c)| Arc::clone(c)).collect();
        for on_change in callbacks {
            on_change();
        }
    }
}

impl MemoryStore {
    /// A store with these working and archived tasks, and the vocabularies of `meta`.
    ///
    /// # Errors
    /// When `meta`'s vocabularies can't work.
    pub fn new(tasks: Vec<Task>, archive: Vec<Task>, meta: &Map<String, Value>) -> Result<Self> {
        let claims_store = ["claims", "completed", "waiting", "resolved", "hints"]
            .into_iter()
            .map(|k| (k.to_string(), Value::Object(Map::new())))
            .collect();
        Ok(Self {
            document: json!({"meta": meta, "tasks": Value::Array(tasks.into_iter().map(Value::Object).collect())}),
            archive,
            claims_store,
            vocabulary: Vocabulary::of_meta(meta)?,
            listeners: Listeners::default(),
            here: WorkLocation {
                worktree: None,
                branch: None,
            },
            inbox: atm_common::inbox::empty_inbox(),
            inbox_archive: atm_common::inbox::empty_inbox(),
            exists: true,
            copies: Vec::new(),
        })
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

    /// The same store with this inbox and inbox archive (ATM-759).
    #[must_use]
    pub fn with_inbox(mut self, inbox: Value, archive: Value) -> Self {
        self.inbox = inbox;
        self.inbox_archive = archive;
        self
    }

    /// The same store, as the working copy in this folder, on this branch: so a test can play one worktree of a clone
    /// whose claims store (`with_claims`) another worktree wrote (T-202). Without it, the store is in no working copy.
    #[must_use]
    pub fn with_here(mut self, worktree: &str, branch: &str) -> Self {
        self.here = WorkLocation {
            worktree: Some(worktree.into()),
            branch: Some(branch.into()),
        };
        self
    }

    /// The same store as the main working copy of a clone (in `with_here`'s folder) that has another working copy in
    /// `folder`, on `branch` (none: a detached head), holding `store`'s task data. Called again, it adds another.
    #[must_use]
    pub fn with_copy(mut self, folder: &str, branch: Option<&str>, store: MemoryStore) -> Self {
        self.copies.push(WorkingCopy {
            folder: folder.into(),
            branch: branch.map(Into::into),
            store,
        });
        self
    }

    /// The store of the working copy in `folder`: this one's, or another copy's.
    fn copy_at(&self, folder: &str) -> Option<&Self> {
        if self.here.worktree.as_deref() == Some(folder) {
            return Some(self);
        }
        self.copies
            .iter()
            .find(|c| c.folder == folder)
            .map(|c| &c.store)
    }

    /// The same store with this claims store.
    #[must_use]
    pub fn with_claims(mut self, claims_store: Map<String, Value>) -> Self {
        self.claims_store = claims_store;
        self
    }

    /// The claims store as the last change left it.
    #[must_use]
    pub fn claims_store(&self) -> &Map<String, Value> {
        &self.claims_store
    }

    fn tasks(&self) -> impl Iterator<Item = &Task> {
        self.document["tasks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_object)
    }
}

fn objects(list: &Value) -> Vec<Task> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .cloned()
        .collect()
}

impl Store for MemoryStore {
    fn vocabulary(&self) -> Result<&Vocabulary> {
        Ok(&self.vocabulary)
    }

    fn list_tasks(&self) -> Result<Vec<&Task>> {
        Ok(self.tasks().collect())
    }

    fn get_task(&self, id: &str) -> Result<Option<&Task>> {
        Ok(self
            .tasks()
            .find(|t| t.get("id").and_then(Value::as_str) == Some(id)))
    }

    fn working_copy(&self) -> Option<&std::path::Path> {
        self.here.worktree.as_deref().map(std::path::Path::new)
    }

    fn exists(&self) -> bool {
        self.exists
    }

    fn create(&mut self, document: &Value) -> Result<()> {
        if self.exists {
            return Err(atm_common::Error::failed(
                "the project has task data already",
            ));
        }
        self.vocabulary = Vocabulary::of_document(document)?;
        self.document = document.clone();
        self.exists = true;
        self.listeners.tell();
        Ok(())
    }

    fn get_archived_task(&self, id: &str) -> Result<Option<&Task>> {
        Ok(crate::jsongit::files::last_with_id(&self.archive, id))
    }

    fn list_archived(&self) -> Result<Vec<&Task>> {
        Ok(self.archive.iter().collect())
    }

    fn document(&self) -> Result<&Value> {
        Ok(&self.document)
    }

    fn read_claims(&self) -> Map<String, Value> {
        self.claims_store.clone()
    }

    fn working_copies(&self) -> Vec<Value> {
        if self.copies.is_empty() {
            return Vec::new();
        }
        let main = json!({"path": self.here.worktree, "branch": self.here.branch, "main": true});
        std::iter::once(main)
            .chain(
                self.copies
                    .iter()
                    .map(|c| json!({"path": c.folder, "branch": c.branch, "main": false})),
            )
            .collect()
    }

    fn copy_tasks(&self, folder: &str) -> Vec<Value> {
        self.copy_at(folder)
            .map(|s| s.tasks().cloned().map(Value::Object).collect())
            .unwrap_or_default()
    }

    fn copy_store(&self, folder: &str) -> Result<Box<dyn Store>> {
        self.copy_at(folder)
            .map(|s| Box::new(s.clone()) as Box<dyn Store>)
            .ok_or_else(|| atm_common::Error::failed(format!("no working copy in {folder}")))
    }

    fn sizes(&self) -> (u64, u64) {
        (0, 0)
    }

    fn inbox(&self, archived: bool) -> Result<Value> {
        Ok(if archived {
            self.inbox_archive.clone()
        } else {
            self.inbox.clone()
        })
    }

    fn change(&mut self, change: &mut dyn FnMut(&mut ChangeData) -> Result<()>) -> Result<()> {
        let archive = json!({"meta": {}, "tasks": self.archive});
        let (inbox, inbox_archive) = (self.inbox.clone(), self.inbox_archive.clone());
        let mut work = ChangeData::new(
            self.document.clone(),
            self.claims_store.clone(),
            self.here.clone(),
            0,
            Box::new(move || Ok(archive.clone())),
        )
        .with_inbox(
            Box::new(move || Ok(inbox.clone())),
            Box::new(move || Ok(inbox_archive.clone())),
        );
        change(&mut work)?;
        if let Some(archive) = work.changed_archive() {
            self.archive = objects(&archive["tasks"]);
        }
        if let Some(inbox) = work.changed_inbox() {
            self.inbox = inbox.clone();
        }
        if let Some(archive) = work.changed_inbox_archive() {
            self.inbox_archive = archive.clone();
        }
        self.vocabulary = Vocabulary::of_document(&work.document)?;
        self.document = std::mem::take(&mut work.document);
        self.claims_store = std::mem::take(&mut work.claims_store);
        self.listeners.tell();
        work.take_deferred().map_or(Ok(()), Err)
    }

    fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        Ok(self.listeners.add(on_change))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(v: Value) -> Task {
        match v {
            Value::Object(map) => map,
            other => panic!("not a task: {other}"),
        }
    }

    #[test]
    fn a_memory_store_holds_what_it_was_given() {
        let store = MemoryStore::new(
            vec![task(json!({"id": "T-2"}))],
            vec![task(json!({"id": "T-1"}))],
            &Map::new(),
        )
        .unwrap();
        assert_eq!(store.list_tasks().unwrap().len(), 1);
        assert!(store.get_task("T-2").unwrap().is_some());
        assert!(store.get_archived_task("T-1").unwrap().is_some());
        assert_eq!(store.vocabulary().unwrap().default_priority, "P2");
        assert_eq!(store.document().unwrap()["tasks"][0]["id"], "T-2");
        assert_eq!(store.sizes(), (0, 0));
    }

    #[test]
    fn a_change_is_kept_in_memory() {
        let mut store = MemoryStore::new(Vec::new(), Vec::new(), &Map::new()).unwrap();
        store
            .change(&mut |work| {
                work.tasks().push(json!({"id": "T-1"}));
                work.claims_store
                    .insert("claims".into(), json!({"T-1": {}}));
                Ok(())
            })
            .unwrap();
        assert!(store.get_task("T-1").unwrap().is_some());
        assert_eq!(store.read_claims()["claims"], json!({"T-1": {}}));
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
                worktree: Some("/wt/agent-2".into()),
                branch: Some("agent-2".into())
            }
        );
    }

    /// T-555: a memory store is told by its own writes; a failed one, a clone's or a dropped subscription's isn't
    #[test]
    fn a_memory_store_tells_its_writes_to_its_subscriptions() {
        let mut store = MemoryStore::new(Vec::new(), Vec::new(), &Map::new()).unwrap();
        let (on_change, received) = crate::subscription::told();
        let subscription = store.subscribe(on_change).unwrap();
        let mut clone = store.clone();
        clone.change(&mut |_| Ok(())).unwrap();
        assert!(received.try_recv().is_err(), "a clone is another store");
        let _ = store.change(&mut |_| Err(atm_common::Error::failed("no")));
        assert!(received.try_recv().is_err(), "nothing written");
        store
            .change(&mut |work| {
                work.tasks().push(json!({"id": "T-1"}));
                Ok(())
            })
            .unwrap();
        assert!(received.try_recv().is_ok(), "told, on the writer's thread");
        drop(subscription);
        store.change(&mut |_| Ok(())).unwrap();
        assert!(received.try_recv().is_err(), "nothing once dropped");
    }

    /// A store without data, as a project's before `atm db init`: its first data is what it is created with, once
    #[test]
    fn a_store_without_data_is_created_once_with_its_first_data() {
        let mut store = MemoryStore::without_data();
        assert!(!store.exists());
        let (on_change, received) = crate::subscription::told();
        let _subscription = store.subscribe(on_change).unwrap();
        let bad = json!({"meta": {"types": []}, "tasks": []});
        assert!(store.create(&bad).is_err());
        assert!(
            !store.exists(),
            "vocabularies that can't work: nothing created"
        );
        let first =
            json!({"meta": {"project": "x", "default_priority": "P1"}, "tasks": [{"id": "T-1"}]});
        store.create(&first).unwrap();
        assert!(store.exists() && received.try_recv().is_ok());
        assert_eq!(store.document().unwrap(), &first);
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
        assert_eq!(
            empty().working_copies(),
            Vec::<Value>::new(),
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
            main.working_copies(),
            [
                json!({"path": "/repo", "branch": "main", "main": true}),
                json!({"path": "/wt/a", "branch": "agent-a", "main": false}),
                json!({"path": "/wt/b", "branch": null, "main": false}),
            ]
        );
        assert_eq!(main.copy_tasks("/repo"), [json!({"id": "T-1"})]);
        assert_eq!(main.copy_tasks("/wt/a"), [json!({"id": "T-2"})]);
        assert_eq!(main.copy_tasks("/elsewhere"), Vec::<Value>::new());
        let a = main.copy_store("/wt/a").unwrap();
        assert!(a.get_task("T-2").unwrap().is_some());
        assert_eq!(
            main.copy_store("/elsewhere").err().unwrap().to_string(),
            "no working copy in /elsewhere"
        );
    }
}
