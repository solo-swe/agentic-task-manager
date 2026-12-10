//! A project: its store, its version control and the actor working on it. The Python atm's `lib/project.py`.
//!
//! Opened from a folder in it (`Project::open`, ADR-003 §4, [`folder`]): the project's config file says which store
//! and which version control it uses, and atm-db's and atm-vcs's factories build them. Tests give it a store of their
//! own (`Project::with_store`). Its tasks are named by [`references`].

mod folder;
mod references;

use std::path::PathBuf;
use std::sync::Arc;

use atm_common::{Actor, Clock, Environment, Error, Result, SystemClock, SystemEnvironment};
use atm_db::working::ChangeData;
use atm_db::{ProjectConfig, Store};
use atm_vcs::Vcs;

/// A review store a project was given, shared by everything that reads or writes its reviews (as file stores on one
/// folder share it).
pub type GivenReviews = Arc<std::sync::Mutex<dyn atm_review::ReviewStore + Send>>;

/// A project, as atm-lib works on it: everything goes through its store; changes are recorded as its actor's, at its
/// clock's time.
pub struct Project {
    store: Box<dyn Store>,
    actor: Option<Actor>,
    /// Where the time comes from (ATM-918): the system's, a fixed one in the unit tests
    clock: Arc<dyn Clock>,
    /// Where its environment variables come from (ATM-918): the process's, a fake in the unit tests
    environment: Arc<dyn Environment>,
    /// atm's state folder, as the `AtmRuntime` that opened it gave it; else as its environment names it
    state_dir: Option<PathBuf>,
    /// The version control it was given, over the one its settings name
    vcs: Option<Vcs>,
    /// The review store it was given, over the folder under its task folder
    reviews: Option<GivenReviews>,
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
            state_dir: None,
            vcs: None,
            reviews: None,
            opened: None,
        }
    }

    /// The same project, with atm's state folder `state_dir` (its `AtmRuntime`'s configuration's).
    #[must_use]
    pub fn with_state_dir(mut self, state_dir: PathBuf) -> Self {
        self.state_dir = Some(state_dir);
        self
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

    /// atm's state folder: the one it was given, else as its environment names it
    /// ([`atm_common::home::state_dir_in`]).
    #[must_use]
    pub fn state_dir(&self) -> PathBuf {
        self.state_dir
            .clone()
            .unwrap_or_else(|| atm_common::home::state_dir_in(&*self.environment))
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
    pub fn with_reviews(mut self, reviews: GivenReviews) -> Self {
        self.reviews = Some(reviews);
        self
    }

    /// The review store it was given ([`Project::with_reviews`]), if any.
    #[must_use]
    pub fn given_reviews(&self) -> Option<GivenReviews> {
        self.reviews.clone()
    }
}

#[cfg(test)]
mod tests;
