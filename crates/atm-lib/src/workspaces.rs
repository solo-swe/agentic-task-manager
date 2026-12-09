//! Workspaces (ADR-003 §1): named lists of projects in atm's state folder, `default` always there. `Workspaces` is the
//! state folder's set of them: made, renamed and deleted here, their look and place ([`look`]), what was opened last
//! ([`recent`]) and the projects they list ([`membership`]). A [`Workspace`] is one list, with its projects'
//! summaries, worktrees and logos ([`listing`]: what the dashboard's project list shows), and a [`Member`] one of its
//! projects, what each read about it is answered from. A project whose files are broken is listed as missing, never
//! breaking the list (F18).

mod listing;
mod look;
mod member;
mod membership;
mod recent;
mod workspace;

pub use listing::Listing;
pub use look::{NewWorkspace, WorkspaceChange, WorkspaceOrder};
pub use member::{Member, is_object_id};
pub use membership::KnownProject;
pub use workspace::{Workspace, file_stamp, folder, too_large};

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use atm_common::home::state_dir;
use atm_common::{Error, Result};
use atm_db::registry::{DEFAULT_WORKSPACE, FileRegistry, ordered_workspace_ids, read_recent};
use serde_json::{Value, json};

/// Task data atm will read into memory to show (a big project's archive is a few MB).
pub const MAX_SERVED_BYTES: u64 = 100_000_000;
/// Characters of a search query that count.
pub const SEARCH_QUERY_CAP: usize = 200;
/// Task IDs per project in a search's answer.
pub const SEARCH_RESULTS_CAP: usize = 200;

/// The workspaces of a state folder. Each one is opened once and kept (with its summary cache) while it exists.
pub struct Workspaces {
    home: PathBuf,
    opened: Mutex<HashMap<String, Arc<Workspace>>>,
}

impl Workspaces {
    /// The workspaces of atm's state folder.
    #[must_use]
    pub fn open() -> Self {
        Self::at(&state_dir())
    }

    /// The workspaces of the state folder `home` (the server's, given on its command line).
    #[must_use]
    pub fn at(home: &Path) -> Self {
        Self {
            home: home.to_path_buf(),
            opened: Mutex::new(HashMap::new()),
        }
    }

    /// Their IDs, in the user's order (ATM-839): `default` first and the rest sorted, until they are moved.
    #[must_use]
    pub fn ids(&self) -> Vec<String> {
        ordered_workspace_ids(&self.home)
    }

    /// `{workspaces: [{id, projects: how many, name?, icon?, color?}], recent: the one opened last}`, in the user's
    /// order; `name`, `icon` and `color` only when set (ATM-839).
    #[must_use]
    pub fn summary(&self) -> Value {
        let list: Vec<Value> = self
            .ids()
            .iter()
            .filter_map(|id| self.get(id))
            .map(|w| {
                let mut entry = json!({"id": w.id(), "projects": w.entries().len()});
                for (field, value) in w.look() {
                    entry[field] = value;
                }
                entry
            })
            .collect();
        json!({"workspaces": list, "recent": self.recent()})
    }

    /// Workspace `id`, or `NotFound` (the app's and the routes' answer for one that isn't there).
    fn existing(&self, id: &str) -> Result<Arc<Workspace>> {
        self.get(id)
            .ok_or_else(|| Error::NotFound("unknown workspace".into()))
    }

    /// The workspace `id`, if there is one.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<Arc<Workspace>> {
        let registry = FileRegistry::workspace(&self.home, id);
        if !atm_db::registry::valid_workspace_id(id) || !registry.exists() {
            return None;
        }
        let mut opened = self
            .opened
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Some(Arc::clone(
            opened
                .entry(id.to_string())
                .or_insert_with(|| Arc::new(Workspace::new(registry))),
        ))
    }

    /// Make workspace `id`, with no projects. Whether it was made (false: it was there already).
    ///
    /// # Errors
    /// An invalid ID, the state folder's lock or the file.
    pub fn create(&self, id: &str) -> Result<bool> {
        FileRegistry::workspace(&self.home, id).create()
    }

    /// Delete workspace `id`; its projects stay where they are, and in the other workspaces that list them.
    ///
    /// # Errors
    /// `default`, no such workspace, the state folder's lock or the file.
    pub fn delete(&self, id: &str) -> Result<()> {
        FileRegistry::workspace(&self.home, id).delete()?;
        self.forget(id);
        Ok(())
    }

    /// Rename workspace `id` to `new`; the last opened follows it.
    ///
    /// # Errors
    /// `default` on either side, an invalid or taken new ID, no such workspace, the state folder's lock or the file.
    pub fn rename(&self, id: &str, new: &str) -> Result<()> {
        FileRegistry::workspace(&self.home, id).rename(new)?;
        self.forget(id);
        if read_recent(&self.home)
            .get("workspace")
            .and_then(Value::as_str)
            == Some(id)
        {
            self.set_recent(new, None)?;
        }
        Ok(())
    }

    fn forget(&self, id: &str) {
        self.opened
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(id);
    }

    /// The `default` workspace, which every project atm meets joins.
    ///
    /// # Panics
    /// Never: `default` is always there.
    #[must_use]
    pub fn default_workspace(&self) -> Arc<Workspace> {
        self.get(DEFAULT_WORKSPACE)
            .expect("default is always there")
    }
}

#[cfg(test)]
mod integration_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
