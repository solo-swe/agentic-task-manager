mod folder;
mod references;
mod runtime;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use atm_common::subscription::{OnChange, Subscription};
use atm_common::{
    Actor, Clock, Collection, Environment, Error, Instant, PathText, Processes, ProjectAddress,
    ProjectConfig, Result,
};
use atm_db::working::ChangeData;
use atm_db::{ChangeSet, LocalRecord, SharedStore, Store, StoreRegistry, StoreStamp, StoreView};
use atm_review::ReviewStore;
use atm_vcs::Vcs;

pub use runtime::{ListedWorkspace, ProjectRuntime};

const NO_OTHER_COLLECTION: &str =
    "a copy of the project on another working copy's tasks has no other collection";

pub(crate) struct ProjectParts {
    /// The view of its task store's items of the collection it works on (ADR-020): the `tasks` collection's when it is
    /// built.
    pub store: StoreView,
    /// The view of the same store's items of the other collection: the `inbox`, what a person noted for later, when it
    /// is built. None for a copy of the project on another working copy's tasks, which are all it is read for.
    pub other: Option<StoreView>,
    /// What stays on the machine (ADR-017 §4, ATM-1079): the clone's working copies and the claims taken in them,
    /// shared with a copy of the project on another working copy's tasks.
    pub local: Arc<dyn LocalRecord>,
    /// Its version control: none for a project outside one.
    pub vcs: Option<Vcs>,
    /// Where its reviews are kept: shared by everything that reads or writes them.
    pub reviews: Arc<Mutex<dyn ReviewStore + Send>>,
}

fn open_store(config: &ProjectConfig, stores: &StoreRegistry) -> Result<Box<dyn Store>> {
    stores
        .open_store(crate::stores::store_key(config), config)
        .map_err(|e| match (&e, config.root()) {
            (Error::Invalid(_), Some(root)) => {
                Error::Invalid(format!("{}: {e}", atm_db::open::config_path(&root).shown()))
            }
            _ => e,
        })
}

pub(crate) fn collection_views(store: Box<dyn Store>) -> (StoreView, StoreView) {
    let shared = SharedStore::new(store);
    (
        shared.filtered_view(Collection::Tasks),
        shared.filtered_view(Collection::Inbox),
    )
}

/// A project, as atm-lib works on it: everything goes through its store; changes are recorded as its actor's, at its
/// runtime's clock's time.
pub struct Project {
    parts: ProjectParts,
    collection: Collection,
    actor: Option<Actor>,
    runtime: Arc<dyn ProjectRuntime>,
    address: Option<ProjectAddress>,
    config: ProjectConfig,
    root: Option<PathBuf>,
}

impl Project {
    #[must_use]
    pub(crate) fn of_parts(
        parts: ProjectParts,
        config: ProjectConfig,
        runtime: Arc<dyn ProjectRuntime>,
        address: Option<ProjectAddress>,
    ) -> Self {
        Self {
            parts,
            collection: Collection::Tasks,
            actor: None,
            runtime,
            address,
            root: config.root(),
            config,
        }
    }

    /// The project `config` says, its parts built by their factories, run in `runtime`, which found it at `address`.
    /// Nothing is read until its data is asked for.
    ///
    /// # Errors
    /// A part atm doesn't know, or one its factory refuses (the task folder's checks, a symlinked reviews folder).
    pub fn open(
        config: ProjectConfig,
        runtime: Arc<dyn ProjectRuntime>,
        address: Option<ProjectAddress>,
    ) -> Result<Self> {
        let (tasks, inbox) = collection_views(open_store(&config, runtime.stores())?);
        let parts = ProjectParts {
            store: tasks,
            other: Some(inbox),
            local: runtime.stores().open_local_record(&config)?,
            vcs: Some(atm_vcs::open(&config, runtime.git().clone())?),
            reviews: atm_review::open::open(
                &config,
                Arc::clone(runtime.clock()),
                runtime.git().clone(),
            )?,
        };
        Ok(Self::of_parts(parts, config, runtime, address))
    }

    #[must_use]
    pub(crate) fn on_store(&self, store: Box<dyn Store>) -> Self {
        let parts = ProjectParts {
            store: SharedStore::new(store).filtered_view(self.collection),
            other: None,
            local: Arc::clone(&self.parts.local),
            vcs: None,
            reviews: Arc::clone(&self.parts.reviews),
        };
        Self::of_parts(parts, self.config.clone(), self.shared_runtime(), None)
    }

    /// The atm it runs in.
    #[must_use]
    pub fn runtime(&self) -> &dyn ProjectRuntime {
        &*self.runtime
    }

    #[must_use]
    pub(crate) fn shared_runtime(&self) -> Arc<dyn ProjectRuntime> {
        Arc::clone(&self.runtime)
    }

    /// Where its runtime found it; none for a copy of it on another working copy's data.
    #[must_use]
    pub fn address(&self) -> Option<ProjectAddress> {
        self.address.clone()
    }

    /// Its configuration: as its config file says, and where it is.
    #[must_use]
    pub fn config(&self) -> &ProjectConfig {
        &self.config
    }

    /// Its working copy's top folder, as its configuration says: none for a project nowhere on disk.
    #[must_use]
    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    /// Its runtime's environment.
    #[must_use]
    pub fn environment(&self) -> &Arc<dyn Environment> {
        self.runtime.environment()
    }

    /// Its runtime's processes: the machine's, or a test's.
    #[must_use]
    pub fn processes(&self) -> &Arc<dyn Processes> {
        self.runtime.processes()
    }

    /// Environment variable `name`, in its runtime's environment (none when unset or empty).
    #[must_use]
    pub fn var(&self, name: &str) -> Option<String> {
        self.runtime.environment().var(name)
    }

    /// Its runtime's clock.
    #[must_use]
    pub fn clock(&self) -> &Arc<dyn Clock> {
        self.runtime.clock()
    }

    /// The current time, by its clock.
    #[must_use]
    pub fn now(&self) -> Instant {
        self.clock().now()
    }

    /// The same project, worked on by `actor` (who changes are recorded as, DM-4.5): its stores, its reviews' too, write
    /// as them, in a store that records each change's author (ADR-017 §2).
    #[must_use]
    pub fn with_actor(mut self, actor: Option<Actor>) -> Self {
        if let Some(actor) = &actor {
            self.parts.store.write_as(actor);
            if let Some(other) = self.parts.other.as_mut() {
                other.write_as(actor);
            }
            self.parts
                .reviews
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .write_as(actor);
        }
        self.actor = actor;
        self
    }

    /// Who works on it.
    #[must_use]
    pub fn actor(&self) -> Option<&Actor> {
        self.actor.as_ref()
    }

    /// Whether an agent works on it.
    #[must_use]
    pub fn by_agent(&self) -> bool {
        self.actor.as_ref().is_some_and(Actor::is_agent)
    }

    /// Who works on it, as a review records them (ATM-681: the one place): "someone" when nobody is named.
    #[must_use]
    pub fn review_actor(&self) -> Actor {
        self.actor
            .clone()
            .unwrap_or_else(|| Actor::User("someone".into()))
    }

    /// Its store, on the collection it works on: its tasks, unless it was opened [on another](Self::on_collection).
    #[must_use]
    pub fn store(&self) -> &dyn Store {
        &self.parts.store
    }

    /// The collection it works on (ADR-019): what [`Project::store`] and [`Project::change`] read and write.
    #[must_use]
    pub fn collection(&self) -> Collection {
        self.collection
    }

    /// The same project, working on `collection`: every command then reads and changes that collection's tasks, as its
    /// vocabulary's policy allows (the inbox's: a person adds and edits, no sprints or claims).
    ///
    /// # Errors
    /// `Refused` for another collection than its own in a copy of the project on another working copy's tasks, which
    /// has none.
    pub fn on_collection(mut self, collection: Collection) -> Result<Self> {
        self.switch_to(collection)?;
        Ok(self)
    }

    /// `work` done as the project works on `collection`, then back on its own collection, whatever `work` gave: what
    /// one collection's rules do in the other (an injection writes the tasks' `from`, then its item).
    ///
    /// # Errors
    /// As [`Project::on_collection`], or `work`'s own.
    pub fn working_on<T>(
        &mut self,
        collection: Collection,
        work: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        let own = self.collection;
        self.switch_to(collection)?;
        let done = work(self);
        self.switch_to(own)?;
        done
    }

    /// The store of `collection`: its own, or its other collection's.
    ///
    /// # Errors
    /// As [`Project::on_collection`].
    pub fn collection_store(&self, collection: Collection) -> Result<&dyn Store> {
        if collection == self.collection {
            return Ok(self.store());
        }
        self.parts
            .other
            .as_ref()
            .map(|view| view as &dyn Store)
            .ok_or_else(|| Error::Refused(NO_OTHER_COLLECTION.into()))
    }

    fn switch_to(&mut self, collection: Collection) -> Result<()> {
        if collection == self.collection {
            return Ok(());
        }
        let Some(other) = self.parts.other.as_mut() else {
            return Err(Error::Refused(NO_OTHER_COLLECTION.into()));
        };
        std::mem::swap(&mut self.parts.store, other);
        self.collection = collection;
        Ok(())
    }

    /// Settle the clash `clash` with `value` (none: unset the field) in its store, as its actor; its other collection's
    /// view reads the store again.
    ///
    /// # Errors
    /// As the store's `settle`.
    pub fn settle(
        &mut self,
        clash: &atm_common::clash::ClashId,
        value: Option<&atm_common::clash::ClashValue>,
    ) -> Result<()> {
        let settled = self.parts.store.settle(clash, value);
        if let Some(other) = self.parts.other.as_mut() {
            other.refresh();
        }
        settled
    }

    /// Its store, to change.
    pub fn store_mut(&mut self) -> &mut dyn Store {
        &mut self.parts.store
    }

    /// Its local record (ATM-1079): the clone's working copies, and who works on what in them.
    #[must_use]
    pub fn local_record(&self) -> &dyn LocalRecord {
        self.parts.local.as_ref()
    }

    /// What its data is made of now, by part, for the REST API's `ETag`s: its store's stamp, and its local record's
    /// revision as the claims'.
    #[must_use]
    pub fn stamp(&self) -> StoreStamp {
        StoreStamp {
            claims: self.parts.local.revision(),
            ..self.parts.store.stamp()
        }
    }

    /// Be told when its task data or its local record changes, until the [`Subscription`] is dropped.
    ///
    /// # Errors
    /// When either can't be watched.
    pub fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        let tasks = self.parts.store.subscribe(Arc::clone(&on_change))?;
        let local = self.parts.local.subscribe(on_change)?;
        Ok(Subscription::merged(vec![tasks, local]))
    }

    /// Change the task data and the local record together, and give back what `change` returned (ATM-681). The store's
    /// lock is taken first, then the local record's; the store writes first, then the local record. Nothing is
    /// written when `change` fails, or either part can't be read; an error it deferred comes back after the writes,
    /// instead of its value.
    ///
    /// # Errors
    /// As the store's `change` and the local record's: the locks, the files, `change`'s own error or the one it
    /// deferred.
    pub fn change<T>(&mut self, mut change: impl FnMut(&mut ChangeData) -> Result<T>) -> Result<T> {
        let local = Arc::clone(&self.parts.local);
        let mut out = None;
        let mut held = None;
        let mut deferred = None;
        self.parts.store.change(&mut |work: &mut ChangeData| {
            let mut record = local.hold()?;
            work.coordination = std::mem::take(&mut record.record);
            let result = change(work);
            record.record = std::mem::take(&mut work.coordination);
            out = Some(result?);
            held = Some(record);
            deferred = work.take_deferred();
            Ok(())
        })?;
        held.map_or(Ok(()), |record| local.write(record))?;
        if let Some(other) = self.parts.other.as_mut() {
            other.refresh();
        }
        if let Some(error) = deferred {
            return Err(error);
        }
        let skipped = "the task data wasn't changed: the store didn't run the change";
        out.ok_or_else(|| Error::failed(skipped))
    }

    /// Write the change set `rule` makes (ADR-021) with the local record, and give back what `rule` returned beside it.
    /// `rule` runs under the store's isolation with the local record held, after the store's lock; the store writes
    /// first, then the local record. Nothing is written when `rule` fails, or a task its change set updates changed
    /// since it was read.
    ///
    /// # Errors
    /// As the store's `write_changes` and the local record's: the locks, a task changed since (`Conflict`), `rule`'s
    /// own error.
    pub fn write_changes<T>(
        &mut self,
        mut rule: impl FnMut(&mut atm_common::CoordinationRecord) -> Result<(ChangeSet, T)>,
    ) -> Result<T> {
        let local = Arc::clone(&self.parts.local);
        let mut out = None;
        let mut held = None;
        self.parts.store.write_changes(&mut || {
            let mut record = local.hold()?;
            let (changes, value) = rule(&mut record.record)?;
            out = Some(value);
            held = Some(record);
            Ok(changes)
        })?;
        held.map_or(Ok(()), |record| local.write(record))?;
        if let Some(other) = self.parts.other.as_mut() {
            other.refresh();
        }
        let skipped = "the task data wasn't changed: the store didn't run the change";
        out.ok_or_else(|| Error::failed(skipped))
    }

    /// Change the working task `id` alone (ADR-021): read by itself where the store reads a task alone, changed by
    /// `rule`, and written as the change set of that one task; read and changed again when another change came between.
    /// None when there is no such working task.
    ///
    /// # Errors
    /// As [`Self::write_changes`]: the task kept changing while it was read (`Conflict`), `rule`'s own error.
    pub fn change_task<T>(
        &mut self,
        id: &atm_common::TaskId,
        mut rule: impl FnMut(&mut atm_common::Task) -> Result<T>,
    ) -> Result<Option<T>> {
        crate::changes::retried(|| {
            let Some(before) = self.read_task(id)? else {
                return Ok(None);
            };
            self.write_task_changes(|| {
                let mut after = before.clone();
                let out = rule(&mut after)?;
                let mut changes = ChangeSet::default();
                changes.update(before.clone(), after);
                Ok((changes, out))
            })
            .map(Some)
        })
    }

    /// Write the change set `rule` makes (ADR-021) to the task store alone, for a change that leaves the clone's local
    /// record as it is, and give back what `rule` returned beside it.
    ///
    /// # Errors
    /// As the store's `write_changes`: the lock, a task changed since (`Conflict`), `rule`'s own error.
    pub fn write_task_changes<T>(
        &mut self,
        mut rule: impl FnMut() -> Result<(ChangeSet, T)>,
    ) -> Result<T> {
        let mut out = None;
        self.parts.store.write_changes(&mut || {
            let (changes, value) = rule()?;
            out = Some(value);
            Ok(changes)
        })?;
        if let Some(other) = self.parts.other.as_mut() {
            other.refresh();
        }
        let skipped = "the task data wasn't changed: the store didn't run the change";
        out.ok_or_else(|| Error::failed(skipped))
    }

    /// Its version control: none for a project outside one.
    #[must_use]
    pub fn vcs(&self) -> Option<Vcs> {
        self.parts.vcs.clone()
    }

    /// Its review store, shared by everything that reads or writes its reviews.
    #[must_use]
    pub fn review_store(&self) -> Arc<Mutex<dyn ReviewStore + Send>> {
        Arc::clone(&self.parts.reviews)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod integration_tests;
