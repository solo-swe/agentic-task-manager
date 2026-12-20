//! What only a project in a folder has: the default workspace it joins, and what only its store has.

use std::sync::Arc;

use atm_common::Result;
use atm_db::folder::ProjectFolder;
use atm_db::{StoreKind, StoreMaintenance};

use super::Project;

impl Project {
    /// List it in the `default` workspace, which every project atm meets joins (refreshing its entry), and say the ID
    /// it has there (`meta.id`, or another when that one is taken) and whether it is listed (`meta.dashboard.listed`).
    ///
    /// # Errors
    /// A project nowhere on disk (in memory), the task folder's checks, the state folder's lock or file.
    pub fn join_default_workspace(&self) -> Result<(String, bool)> {
        let root = self.root().ok_or_else(|| {
            atm_common::Error::Invalid("a project without a folder joins no workspace".into())
        })?;
        let folder = ProjectFolder::find(root, self.runtime().git())?;
        let store = self.runtime().workspace_store();
        atm_db::registry::register(store, &folder, true)?;
        Ok(atm_db::registry::registered_id(store, &folder))
    }

    /// The harness hook's cheap way into `default` (after every tool call): one read of the workspace's file, and
    /// joining it, without waiting for the lock, only when the project isn't in it yet or was last seen a day ago.
    /// Never fails: the hook must not disturb a tool call.
    pub fn join_default_workspace_if_needed(&self) {
        if let Some(root) = self.root()
            && let Ok(folder) = ProjectFolder::find(root, self.runtime().git())
        {
            let _ = atm_db::registry::register_if_needed(self.runtime().workspace_store(), &folder);
        }
    }

    /// What only its store has (the JSON-in-git store's merge driver, migrations and file locations), or none for a
    /// store without such things.
    #[must_use]
    pub fn store_maintenance(&self) -> Option<StoreMaintenance> {
        let root = self.root()?;
        let runtime = self.runtime();
        matches!(StoreKind::of(self.config()), Ok(StoreKind::JsonGit)).then(|| {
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
