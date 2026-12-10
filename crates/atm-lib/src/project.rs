//! A project: its store, its version control and the actor working on it. The Python atm's `lib/project.py`.
//!
//! Opened from a folder in it (`Project::open`, ADR-003 §4, [`folder`]): the project's config file says which store
//! and which version control it uses, and atm-db's and atm-vcs's factories build them. Tests give it a store of their
//! own (`Project::with_store`). Its tasks are named by [`references`].

mod folder;
mod references;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use atm_common::{
    Actor, Clock, Environment, Error, ProjectAddress, Result, SystemClock, SystemEnvironment,
};
use atm_db::working::ChangeData;
use atm_db::{ProjectConfig, Store};
use atm_review::ReviewStore;
use atm_vcs::Vcs;

use crate::AtmRuntime;

/// A project, as atm-lib works on it: everything goes through its store; changes are recorded as its actor's, at its
/// clock's time.
pub struct Project {
    store: Box<dyn Store>,
    actor: Option<Actor>,
    /// Where the time comes from (ATM-918): the system's, a fixed one in the unit tests
    clock: Arc<dyn Clock>,
    /// Where its environment variables come from (ATM-918): the process's, a fake in the unit tests
    environment: Arc<dyn Environment>,
    /// The atm it runs in and where that atm found it, when one opened it ([`AtmRuntime::open_project`]): its state
    /// folder, and the other projects its workspaces list
    runtime: Option<(AtmRuntime, ProjectAddress)>,
    /// The version control it was given, over the one its settings name
    vcs: Option<Vcs>,
    /// Its own review store, in place of the folder under its task folder: shared by everything that reads or writes
    /// its reviews, as file stores on one folder share it
    reviews: Option<Arc<Mutex<dyn ReviewStore + Send>>>,
    /// Where it was opened from, and its configuration: none for a store given directly.
    opened: Option<(PathBuf, ProjectConfig)>,
}

impl Project {
    /// The project whose task data `store` holds, with no actor (reads need none), on the system's clock and in the
    /// process's environment.
    #[must_use]
    pub fn new(store: Box<dyn Store>) -> Self {
        Self {
            store,
            actor: None,
            clock: Arc::new(SystemClock),
            environment: Arc::new(SystemEnvironment),
            runtime: None,
            vcs: None,
            reviews: None,
            opened: None,
        }
    }

    /// The same project, run in `runtime`, which found it at `address`: on its clock, in its environment, with its
    /// state folder.
    #[must_use]
    pub(crate) fn in_runtime(mut self, runtime: AtmRuntime, address: ProjectAddress) -> Self {
        self.clock = Arc::clone(runtime.clock());
        self.environment = Arc::clone(runtime.environment());
        self.runtime = Some((runtime, address));
        self
    }

    /// The atm that opened it, if one did.
    #[must_use]
    pub(crate) fn runtime(&self) -> Option<&AtmRuntime> {
        self.runtime.as_ref().map(|(runtime, _)| runtime)
    }

    /// Where it is: the address the atm that opened it found it at, else its root folder's; none for a store given
    /// directly.
    #[must_use]
    pub fn address(&self) -> Option<ProjectAddress> {
        match &self.runtime {
            Some((_, address)) => Some(address.clone()),
            None => self.root().map(ProjectAddress::of_folder),
        }
    }

    /// The same project, on `clock`.
    #[must_use]
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    /// The same project, in `environment`.
    #[must_use]
    pub fn with_environment(mut self, environment: Arc<dyn Environment>) -> Self {
        self.environment = environment;
        self
    }

    /// Its environment.
    #[must_use]
    pub fn environment(&self) -> &Arc<dyn Environment> {
        &self.environment
    }

    /// Environment variable `name`, in its environment (none when unset or empty).
    #[must_use]
    pub fn var(&self, name: &str) -> Option<String> {
        self.environment.var(name)
    }

    /// atm's state folder: the configuration's of the atm that opened it, else as its environment names it
    /// ([`atm_common::home::state_dir_in`]).
    #[must_use]
    pub fn state_dir(&self) -> PathBuf {
        match &self.runtime {
            Some((runtime, _)) => runtime.config().state_dir().to_path_buf(),
            None => atm_common::home::state_dir_in(&*self.environment),
        }
    }

    /// Its clock.
    #[must_use]
    pub fn clock(&self) -> &Arc<dyn Clock> {
        &self.clock
    }

    /// The current time, by its clock: seconds since 1970.
    #[must_use]
    pub fn now(&self) -> i64 {
        self.clock.now()
    }

    /// The current time, by its clock, as atm writes it.
    #[must_use]
    pub fn now_iso(&self) -> String {
        self.clock.now_iso()
    }

    /// The project on `store`, without a folder: tests' way in, on the in-memory store.
    #[must_use]
    pub fn with_store(store: Box<dyn Store>) -> Self {
        Self::new(store)
    }

    /// The same project, worked on by `actor` (who changes are recorded as, DM-4.5).
    #[must_use]
    pub fn with_actor(mut self, actor: Option<Actor>) -> Self {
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

    /// Its store.
    #[must_use]
    pub fn store(&self) -> &dyn Store {
        self.store.as_ref()
    }

    /// Its store, to change.
    pub fn store_mut(&mut self) -> &mut dyn Store {
        self.store.as_mut()
    }

    /// Change the task data under its lock, as the store's `change` does, and give back what `change` returned
    /// (ATM-681): nothing is written when it fails, and an error it deferred comes back after the writes, instead of
    /// its value.
    ///
    /// # Errors
    /// As the store's `change`: the lock, the files, `change`'s own error or the one it deferred.
    pub fn change<T>(&mut self, mut change: impl FnMut(&mut ChangeData) -> Result<T>) -> Result<T> {
        let mut out = None;
        self.store.change(&mut |work: &mut ChangeData| {
            out = Some(change(work)?);
            Ok(())
        })?;
        // The store runs a change once, so a store that returned without running it isn't one atm knows
        out.ok_or_else(|| {
            Error::failed("the task data wasn't changed: the store didn't run the change")
        })
    }

    /// The same project on `vcs` (ATM-918): a unit test's fake version control.
    #[must_use]
    pub fn with_vcs(mut self, vcs: Vcs) -> Self {
        self.vcs = Some(vcs);
        self
    }

    /// The same project keeping its reviews in `reviews` (ATM-918), not its task folder: a unit test's store in memory.
    #[must_use]
    pub fn with_reviews(mut self, reviews: Arc<Mutex<dyn ReviewStore + Send>>) -> Self {
        self.reviews = Some(reviews);
        self
    }

    /// Its own review store ([`Project::with_reviews`]), when its reviews aren't kept in its task folder.
    #[must_use]
    pub fn review_store(&self) -> Option<Arc<Mutex<dyn ReviewStore + Send>>> {
        self.reviews.clone()
    }
}

#[cfg(test)]
mod tests;
