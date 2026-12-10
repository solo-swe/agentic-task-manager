//! The `memory` scheme (ADR-013 §5): the projects a test built from memory stores, by name, each one project however
//! many workspaces list it and however often it is opened: its task data shared ([`SharedMemoryStore`]), its reviews
//! and version control the same ones.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use atm_common::{Error, ProjectAddress, Result};
use atm_db::{MemoryStore, SharedMemoryStore};
use atm_review::ReviewStore;
use atm_vcs::Vcs;

use super::ProjectScheme;
use crate::Project;

/// The scheme of a project in memory: `memory:<name>`.
pub const MEMORY_SCHEME: &str = "memory";

/// A project in memory: its task data, and the reviews and version control it was given, if any.
#[derive(Clone)]
pub struct MemoryProject {
    tasks: SharedMemoryStore,
    reviews: Option<Arc<Mutex<dyn ReviewStore + Send>>>,
    vcs: Option<Vcs>,
}

impl MemoryProject {
    /// A project holding `tasks`, without reviews or version control.
    #[must_use]
    pub fn new(tasks: MemoryStore) -> Self {
        Self {
            tasks: SharedMemoryStore::new(tasks),
            reviews: None,
            vcs: None,
        }
    }

    /// The same, keeping its reviews in `reviews`.
    #[must_use]
    pub fn with_reviews(mut self, reviews: Arc<Mutex<dyn ReviewStore + Send>>) -> Self {
        self.reviews = Some(reviews);
        self
    }

    /// The same, on `vcs`.
    #[must_use]
    pub fn with_vcs(mut self, vcs: Vcs) -> Self {
        self.vcs = Some(vcs);
        self
    }

    /// The project opened: its task data as it is now, its reviews and version control.
    #[must_use]
    pub fn open(&self) -> Project {
        let mut project = Project::with_store(self.tasks.open());
        if let Some(reviews) = &self.reviews {
            project = project.with_reviews(reviews.clone());
        }
        if let Some(vcs) = &self.vcs {
            project = project.with_vcs(vcs.clone());
        }
        project
    }
}

/// A test's projects in memory, by name.
#[derive(Clone, Default)]
pub struct MemoryScheme(BTreeMap<String, MemoryProject>);

impl MemoryScheme {
    /// The same, with `project` at `memory:<name>`.
    #[must_use]
    pub fn with(mut self, name: &str, project: MemoryProject) -> Self {
        self.0.insert(name.into(), project);
        self
    }
}

impl ProjectScheme for MemoryScheme {
    fn scheme(&self) -> &'static str {
        MEMORY_SCHEME
    }

    /// A memory project has no file to read tolerantly: it is opened the same either way.
    fn open(&self, address: &ProjectAddress, _tolerant: bool) -> Result<Project> {
        self.0
            .get(address.location())
            .filter(|_| address.scheme() == MEMORY_SCHEME)
            .map(MemoryProject::open)
            .ok_or_else(|| Error::NotFound(format!("{address}: no such project")))
    }
}
