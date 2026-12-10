//! Workspaces (ADR-003 §1, ADR-013): named lists of projects, kept in a [`WorkspaceStore`] (atm's state folder's files,
//! or memory in a test), `default` always there. `Workspaces` is the set of them: made, renamed and deleted here, their
//! look and place ([`look`]), what was opened last ([`recent`]) and the projects they list ([`membership`]). A [`Workspace`] is one list, with its projects'
//! summaries, worktrees and logos ([`listing`]: what the dashboard's project list shows), and a [`Member`] one of its
//! projects, what each read about it is answered from. A project whose files are broken is listed as missing, never
//! breaking the list (F18).

mod listing;
mod look;
mod member;
mod membership;
mod recent;
mod workspace;

pub use listing::{Listing, ListingStamp, ProjectListEntry, SearchResults, SummaryStamp};
pub use look::{
    NewWorkspace, WorkspaceChange, WorkspaceEdit, WorkspaceList, WorkspaceOrder, WorkspaceOverview,
};
pub use member::Member;
pub use membership::KnownProject;
pub use workspace::{ProjectStamp, Workspace, too_large};
// What a member's store is made of, for the front ends' `ETag`s (they depend on atm-lib, not atm-db)
pub use atm_db::{CopyStamp, StoreStamp};

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use atm_common::{ConfigValues, Error, Order, Result, WorkspaceId};
use atm_db::WorkspaceStore;

use crate::{AtmConfig, AtmRuntime};

/// Task data atm will read into memory to show (a big project's archive is a few MB).
pub const MAX_SERVED_BYTES: u64 = 100_000_000;
/// Characters of a search query that count.
pub const SEARCH_QUERY_CAP: usize = 200;
/// Task IDs per project in a search's answer.
pub const SEARCH_RESULTS_CAP: usize = 200;

/// The user's workspaces. Each one is opened once and kept (with its summary cache) while it exists.
pub struct Workspaces {
    /// What they are kept in, and what their projects are opened with
    runtime: AtmRuntime,
    opened: Mutex<HashMap<WorkspaceId, Arc<Workspace>>>,
}

/// `id` as the ID of a workspace that should be there: one that isn't an ID is no workspace (`NotFound`).
fn known(id: &str) -> Result<WorkspaceId> {
    WorkspaceId::parse(id)
        .map_err(|_| Error::NotFound(format!("no workspace {id} (see `atm workspace list`)")))
}

impl Workspaces {
    /// The workspaces as atm's configuration has them ([`AtmRuntime::load`], with no parameters).
    ///
    /// # Errors
    /// As [`AtmConfig::load`].
    pub fn open() -> Result<Self> {
        Ok(AtmRuntime::load(&ConfigValues::default())?.workspaces())
    }

    /// The workspaces of the state folder `home` (the server's, given on its command line), kept in its files.
    #[must_use]
    pub fn at(home: &Path) -> Self {
        AtmRuntime::of(AtmConfig::new(home.to_path_buf())).workspaces()
    }

    /// The workspaces `runtime` keeps ([`AtmRuntime::workspaces`]).
    #[must_use]
    pub fn of(runtime: AtmRuntime) -> Self {
        Self {
            runtime,
            opened: Mutex::new(HashMap::new()),
        }
    }

    /// What they are kept in and their projects opened with: its clock is the time their answers are given at.
    #[must_use]
    pub fn runtime(&self) -> &AtmRuntime {
        &self.runtime
    }

    fn store(&self) -> &dyn WorkspaceStore {
        self.runtime.workspace_store().as_ref()
    }

    /// Their IDs, in the user's order (ATM-839): `default` first and the rest sorted, until they are moved.
    #[must_use]
    pub fn ids(&self) -> Vec<String> {
        self.store()
            .workspaces(Order::Display)
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    /// The workspaces, in the user's order, and the one opened last.
    #[must_use]
    pub fn summary(&self) -> WorkspaceList {
        WorkspaceList {
            workspaces: self
                .ids()
                .iter()
                .filter_map(|id| self.get(id))
                .map(|w| WorkspaceOverview {
                    id: w.id().to_string(),
                    projects: w.entries().len(),
                    look: w.look(),
                })
                .collect(),
            recent: self.recent(),
        }
    }

    /// Workspace `id`, or `NotFound` (the app's and the routes' answer for one that isn't there).
    fn existing(&self, id: &str) -> Result<Arc<Workspace>> {
        self.get(id)
            .ok_or_else(|| Error::NotFound("unknown workspace".into()))
    }

    /// The workspace `id`, if there is one.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<Arc<Workspace>> {
        let id = WorkspaceId::parse(id)
            .ok()
            .filter(|id| self.store().exists(id))?;
        let mut opened = self
            .opened
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Some(Arc::clone(opened.entry(id.clone()).or_insert_with(|| {
            Arc::new(Workspace::new(self.runtime.clone(), id))
        })))
    }

    /// Make workspace `id`, with no projects. Whether it was made (false: it was there already).
    ///
    /// # Errors
    /// An invalid ID, the store.
    pub fn create(&self, id: &str) -> Result<bool> {
        self.store().create(&WorkspaceId::parse(id)?)
    }

    /// Delete workspace `id`; its projects stay where they are, and in the other workspaces that list them.
    ///
    /// # Errors
    /// `default`, no such workspace, the store.
    pub fn delete(&self, id: &str) -> Result<()> {
        let id = known(id)?;
        self.store().delete(&id)?;
        self.forget(&id);
        Ok(())
    }

    /// Rename workspace `id` to `new`; what was opened in it follows it.
    ///
    /// # Errors
    /// `default` on either side, an invalid or taken new ID, no such workspace, the store.
    pub fn rename(&self, id: &str, new: &str) -> Result<()> {
        let new = WorkspaceId::parse(new)?;
        let id = known(id)?;
        self.store().rename(&id, &new)?;
        self.forget(&id);
        Ok(())
    }

    fn forget(&self, id: &WorkspaceId) {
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
        self.get(WorkspaceId::DEFAULT)
            .expect("default is always there")
    }
}

#[cfg(test)]
mod integration_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
