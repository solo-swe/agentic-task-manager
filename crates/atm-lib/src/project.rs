mod collection_data;
mod folder;
mod references;
mod settings;
pub(crate) use references::task_key_in;
mod runtime;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use atm_common::Revision;
use atm_common::subscription::{OnChange, Subscription};
use atm_common::timings::phase;
use atm_common::{
    Actor, Clock, Collection, Environment, Error, Instant, PathText, Processes, ProjectAddress,
    ProjectConfig, Result,
};
use atm_db::{
    CopyStamp, LocalRecord, ReplicaSupport, Store, StoreRegistry, StoreStamp, StoreView, TaskStore,
};
use atm_review::ReviewStore;
use atm_vcs::Vcs;

use crate::store_switch::{StoreSwitch, SwitchOrigin};

pub use collection_data::CollectionData;
use collection_data::VocabularyCache;
pub use runtime::{ListedWorkspace, ProjectRuntime};
pub(crate) use settings::own_project;

const NO_OTHER_COLLECTION: &str =
    "a copy of the project on another working copy's tasks has no other collection";

pub(crate) struct ProjectParts {
    /// Its task store: every collection's items (ADR-020).
    pub store: TaskStore,
    /// The collection it can switch to from the one it works on: the `inbox`, what a person noted for later, when it is
    /// built. None for a copy of the project on another working copy's tasks, which are all it is read for.
    pub other: Option<Collection>,
    /// What stays on the machine (ADR-017 §4, ATM-1079): the clone's working copies and the claims taken in them,
    /// shared with a copy of the project on another working copy's tasks.
    pub local: Arc<dyn LocalRecord>,
    /// Its version control: none for a project outside one.
    pub vcs: Option<Vcs>,
    /// Where its reviews are kept: shared by everything that reads or writes them.
    pub reviews: Arc<Mutex<dyn ReviewStore + Send>>,
}

fn open_store(config: &ProjectConfig, stores: &StoreRegistry) -> Result<TaskStore> {
    stores
        .open_store(crate::stores::store_key(config), config, None)
        .map_err(|e| match (&e, config.root()) {
            (Error::Invalid(_), Some(root)) => {
                Error::Invalid(format!("{}: {e}", atm_db::open::config_path(&root).shown()))
            }
            _ => e,
        })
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
    vocabularies: VocabularyCache,
    store_switch: Option<StoreSwitch>,
    clock_ahead: Option<(crate::changes::FarClock, Instant)>,
}

fn span_of(seconds: u64) -> String {
    match seconds {
        s if s < 120 => format!("{s} seconds"),
        s if s < 2 * 3600 => format!("{} minutes", s / 60),
        s if s < 2 * 86_400 => format!("{} hours", s / 3600),
        s => format!("{} days", s / 86_400),
    }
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
            vocabularies: VocabularyCache::default(),
            store_switch: None,
            clock_ahead: None,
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
        let local = runtime.stores().open_local_record(&config)?;
        let vcs = atm_vcs::open(&config, runtime.git().clone())?;
        let (config, store_switch) =
            crate::store_switch::follow_checked_out(config, &*runtime, &*local, Some(&vcs))?;
        let parts = ProjectParts {
            store: open_store(&config, runtime.stores())?,
            other: Some(Collection::Inbox),
            local,
            vcs: Some(vcs),
            reviews: atm_review::open::open(
                &config,
                Arc::clone(runtime.clock()),
                runtime.git().clone(),
            )?,
        };
        let mut project = Self::of_parts(parts, config, runtime, address);
        project.store_switch = store_switch;
        Ok(project)
    }

    #[must_use]
    pub(crate) fn on_store(&self, store: TaskStore) -> Self {
        let parts = ProjectParts {
            store,
            other: None,
            local: Arc::clone(&self.parts.local),
            vcs: None,
            reviews: Arc::clone(&self.parts.reviews),
        };
        let mut copy = Self::of_parts(parts, self.config.clone(), self.shared_runtime(), None);
        copy.collection = self.collection;
        copy.store_switch.clone_from(&self.store_switch);
        copy
    }

    /// The project as kept in the clone's working copy at `folder`, its own task data there.
    ///
    /// # Errors
    /// For a store with one task list for every working copy (sidedb), or a copy whose task folder fails its checks.
    pub fn on_working_copy(&self, folder: &str) -> Result<Self> {
        Ok(self.on_store(self.parts.store.working_copy_store(folder)?))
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

    /// The store switch this clone can't follow yet (ADR-022 §9): one its checked-out configuration names, else one
    /// its branch's upstream made, as its last sync saw it, while its stores still aren't ready.
    #[must_use]
    pub fn store_switch(&self) -> Option<StoreSwitch> {
        self.store_switch.clone().or_else(|| {
            self.local_record()
                .read()
                .upstream_switch()
                .and_then(|to| StoreSwitch::of(self.runtime(), to, SwitchOrigin::Upstream))
        })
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
            self.parts.store = self.parts.store.written_by(Some(actor));
            self.parts
                .reviews
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .write_as(actor);
        }
        self.actor = actor;
        self
    }

    pub(crate) fn renewed(&mut self) -> Result<()> {
        self.store_mut().refresh()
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

    /// The working copy it runs in and the branch checked out there, as its local record says: neither outside a
    /// working copy.
    #[must_use]
    pub fn here(&self) -> atm_db::working::WorkLocation {
        self.parts.local.here()
    }

    /// The folder of the working copy it runs in; none outside one.
    #[must_use]
    pub fn working_copy(&self) -> Option<PathBuf> {
        self.here()
            .worktree
            .map(|worktree| PathBuf::from(worktree.as_str()))
    }

    /// Its store, whatever the collection: for what is the same in every collection (its stamp, its sync). What a
    /// collection holds is read through [`Project::data`].
    #[must_use]
    pub fn store(&self) -> &dyn Store {
        self.parts.store.store()
    }

    /// Its data on the collection it works on: its tasks, unless it was opened [on another](Self::on_collection).
    #[must_use]
    pub fn data(&self) -> CollectionData<'_> {
        CollectionData::new(
            &self.parts.store,
            self.collection,
            &self.config,
            &self.vocabularies,
        )
    }

    /// Every task of every collection `query` matches, page after page: for what reads the store whole (`atm doctor`, a
    /// conversion).
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn stored_tasks(&self, query: &atm_db::Query) -> Result<Vec<atm_common::Task>> {
        crate::pages::every(&self.parts.store.task_dao()?, query)
    }

    /// Its tasks on the collection it works on, read, written and listed on their own.
    #[must_use]
    pub fn view(&self) -> StoreView<'_> {
        self.data().view()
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

    /// Its data on `collection`: its own, or its other collection's.
    ///
    /// # Errors
    /// As [`Project::on_collection`].
    pub fn collection_data(&self, collection: Collection) -> Result<CollectionData<'_>> {
        if collection == self.collection || self.parts.other == Some(collection) {
            return Ok(CollectionData::new(
                &self.parts.store,
                collection,
                &self.config,
                &self.vocabularies,
            ));
        }
        Err(Error::Refused(NO_OTHER_COLLECTION.into()))
    }

    fn switch_to(&mut self, collection: Collection) -> Result<()> {
        if collection == self.collection {
            return Ok(());
        }
        if self.parts.other != Some(collection) {
            return Err(Error::Refused(NO_OTHER_COLLECTION.into()));
        }
        self.parts.other = Some(self.collection);
        self.collection = collection;
        Ok(())
    }

    /// Settle the clash `clash` with `value` (none: unset the field) in its store's replica, as its actor, and read the
    /// store afresh after it.
    ///
    /// # Errors
    /// `NotFound` for a store without a replica; as the replica's `settle`.
    pub fn settle(
        &mut self,
        clash: &atm_common::clash::ClashId,
        value: Option<&atm_common::clash::ClashValue>,
    ) -> Result<()> {
        match self.store().replica() {
            ReplicaSupport::Kept(replica) => replica.settle(clash, value)?,
            ReplicaSupport::NotKept(_) => {
                return Err(Error::NotFound(format!(
                    "no clash {}: this project's store keeps none",
                    clash.as_str()
                )));
            }
        }
        self.renewed()
    }

    /// Its store, to change: what it read of the store is read again after.
    pub fn store_mut(&mut self) -> &mut dyn Store {
        self.vocabularies.clear();
        self.parts.store.store_mut()
    }

    /// What its store finds wrong with its data ([`Store::problems`]), but another store's files left in the working
    /// copy while the project is open on other stores than its checked-out configuration names (ADR-022 §8: an older
    /// branch, a followed switch not pulled yet), whose files are that configuration's.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn problems(&self) -> Result<atm_db::Problems> {
        let mut problems = self.store().problems()?;
        let named = crate::store_switch::named_stores;
        let apart = self
            .root()
            .and_then(|root| atm_db::open::project_config(root).ok())
            .is_some_and(|file| named(&file) != named(&self.config));
        if apart {
            problems.left_over.clear();
        }
        Ok(problems)
    }

    /// Its local record (ATM-1079): the clone's working copies, and who works on what in them.
    #[must_use]
    pub fn local_record(&self) -> &dyn LocalRecord {
        self.parts.local.as_ref()
    }

    /// What its data is made of now, by part, for the REST API's `ETag`s and the caches: where its store's data stands
    /// (none without data), its local record's revision as the claims', the branch checked out (a detached `HEAD`'s
    /// commit), each working copy's own task data, and the working tasks' stored size.
    #[must_use]
    pub fn stamp(&self) -> StoreStamp {
        let store = self.store();
        let tasks = store
            .exists()
            .then(|| store.cursor().ok())
            .flatten()
            .map(|cursor| Revision::of_text(cursor.as_str()));
        let copies = self
            .parts
            .local
            .working_copies()
            .into_iter()
            .map(|copy| {
                let revision = self.parts.store.working_copy_revision(&copy.path);
                CopyStamp(copy, revision)
            })
            .collect();
        StoreStamp {
            tasks,
            claims: self.parts.local.revision(),
            head: self
                .here()
                .branch
                .map(|branch| Revision::of_text(branch.as_str())),
            copies,
            size: store.stored_size().working,
        }
    }

    /// Be told when its task data or its local record changes, until the [`Subscription`] is dropped; its reviews kept
    /// synced meanwhile, as its tasks are, when they can be read (ATM-1441).
    ///
    /// # Errors
    /// When either can't be watched.
    pub fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        let tasks = self.store().subscribe(Arc::clone(&on_change))?;
        let local = self.parts.local.subscribe(on_change)?;
        let reviews = self
            .parts
            .reviews
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .keep_synced()
            .unwrap_or(None);
        Ok(Subscription::merged(
            [tasks, local].into_iter().chain(reviews),
        ))
    }

    /// Change the working task `id` alone: read by itself, changed by `rule`, and the fields `rule` changed written
    /// ([`Self::write_records`]); read and changed again when another write set one of them in between. None when there
    /// is no such working task.
    ///
    /// # Errors
    /// As [`Self::write_records`]: the task kept changing while it was read (`Conflict`), `rule`'s own error.
    pub fn change_task<T>(
        &mut self,
        id: &atm_common::TaskId,
        mut rule: impl FnMut(&mut atm_common::Task) -> Result<T>,
    ) -> Result<Option<T>> {
        crate::changes::retried(|| {
            let Some(before) = self.read_task(id)? else {
                return Ok(None);
            };
            let mut after = before.clone();
            let out = rule(&mut after)?;
            let changes = crate::changes::FieldChanges::between(&before, &after);
            if !changes.is_empty() {
                let write = crate::changes::RecordWrite::UpdateTask(
                    atm_db::TaskPlace::Working,
                    id.clone(),
                    changes,
                );
                self.write_records(&[write], &[])?;
            }
            Ok(Some(out))
        })
    }

    pub(crate) fn decide_on<T>(
        &mut self,
        mut read: impl FnMut(&Self) -> Result<atm_common::ProjectRecord>,
        mut rule: impl FnMut(&mut atm_common::ProjectRecord) -> Result<T>,
    ) -> Result<T> {
        crate::changes::retried(|| {
            let held = read(self)?;
            let mut decided = held.clone();
            let out = rule(&mut decided)?;
            let writes = crate::changes::record_writes(&held, &decided, self.collection)?;
            self.write_decision(crate::changes::Decision::writing(out, writes))
        })
    }

    pub(crate) fn decide_with_archive<T>(
        &mut self,
        mut read: impl FnMut(&Self) -> Result<(atm_common::ProjectRecord, Vec<atm_common::Task>)>,
        mut rule: impl FnMut(&mut atm_common::ProjectRecord, &mut Vec<atm_common::Task>) -> Result<T>,
    ) -> Result<T> {
        crate::changes::retried(|| {
            let (held, archived) = read(self)?;
            let mut decided = held.clone();
            let mut decided_archive = archived.clone();
            let out = rule(&mut decided, &mut decided_archive)?;
            let mut writes = crate::changes::record_writes(&held, &decided, self.collection)?;
            writes.extend(crate::changes::archive_writes(&archived, &decided_archive)?);
            self.write_decision(crate::changes::Decision::writing(out, writes))
        })
    }

    pub(crate) fn decide_with_local<T>(
        &mut self,
        mut read: impl FnMut(&Self) -> Result<(atm_common::ProjectRecord, Vec<atm_common::Task>)>,
        mut rule: impl FnMut(&mut crate::changes::local_work::LocalWork) -> Result<T>,
    ) -> Result<T> {
        let (out, deferred) = crate::changes::retried(|| {
            let (held, archived) = read(self)?;
            let local = Arc::clone(&self.parts.local);
            let holding = phase("decide: the local record held");
            let mut kept = local.hold()?;
            drop(holding);
            let preparing = phase("decide: the work prepared");
            let mut work = crate::changes::local_work::LocalWork::new(
                held.clone(),
                std::mem::take(&mut kept.record),
                self.here(),
                self.store().stored_size().working,
                archived,
            );
            drop(preparing);
            let out = rule(&mut work)?;
            let diffing = phase("decide: the writes worked out");
            let writes = crate::changes::record_writes(&held, &work.record, self.collection)?;
            drop(diffing);
            self.write_records(&writes, &[])?;
            let writing = phase("decide: the local record written");
            kept.record = std::mem::take(&mut work.coordination);
            local.write(kept)?;
            drop(writing);
            Ok((out, work.take_deferred()))
        })?;
        deferred.map_or(Ok(out), Err)
    }

    pub(crate) fn every_task_and_the_archive(
        &self,
    ) -> Result<(atm_common::ProjectRecord, Vec<atm_common::Task>)> {
        Ok((
            self.settings_with_every_task()?,
            self.data().archived_tasks()?,
        ))
    }

    pub(crate) fn tasks_holding_in_both(
        &self,
        value: &atm_db::HeldValue,
    ) -> Result<(atm_common::ProjectRecord, Vec<atm_common::Task>)> {
        let data = self.data();
        let archived = data
            .archived_tasks()?
            .into_iter()
            .filter(|task| value.held_by(task))
            .collect();
        Ok((self.settings_with(data.tasks_holding(value)?)?, archived))
    }

    pub(crate) fn settings_with_every_task(&self) -> Result<atm_common::ProjectRecord> {
        self.settings_with(self.data().tasks(&atm_db::Query::new())?)
    }

    pub(crate) fn settings_with(
        &self,
        tasks: Vec<atm_common::Task>,
    ) -> Result<atm_common::ProjectRecord> {
        self.data().working_record(&self.settings()?, tasks)
    }

    /// Change the project's settings: read, changed by `rule` (on a record that holds them alone, no tasks), and the
    /// fields `rule` changed written ([`Self::write_records`]); read and changed again when another write set one of them
    /// in between. Settings without an ID gain one with the write.
    ///
    /// # Errors
    /// As [`Self::write_records`]; `rule`'s own error.
    pub fn change_settings<T>(
        &mut self,
        mut rule: impl FnMut(&mut atm_common::ProjectRecord) -> Result<T>,
    ) -> Result<T> {
        crate::changes::retried(|| {
            let read = self.settings()?;
            let mut record = atm_common::ProjectRecord::new();
            record.set_info(read.clone());
            let out = rule(&mut record)?;
            if let Some(write) = crate::changes::RecordWrite::project_update(&read, record.info()) {
                self.write_records(&[write], &[])?;
            }
            Ok(out)
        })
    }

    /// What to warn of about the clocks its writes met (ADR-022's consequences), once its command is over: the latest
    /// clock more than a minute ahead of its runtime's time, when its wall time is later than the one this clone last
    /// warned of, which it then records as told; none when every clock was right or told. A record that can't be read
    /// or written leaves the warning to be given again.
    pub fn tell_clock_ahead(&mut self) -> Option<String> {
        let (far, now) = self.clock_ahead.take()?;
        if let Ok(mut local) = self.parts.local.hold() {
            if local
                .record
                .far_clock_told()
                .is_some_and(|told| !far.clock.wall_after(told))
            {
                return None;
            }
            local.record.set_far_clock_told(far.clock.clone());
            self.parts.local.write(local).ok();
        }
        Some(self.clock_ahead_line(&far, now))
    }

    fn clock_ahead_line(&self, far: &crate::changes::FarClock, now: Instant) -> String {
        let key = crate::reviews::key_of_id(self, &far.task);
        let ahead = far
            .clock
            .seconds_after(now)
            .map_or_else(String::new, span_of);
        format!(
            "{key} holds a change dated {}, {ahead} ahead of this computer's time. This computer's clock is slow, or \
             another's is fast: check them. Until then, changes made elsewhere without a sync may lose to it",
            far.clock.moment()
        )
    }

    /// Write what a decision decided: `writes` to its store in one batch, each task field they set stamped with a
    /// clock of its runtime's ([`crate::changes::write_stamped`]), then `claims` to its local record. Each write is
    /// done when the store holds it already, so a decision whose writes stopped halfway is finished by writing them
    /// again.
    ///
    /// # Errors
    /// As [`crate::changes::write_records`]; the local record can't be held or written.
    pub fn write_records(
        &mut self,
        writes: &[crate::changes::RecordWrite],
        claims: &[crate::changes::ClaimChange],
    ) -> Result<()> {
        self.vocabularies.clear();
        let origin = crate::changes::WriteOrigin {
            at: self.now(),
            replica: self.runtime.replica().clone(),
        };
        crate::changes::write_stamped(&self.parts.store, writes, &origin)?;
        if let Some(far) = crate::changes::clock_far_ahead(writes, origin.at)
            && self
                .clock_ahead
                .as_ref()
                .is_none_or(|(kept, _)| far.clock.wall_after(&kept.clock))
        {
            self.clock_ahead = Some((far, origin.at));
        }
        if claims.is_empty() {
            return Ok(());
        }
        let mut local = self.parts.local.hold()?;
        for claim in claims {
            match claim {
                crate::changes::ClaimChange::Set(task, held) => {
                    local.record.set_claim(task, held);
                }
                crate::changes::ClaimChange::Remove(task) => {
                    local.record.remove_claim(task);
                }
            }
        }
        self.parts.local.write(local)
    }

    /// Write what `decision` decided ([`Self::write_records`]) and give back its outcome.
    ///
    /// # Errors
    /// As [`Self::write_records`].
    pub fn write_decision<T>(&mut self, decision: crate::changes::Decision<T>) -> Result<T> {
        self.write_records(&decision.writes, &decision.claims)?;
        Ok(decision.outcome)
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
