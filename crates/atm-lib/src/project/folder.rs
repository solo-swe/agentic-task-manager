//! What only a project in a folder has: the folder the workspaces list it by, the default workspace it joins, and what
//! only its store has.

use std::path::PathBuf;
use std::sync::Arc;

use atm_common::{ProjectRecord, Result};
use atm_db::{JsonGitStore, StoreMaintenance};

use super::Project;

impl Project {
    /// The folder the workspaces list it by: its main worktree, as its version control names it (atm-vcs), so a project
    /// met in any of its worktrees is listed once. None for a project nowhere on disk.
    #[must_use]
    pub fn listed_folder(&self) -> Option<PathBuf> {
        let root = self.root()?;
        Some(atm_vcs::main_worktree(root, self.runtime().git()))
    }

    /// List it in the `default` workspace, which every project atm meets joins (refreshing its entry), by what it says
    /// of itself (its store's record), and say the ID it has there (`meta.id`, or another when that one is taken) and
    /// whether it is listed (`meta.dashboard.listed`). A project with no task data yet isn't listed.
    ///
    /// # Errors
    /// A project nowhere on disk (in memory), the state folder's lock or file.
    pub fn join_default_workspace(&self) -> Result<(String, bool)> {
        let path = self.listed_folder().ok_or_else(|| {
            atm_common::Error::Invalid("a project without a folder joins no workspace".into())
        })?;
        let store = self.runtime().workspace_store();
        let Ok(record) = self.store().record() else {
            return Ok(atm_db::registry::registered_id(
                store,
                &path,
                &ProjectRecord::default(),
            ));
        };
        atm_db::registry::register(store, &path, record, true)?;
        Ok(atm_db::registry::registered_id(store, &path, record))
    }

    /// The harness hook's cheap way into `default` (after every tool call): one read of the workspace's file, and
    /// joining it, without waiting for the lock, only when the project isn't in it yet or was last seen a day ago.
    /// Never fails: the hook must not disturb a tool call.
    pub fn join_default_workspace_if_needed(&self) {
        let store = self.runtime().workspace_store();
        if let Some(path) = self.listed_folder()
            && !atm_db::registry::seen_lately(store, &path)
            && let Ok(record) = self.store().record()
        {
            let _ = atm_db::registry::register(store, &path, record, false);
        }
    }

    /// What only its store has (the JSON-in-git store's merge driver, migrations and file locations), or none for a
    /// store without such things.
    #[must_use]
    pub fn store_maintenance(&self) -> Option<StoreMaintenance> {
        let root = self.root()?;
        let runtime = self.runtime();
        (crate::stores::store_key(self.config()) == JsonGitStore::KEY).then(|| {
            StoreMaintenance::new(
                root,
                Arc::clone(runtime.clock()),
                Arc::clone(runtime.processes()),
                runtime.git().clone(),
            )
        })
    }
}

#[cfg(test)]
mod tests;
