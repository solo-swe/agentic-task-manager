//! A project opened from a folder in it: the store and version control its settings name, its root, the default
//! workspace it joins, and what only its store has.

use std::path::Path;
use std::sync::Arc;

use atm_common::{Result, SystemClock, SystemEnvironment};
use atm_db::ProjectConfig;
use atm_vcs::Vcs;

use super::Project;
use crate::maintenance::StoreMaintenance;

impl Project {
    /// The project at or above `cwd`, on the store its settings name. Nothing is read until its data is asked for.
    ///
    /// # Errors
    /// The task folder's checks, an unusable settings file, a store atm doesn't know.
    pub fn open(cwd: &Path) -> Result<Self> {
        Self::opened(atm_db::open(cwd, false)?)
    }

    /// The project at or above `cwd`, its task file read as far as it can be, saying what is wrong instead of refusing
    /// it (T-377): for showing it (the REST API, `atm task list --derived --tolerant`).
    ///
    /// # Errors
    /// As [`Project::open`].
    pub fn open_tolerant(cwd: &Path) -> Result<Self> {
        Self::opened(atm_db::open(cwd, true)?)
    }

    fn opened(opened: atm_db::ProjectStore) -> Result<Self> {
        // The version control is checked on open, so a project naming one atm doesn't know is refused at once
        atm_vcs::open(&opened.root, &opened.config.vcs)?;
        // Another project's task, a dependency of one here, is looked up among the registered projects (ADR-007 §7)
        crate::foreign::install();
        Ok(Self {
            store: opened.store,
            actor: None,
            clock: Arc::new(SystemClock),
            environment: Arc::new(SystemEnvironment),
            state_dir: None,
            vcs: None,
            reviews: None,
            opened: Some((opened.root, opened.config)),
        })
    }

    /// Its root folder, when it was opened from one.
    #[must_use]
    pub fn root(&self) -> Option<&Path> {
        self.opened.as_ref().map(|(root, _)| root.as_path())
    }

    /// Its configuration (its settings file's; the defaults without one), when it was opened from a folder.
    #[must_use]
    pub fn config(&self) -> Option<&ProjectConfig> {
        self.opened.as_ref().map(|(_, config)| config)
    }

    /// Its version control: the one it was given ([`Project::with_vcs`]), else as its settings name it when it was
    /// opened from a folder.
    #[must_use]
    pub fn vcs(&self) -> Option<Vcs> {
        if let Some(given) = &self.vcs {
            return Some(given.clone());
        }
        let (root, config) = self.opened.as_ref()?;
        atm_vcs::open(root, &config.vcs).ok().map(Vcs::from)
    }

    /// List it in the `default` workspace, which every project atm meets joins (refreshing its entry), and say the ID
    /// it has there (`meta.id`, or another when that one is taken) and whether it is listed (`meta.dashboard.listed`).
    ///
    /// # Errors
    /// A project given its store (no folder), the task folder's checks, the state folder's lock or file.
    pub fn join_default_workspace(&self) -> Result<(String, bool)> {
        let root = self.root().ok_or_else(|| {
            atm_common::Error::Invalid("a project without a folder joins no workspace".into())
        })?;
        let paths = atm_db::jsongit::paths::find_paths(root)?;
        let store = self.workspace_store();
        atm_db::registry::register(&store, &paths, true)?;
        Ok(atm_db::registry::registered_id(&store, &paths))
    }

    /// The harness hook's cheap way into `default` (after every tool call): one read of the workspace's file, and
    /// joining it, without waiting for the lock, only when the project isn't in it yet or was last seen a day ago.
    /// Never fails: the hook must not disturb a tool call.
    pub fn join_default_workspace_if_needed(&self) {
        if let Some(root) = self.root()
            && let Ok(paths) = atm_db::jsongit::paths::find_paths(root)
        {
            let _ = atm_db::registry::register_if_needed(&self.workspace_store(), &paths);
        }
    }

    /// The workspaces of its state folder ([`Project::state_dir`]).
    fn workspace_store(&self) -> atm_db::FileWorkspaceStore {
        atm_db::FileWorkspaceStore::at(&self.state_dir())
    }

    /// What only its store has (the JSON-in-git store's merge driver, migrations and file locations), or none for a
    /// store without such things.
    #[must_use]
    pub fn store_maintenance(&self) -> Option<StoreMaintenance> {
        let (root, config) = self.opened.as_ref()?;
        (config.store == atm_db::open::DEFAULT_STORE)
            .then(|| StoreMaintenance::at(root).with_clock(Arc::clone(&self.clock)))
    }
}

#[cfg(test)]
mod tests;
