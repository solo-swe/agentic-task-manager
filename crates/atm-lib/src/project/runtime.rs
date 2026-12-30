use std::sync::Arc;

use atm_common::{
    Clock, Environment, Processes, ProjectAddress, ProjectEntry, ReplicaId, Result, Revision,
    WorkspaceId,
};

use atm_db::{StoreRegistry, UndoStore, WatchStore, WorkspaceStore};

use crate::foreign::ForeignProjectCache;
use crate::project::Project;

/// A workspace as a project's runtime lists it: what other projects' tasks are looked up among.
#[derive(Debug, Clone)]
pub struct ListedWorkspace {
    /// Its ID.
    pub id: WorkspaceId,
    /// What its file is now: it changes when the projects it lists do.
    pub stamp: Option<Revision>,
    /// The projects it lists, in order.
    pub entries: Vec<ProjectEntry>,
}

/// The atm a project runs in, as the project sees it.
pub trait ProjectRuntime: Send + Sync {
    /// Where the time comes from.
    fn clock(&self) -> &Arc<dyn Clock>;

    /// The clone ID every field its changes write is stamped with (ADR-022): one per running atm.
    fn replica(&self) -> &ReplicaId;

    /// Where environment variables come from.
    fn environment(&self) -> &Arc<dyn Environment>;

    /// The machine's processes (ATM-954).
    fn processes(&self) -> &Arc<dyn Processes>;

    /// The machine's git, as atm asks it who runs atm (its user's name) and in which worktree (ATM-955).
    fn git(&self) -> &atm_fs::git::Git;

    /// The task stores it can open, by the key a project's configuration names (ATM-1181).
    fn stores(&self) -> &StoreRegistry;

    /// Where the workspaces are kept: the `default` one a project in a folder joins.
    fn workspace_store(&self) -> &dyn WorkspaceStore;

    /// Where the agents' review watches keep what they know between watches (ATM-624).
    fn watch_store(&self) -> &dyn WatchStore;

    /// Where its user's undo list is kept (ATM-1244): the changes atm made to tasks, to take back and make again.
    fn undo_store(&self) -> &dyn UndoStore;

    /// The workspaces, each with the projects it lists.
    fn listed_workspaces(&self) -> Vec<ListedWorkspace>;

    /// The project at `address`, opened by its scheme in this runtime.
    ///
    /// # Errors
    /// A scheme it has none of; what the scheme refuses.
    fn open_project(&self, address: &ProjectAddress) -> Result<Project>;

    /// What it has read of the projects its workspaces list, for other projects' tasks.
    fn foreign_cache(&self) -> &ForeignProjectCache;

    /// The task digests it keeps, one per project and collection.
    fn task_digests(&self) -> &crate::task_digest::TaskDigests;

    /// The views of stored review rounds it keeps, made once each (ATM-1403).
    fn review_views(&self) -> &crate::review_pages::ReviewViews;
}
