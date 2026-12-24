//! One running atm (ADR-013 §5): its configuration, the store its workspaces are kept in, its clock and environment,
//! and the schemes it opens projects by. A front end builds one where it starts ([`AtmRuntime::load_in`] the process's
//! environment) and hands it down; below it, workspaces and projects are opened through it, so a unit test runs on the
//! test runtime ([`MemoryRuntime`]: workspaces in memory listing memory projects, a fixed clock, a fake environment,
//! fake processes, a scripted git) and nothing it runs reads or writes the user's or starts a process (ATM-987).

use std::sync::Arc;

use atm_common::{
    Clock, ConfigValues, Environment, Processes, ProjectAddress, Result, SystemClock,
    SystemEnvironment,
};
use atm_db::{
    CustomizationStore, FileCustomizationStore, FileMachineStore, FileServerRecordStore,
    FileUndoStore, FileWatchStore, FileWorkspaceStore, MachineStore, StoreRegistry, UndoStore,
    WatchStore, WorkspaceStore,
};
use atm_fs::git::Git;
use atm_fs::processes::SystemProcesses;

use crate::foreign::ForeignProjectCache;
use crate::project::{ListedWorkspace, ProjectRuntime};
use crate::remote::{CorridorOpener, MachineLinks};
use crate::schemes::{ProjectScheme, ProjectSchemes};
use crate::{AtmConfig, Project, Workspaces};

#[cfg(any(test, feature = "memory"))]
#[allow(
    clippy::disallowed_types,
    reason = "the tests' runtime: seeded with the JSON a test writes"
)]
mod memory;

#[cfg(any(test, feature = "memory"))]
pub use memory::MemoryRuntime;

/// The server record's store as a front end uses it: `atm service` waits for its start lock (ATM-987)
pub use atm_db::server_record_store::{ServerRecordStore, ServerStartLock};

/// What one running atm has.
#[derive(Clone)]
pub struct AtmRuntime {
    config: AtmConfig,
    workspaces: Arc<dyn WorkspaceStore>,
    schemes: ProjectSchemes,
    clock: Arc<dyn Clock>,
    environment: Arc<dyn Environment>,
    processes: Arc<dyn Processes>,
    /// The machine's git, as atm asks it who runs atm and in which worktree (ATM-955)
    git: Git,
    /// The task stores it opens projects' stores through: none until its front end registers them (ATM-1181)
    stores: StoreRegistry,
    foreign: Arc<ForeignProjectCache>,
    /// The user's customization (ATM-903)
    customization: Arc<dyn CustomizationStore>,
    /// The user's undo list (ATM-1244)
    undo: Arc<dyn UndoStore>,
    /// What the agents' review watches keep (ATM-624)
    watches: Arc<dyn WatchStore>,
    /// The user's dashboard server's record
    server_record: Arc<dyn ServerRecordStore>,
    /// The machines the user reaches remote projects on (ATM-1034)
    machines: Arc<dyn MachineStore>,
    /// Their connections, each opened on first use and shared by every clone of the runtime (ATM-1035)
    links: Arc<MachineLinks>,
}

impl AtmRuntime {
    /// atm's configuration loaded in `environment` ([`AtmConfig::load_in`]), its workspaces in its state folder's
    /// files, its projects in folders, on the system's clock. A real run's is the process's environment, loaded where
    /// atm starts (once, by the CLI's `main` and the app's `start`); a unit test runs on [`MemoryRuntime`] instead.
    ///
    /// # Errors
    /// As [`AtmConfig::load_in`].
    pub fn load_in(environment: Arc<dyn Environment>, parameters: &ConfigValues) -> Result<Self> {
        let config = AtmConfig::load_in(&*environment, parameters)?;
        // An older atm's projects taken in from the legacy folder the environment names (T-501)
        let legacy = atm_common::home::legacy_folder_of(config.state_dir(), &*environment);
        let workspaces = Arc::new(FileWorkspaceStore::at(config.state_dir(), legacy));
        Ok(Self {
            workspaces,
            ..Self::of(config)
        }
        .with_environment(environment))
    }

    /// The runtime `config` says: its workspaces in its state folder's files (taking in no older atm's), its projects
    /// in folders, on the system's clock in the process's environment. What it reads of other projects is shared with
    /// every runtime of the same state folder in the process ([`ForeignProjectCache`]).
    #[must_use]
    pub fn of(config: AtmConfig) -> Self {
        let workspaces = Arc::new(FileWorkspaceStore::at(config.state_dir(), None));
        let foreign = ForeignProjectCache::of_state_folder(config.state_dir());
        Self {
            foreign,
            ..Self::new(config, workspaces)
        }
    }

    /// The runtime of these parts: `config`, and its workspaces in `workspaces`; its projects in folders, its user's
    /// customization in its state folder, on the system's clock in the process's environment until given others; what
    /// it reads of other projects its own.
    #[must_use]
    pub fn new(config: AtmConfig, workspaces: Arc<dyn WorkspaceStore>) -> Self {
        Self {
            customization: Arc::new(FileCustomizationStore::at(config.state_dir())),
            undo: Arc::new(FileUndoStore::at(config.state_dir())),
            watches: Arc::new(FileWatchStore::at(config.state_dir())),
            server_record: Arc::new(FileServerRecordStore::at(config.state_dir())),
            machines: Arc::new(FileMachineStore::at(config.state_dir())),
            links: Arc::new(MachineLinks::new(Arc::new(CorridorOpener))),
            config,
            workspaces,
            schemes: ProjectSchemes::files(),
            clock: Arc::new(SystemClock),
            environment: Arc::new(SystemEnvironment),
            processes: Arc::new(SystemProcesses),
            git: Git::system(),
            stores: StoreRegistry::default(),
            foreign: Arc::default(),
        }
    }

    /// The same, asking `git` who runs atm.
    #[must_use]
    pub fn with_git(mut self, git: Git) -> Self {
        self.git = git;
        self
    }

    /// The same, opening projects' task stores through `stores` (a front end's: [`crate::register_known_stores`]).
    #[must_use]
    pub fn with_stores(mut self, stores: StoreRegistry) -> Self {
        self.stores = stores;
        self
    }

    /// The same, keeping its user's customization in `customization`.
    #[must_use]
    pub fn with_customization(mut self, customization: Arc<dyn CustomizationStore>) -> Self {
        self.customization = customization;
        self
    }

    /// The same, keeping its user's undo list in `undo`.
    #[must_use]
    pub fn with_undo(mut self, undo: Arc<dyn UndoStore>) -> Self {
        self.undo = undo;
        self
    }

    /// The same, its agents' review watches keeping what they know in `watches`.
    #[must_use]
    pub fn with_watches(mut self, watches: Arc<dyn WatchStore>) -> Self {
        self.watches = watches;
        self
    }

    /// The same, keeping its user's dashboard server's record in `record`.
    #[must_use]
    pub fn with_server_record(mut self, record: Arc<dyn ServerRecordStore>) -> Self {
        self.server_record = record;
        self
    }

    /// The same, keeping its user's machines in `machines`.
    #[must_use]
    pub fn with_machines(mut self, machines: Arc<dyn MachineStore>) -> Self {
        self.machines = machines;
        self
    }

    /// The same, its machines' connections `links` (another runtime's, or ones opened another way).
    #[must_use]
    pub fn with_links(mut self, links: Arc<MachineLinks>) -> Self {
        self.links = links;
        self
    }

    /// Its machines' connections (reached by a machine's ID: [`crate::machines::Machines::link`]).
    pub(crate) fn links(&self) -> &MachineLinks {
        &self.links
    }

    /// Where the user's machines are kept (their reading and changing: [`crate::machines`]).
    pub(crate) fn machine_store(&self) -> &dyn MachineStore {
        &*self.machines
    }

    /// The same, for a task that outlives a call (a connection's watcher recording what it learns).
    pub(crate) fn shared_machine_store(&self) -> Arc<dyn MachineStore> {
        Arc::clone(&self.machines)
    }

    /// The user's machines, to list, add, rename and remove.
    #[must_use]
    pub fn machines(&self) -> crate::machines::Machines<'_> {
        crate::machines::Machines::of(self)
    }

    /// Where the user's dashboard server's record is kept: written by the server, read by `atm service`.
    #[must_use]
    pub fn server_record(&self) -> &dyn ServerRecordStore {
        &*self.server_record
    }

    /// Where the user's customization is kept (its reading and changing: [`crate::customization`]).
    pub(crate) fn customization_store(&self) -> &dyn CustomizationStore {
        &*self.customization
    }

    /// The same, among `processes`.
    #[must_use]
    pub fn with_processes(mut self, processes: Arc<dyn Processes>) -> Self {
        self.processes = processes;
        self
    }

    /// The same, on `clock`.
    #[must_use]
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    /// The same, in `environment`.
    #[must_use]
    pub fn with_environment(mut self, environment: Arc<dyn Environment>) -> Self {
        self.environment = environment;
        self
    }

    /// The same, opening `scheme`'s projects too (a test's memory ones), in the place of any of its scheme.
    #[must_use]
    pub fn with_scheme(mut self, scheme: Arc<dyn ProjectScheme>) -> Self {
        self.schemes = self.schemes.with(scheme);
        self
    }

    /// Its configuration.
    #[must_use]
    pub fn config(&self) -> &AtmConfig {
        &self.config
    }

    /// Where the workspaces are kept.
    #[must_use]
    pub fn workspace_store(&self) -> &Arc<dyn WorkspaceStore> {
        &self.workspaces
    }

    /// Its clock.
    #[must_use]
    pub fn clock(&self) -> &Arc<dyn Clock> {
        &self.clock
    }

    /// Its environment.
    #[must_use]
    pub fn environment(&self) -> &Arc<dyn Environment> {
        &self.environment
    }

    /// The machine's processes, as it finds, starts and stops them (a test's runtime, the test's own).
    #[must_use]
    pub fn processes(&self) -> &Arc<dyn Processes> {
        &self.processes
    }

    /// The workspaces. Each call is a set of its own, with its own summaries: a front end keeps one.
    #[must_use]
    pub fn workspaces(&self) -> Workspaces {
        Workspaces::of(self.clone())
    }

    /// The user's agent harnesses, which atm installs its skills for: theirs as its environment and configuration have
    /// them (a test's runtime, the test's own).
    #[must_use]
    pub fn harnesses(&self) -> crate::agents::Harnesses {
        crate::agents::Harnesses::of(self)
    }

    /// The project at `address`, opened by its scheme in this runtime: on this clock and environment and with this
    /// state folder.
    ///
    /// # Errors
    /// A scheme it has none of; what the scheme refuses.
    pub fn open_project(&self, address: &ProjectAddress) -> Result<Project> {
        self.schemes.open(address, Arc::new(self.clone()))
    }
}

impl ProjectRuntime for AtmRuntime {
    fn clock(&self) -> &Arc<dyn Clock> {
        &self.clock
    }

    fn environment(&self) -> &Arc<dyn Environment> {
        &self.environment
    }

    fn processes(&self) -> &Arc<dyn Processes> {
        &self.processes
    }

    fn stores(&self) -> &StoreRegistry {
        &self.stores
    }

    fn git(&self) -> &Git {
        &self.git
    }

    fn workspace_store(&self) -> &dyn WorkspaceStore {
        &*self.workspaces
    }

    fn watch_store(&self) -> &dyn WatchStore {
        &*self.watches
    }

    fn undo_store(&self) -> &dyn UndoStore {
        &*self.undo
    }

    fn listed_workspaces(&self) -> Vec<ListedWorkspace> {
        let workspaces = self.workspaces();
        workspaces
            .ids()
            .iter()
            .filter_map(|id| workspaces.get(id))
            .map(|workspace| ListedWorkspace {
                id: workspace.id().clone(),
                stamp: workspace.stamp(),
                entries: workspace.entries(),
            })
            .collect()
    }

    fn open_project(&self, address: &ProjectAddress) -> Result<Project> {
        Self::open_project(self, address)
    }

    fn foreign_cache(&self) -> &ForeignProjectCache {
        &self.foreign
    }
}

#[cfg(test)]
mod tests;
