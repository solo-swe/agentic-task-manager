//! One running atm (ADR-013 §5): its configuration, the store its workspaces are kept in, its clock and environment,
//! and the schemes it opens projects by. A front end builds one where it starts ([`AtmRuntime::load`]) and hands it
//! down; below it, workspaces and projects are opened through it, so a test builds one of its own parts (workspaces in
//! memory listing memory projects, a fixed clock, a fake environment) and nothing it runs reads or writes the user's.

use std::sync::Arc;

use atm_common::{
    Clock, ConfigValues, Environment, ProjectAddress, Result, SystemClock, SystemEnvironment,
};
use atm_db::{FileWorkspaceStore, WorkspaceStore};

use crate::foreign::ForeignProjectCache;
use crate::schemes::{ProjectScheme, ProjectSchemes};
use crate::{AtmConfig, Project, Workspaces};

#[cfg(any(test, feature = "memory"))]
mod memory;

#[cfg(any(test, feature = "memory"))]
pub use memory::MemoryRuntime;

/// What one running atm has.
#[derive(Clone)]
pub struct AtmRuntime {
    config: AtmConfig,
    workspaces: Arc<dyn WorkspaceStore>,
    schemes: ProjectSchemes,
    clock: Arc<dyn Clock>,
    environment: Arc<dyn Environment>,
    foreign: Arc<ForeignProjectCache>,
}

impl AtmRuntime {
    /// A real run's: atm's configuration loaded ([`AtmConfig::load`]), its workspaces in its state folder's files, its
    /// projects in folders, on the system's clock in the process's environment.
    ///
    /// # Errors
    /// As [`AtmConfig::load`].
    pub fn load(parameters: &ConfigValues) -> Result<Self> {
        Self::load_in(Arc::new(SystemEnvironment), parameters)
    }

    /// [`AtmRuntime::load`], in `environment`.
    ///
    /// # Errors
    /// As [`AtmConfig::load`].
    pub fn load_in(environment: Arc<dyn Environment>, parameters: &ConfigValues) -> Result<Self> {
        let config = AtmConfig::load_in(&*environment, parameters)?;
        Ok(Self::of(config).with_environment(environment))
    }

    /// The runtime `config` says: its workspaces in its state folder's files, its projects in folders, on the system's
    /// clock in the process's environment. What it reads of other projects is shared with every runtime of the same
    /// state folder in the process ([`ForeignProjectCache`]).
    #[must_use]
    pub fn of(config: AtmConfig) -> Self {
        let workspaces = Arc::new(FileWorkspaceStore::at(config.state_dir()));
        let foreign = ForeignProjectCache::of_state_folder(config.state_dir());
        Self {
            foreign,
            ..Self::new(config, workspaces)
        }
    }

    /// The runtime `project` runs in: the one that opened it, else its state folder's workspaces in files; on its clock
    /// and in its environment either way (a unit test's, so what is opened through them reads nothing of the user's).
    #[must_use]
    pub fn of_project(project: &Project) -> Self {
        project
            .given_runtime()
            .cloned()
            .unwrap_or_else(|| Self::of(AtmConfig::new(project.state_dir())))
            .with_clock(Arc::clone(project.clock()))
            .with_environment(Arc::clone(project.environment()))
    }

    /// The runtime of these parts: `config`, and its workspaces in `workspaces`; its projects in folders, on the
    /// system's clock in the process's environment until given others; what it reads of other projects its own.
    #[must_use]
    pub fn new(config: AtmConfig, workspaces: Arc<dyn WorkspaceStore>) -> Self {
        Self {
            config,
            workspaces,
            schemes: ProjectSchemes::files(),
            clock: Arc::new(SystemClock),
            environment: Arc::new(SystemEnvironment),
            foreign: Arc::default(),
        }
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

    /// What it has read of the projects its workspaces list, for other projects' tasks (`foreign`).
    #[must_use]
    pub(crate) fn foreign_cache(&self) -> &ForeignProjectCache {
        &self.foreign
    }

    /// The workspaces. Each call is a set of its own, with its own summaries: a front end keeps one.
    #[must_use]
    pub fn workspaces(&self) -> Workspaces {
        Workspaces::of(self.clone())
    }

    /// The project at `address`, opened by its scheme, on this clock and environment and with this state folder; with
    /// `tolerant`, a malformed task file is read as far as it can be (to show it).
    ///
    /// # Errors
    /// A scheme it has none of; what the scheme refuses.
    pub fn open_project(&self, address: &ProjectAddress, tolerant: bool) -> Result<Project> {
        let project = self.schemes.open(address, tolerant)?;
        Ok(project.in_runtime(self.clone(), address.clone()))
    }
}

#[cfg(test)]
mod tests;
