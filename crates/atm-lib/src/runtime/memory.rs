//! An atm of memory parts (ADR-013 §5), what a front end's unit tests run on: its workspaces in memory, listing
//! projects in memory (`memory:` addresses) or in a test's own folders, on a fixed clock, in an empty environment,
//! its state folder one that exists only when a test gives it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use atm_common::{FakeEnvironment, FixedClock, ProjectEntry, ProjectId, WorkspaceId};
use atm_db::MemoryWorkspaceStore;

use crate::schemes::{MemoryProject, MemoryScheme};
use crate::workspaces::Member;
use crate::{AtmConfig, AtmRuntime, Workspaces};

/// When each listed project joined its workspace
const JOINED: &str = "2026-05-01T08:00:00Z";

/// A project a workspace lists: in memory, or in a folder (for what is read from its working copy).
#[derive(Clone)]
enum ListedProject {
    Memory(MemoryProject),
    Folder(PathBuf),
}

/// The workspaces of an atm in memory and the projects each lists, in order: `default` always there.
#[derive(Clone)]
pub struct MemoryRuntime {
    listed: Vec<(WorkspaceId, Vec<(ProjectId, ListedProject)>)>,
    state: PathBuf,
    now: i64,
}

impl Default for MemoryRuntime {
    fn default() -> Self {
        Self {
            listed: vec![(WorkspaceId::default_workspace(), Vec::new())],
            state: "/nonexistent/atm-state".into(),
            now: Self::NOW,
        }
    }
}

impl MemoryRuntime {
    /// Its clock's time unless a test sets another: 2026-05-01T08:00:30Z
    pub const NOW: i64 = 1_777_622_430;

    /// `default` listing `project` as `p1`.
    #[must_use]
    pub fn of(project: MemoryProject) -> Self {
        Self::default().listing("default", "p1", project)
    }

    /// The same, its clock at `now`.
    #[must_use]
    pub fn at(mut self, now: i64) -> Self {
        self.now = now;
        self
    }

    /// The same, atm's state folder in `dir` (`dir/state`), for what is kept there: a reviewer's drafts, the app's
    /// session.
    #[must_use]
    pub fn with_state_dir(mut self, dir: &Path) -> Self {
        self.state = dir.join("state");
        self
    }

    /// The same, the workspace `workspace` (made when not there yet) listing `project` as `id` too.
    ///
    /// # Panics
    /// `workspace` or `id` isn't an ID: a test gives valid ones.
    #[must_use]
    pub fn listing(mut self, workspace: &str, id: &str, project: MemoryProject) -> Self {
        self.workspace_mut(workspace)
            .push((project_named(id), ListedProject::Memory(project)));
        self
    }

    /// The same, the workspace `workspace` listing the project in `folder` as `id` too.
    ///
    /// # Panics
    /// `workspace` or `id` isn't an ID.
    #[must_use]
    pub fn listing_folder(mut self, workspace: &str, id: &str, folder: &Path) -> Self {
        self.workspace_mut(workspace).push((
            project_named(id),
            ListedProject::Folder(folder.to_path_buf()),
        ));
        self
    }

    /// The same, with the workspace `workspace`, listing nothing yet when it is new.
    ///
    /// # Panics
    /// `workspace` isn't an ID.
    #[must_use]
    pub fn with_workspace(mut self, workspace: &str) -> Self {
        self.workspace_mut(workspace);
        self
    }

    fn workspace_mut(&mut self, workspace: &str) -> &mut Vec<(ProjectId, ListedProject)> {
        let id = workspace_named(workspace);
        let at = self
            .listed
            .iter()
            .position(|(w, _)| *w == id)
            .unwrap_or_else(|| {
                self.listed.push((id, Vec::new()));
                self.listed.len() - 1
            });
        &mut self.listed[at].1
    }

    /// The runtime: its memory projects opened by the `memory` scheme, each by its workspace and ID (two workspaces
    /// may each list a project of their own as `p1`), those in folders by `file`.
    #[must_use]
    pub fn runtime(&self) -> AtmRuntime {
        let mut store = MemoryWorkspaceStore::new();
        let mut scheme = MemoryScheme::default();
        for (workspace, projects) in &self.listed {
            let mut entries = Vec::new();
            for (id, listed) in projects {
                let path = match listed {
                    ListedProject::Memory(project) => {
                        let name = format!("{workspace}.{id}");
                        scheme = scheme.with(&name, project.clone());
                        format!("memory:{name}")
                    }
                    ListedProject::Folder(folder) => folder.to_string_lossy().into_owned(),
                };
                entries.push(ProjectEntry::new(id.as_str(), id.as_str(), &path, JOINED));
            }
            store = store.with_projects(workspace, entries);
        }
        AtmRuntime::new(AtmConfig::new(self.state.clone()), Arc::new(store))
            .with_clock(Arc::new(FixedClock::at(self.now)))
            .with_environment(Arc::new(FakeEnvironment::default()))
            .with_scheme(Arc::new(scheme))
    }

    /// Its workspaces.
    #[must_use]
    pub fn workspaces(&self) -> Workspaces {
        Workspaces::of(self.runtime())
    }

    /// The project `id` of `default`, as a front end gets it.
    ///
    /// # Panics
    /// It isn't there.
    #[must_use]
    pub fn member(&self, id: &str) -> Member {
        self.workspaces()
            .default_workspace()
            .member(&project_named(id))
            .expect("the project")
    }
}

#[cfg(test)]
mod tests;

fn workspace_named(id: &str) -> WorkspaceId {
    WorkspaceId::parse(id).expect("a workspace ID")
}

fn project_named(id: &str) -> ProjectId {
    ProjectId::parse(id).expect("a project ID")
}
