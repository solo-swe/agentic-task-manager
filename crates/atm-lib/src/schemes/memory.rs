//! The `memory` scheme (ADR-013 §5): the projects a test built from memory stores, by name, each one project however
//! many workspaces list it and however often it is opened: its task data shared ([`SharedMemoryStore`]), its reviews
//! and version control the same ones.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};

use atm_common::project_config::STORE_KEY;
use atm_common::{Error, ProjectAddress, ProjectConfig, Result};
use atm_db::{MemoryLocalRecord, MemoryStore, SharedMemoryStore};
use atm_review::ReviewStore;
use atm_vcs::Vcs;
use serde_json::{Map, Value};

use super::ProjectScheme;
use crate::Project;
use crate::project::{ProjectParts, ProjectRuntime, collection_views};

/// The scheme of a project in memory: `memory:<name>`.
pub const MEMORY_SCHEME: &str = "memory";

/// A project in memory: its task data, its local record, its reviews, and the version control it was given, if any.
#[derive(Clone)]
pub struct MemoryProject {
    /// Every item of the project, of each collection (ADR-020): no inbox items unless it was given some.
    tasks: SharedMemoryStore,
    /// Listing its task data's working copies, holding no claims unless it was given some.
    local: MemoryLocalRecord,
    /// Its review store: the one it was given, else one of its own, made when it is first opened, stamped by the
    /// clock of the runtime that opened it, and kept for every open after.
    reviews: Arc<OnceLock<Arc<Mutex<dyn ReviewStore + Send>>>>,
    vcs: Option<Vcs>,
}

impl MemoryProject {
    /// A project holding `tasks`, and the inbox they were given as its inbox collection's items
    /// ([`MemoryStore::holding_inbox`]), its local record listing their working copies, its reviews in a review store in
    /// memory of its own (none yet), without version control.
    #[must_use]
    pub fn new(tasks: MemoryStore) -> Self {
        Self {
            local: MemoryLocalRecord::default().with_copies(tasks.working_copies()),
            tasks: SharedMemoryStore::new(tasks.holding_inbox()),
            reviews: Arc::new(OnceLock::new()),
            vcs: None,
        }
    }

    /// The same, its local record holding what a claims store's file holding `stored` would give.
    #[must_use]
    pub fn with_claims(mut self, stored: &Map<String, Value>) -> Self {
        self.local = self.local.with_claims(stored);
        self
    }

    /// The same, keeping its reviews in `reviews`.
    #[must_use]
    pub fn with_reviews(mut self, reviews: Arc<Mutex<dyn ReviewStore + Send>>) -> Self {
        self.reviews = Arc::new(OnceLock::from(reviews));
        self
    }

    /// The same, on `vcs`.
    #[must_use]
    pub fn with_vcs(mut self, vcs: Vcs) -> Self {
        self.vcs = Some(vcs);
        self
    }

    /// The project opened in `runtime`, found at `address`: its task data as it is now, its reviews and version
    /// control; its configuration says its store is in memory.
    #[must_use]
    pub fn open(&self, runtime: Arc<dyn ProjectRuntime>, address: ProjectAddress) -> Project {
        let (tasks, inbox) = collection_views(self.tasks.open());
        let parts = ProjectParts {
            store: tasks,
            other: Some(inbox),
            local: Arc::new(self.local.clone()),
            vcs: self.vcs.clone(),
            reviews: Arc::clone(self.reviews.get_or_init(|| {
                Arc::new(Mutex::new(
                    atm_review::memory::MemoryStore::new().with_clock(Arc::clone(runtime.clock())),
                ))
            })),
        };
        let config = ProjectConfig::default().with(STORE_KEY, MEMORY_SCHEME);
        Project::of_parts(parts, config, runtime, Some(address))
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
    fn open(
        &self,
        address: &ProjectAddress,
        runtime: Arc<dyn ProjectRuntime>,
        _tolerant: bool,
    ) -> Result<Project> {
        self.0
            .get(address.location())
            .filter(|_| address.scheme() == MEMORY_SCHEME)
            .map(|project| project.open(runtime, address.clone()))
            .ok_or_else(|| Error::NotFound(format!("{address}: no such project")))
    }
}
