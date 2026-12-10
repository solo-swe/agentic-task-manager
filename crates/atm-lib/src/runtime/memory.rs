//! An atm of memory parts (ADR-013 §5), what a front end's unit tests run on: its workspaces in memory, listing
//! projects in memory (`memory:` addresses) or in a test's own folders, on a fixed clock, in an empty environment,
//! its state folder one that exists only when a test gives it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use atm_common::{
    FakeEnvironment, FixedClock, Instant, ProjectAddress, ProjectEntry, ProjectId, WorkspaceId,
};
use atm_db::MemoryWorkspaceStore;

use crate::schemes::{MemoryProject, MemoryScheme};
use crate::workspaces::Member;
use crate::{AtmConfig, AtmRuntime, Project, Workspaces};

/// When each listed project joined its workspace: 2026-05-01T08:00:00Z
const JOINED: Instant = Instant::from_unix_seconds(1_777_622_400);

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
    /// Its clock, shared by every runtime it builds, so a test moves their time together
    clock: Arc<FixedClock>,
    environment: FakeEnvironment,
}

impl Default for MemoryRuntime {
    fn default() -> Self {
        Self {
            listed: vec![(WorkspaceId::default_workspace(), Vec::new())],
            state: "/nonexistent/atm-state".into(),
            clock: Arc::new(FixedClock::at(Self::NOW)),
            environment: FakeEnvironment::default(),
        }
    }
}

impl MemoryRuntime {
    /// Its clock's time unless a test sets another: 2026-05-01T08:00:30Z
    pub const NOW: Instant = Instant::from_unix_seconds(1_777_622_430);

    /// `default` listing `project` as `p1`.
    #[must_use]
    pub fn of(project: MemoryProject) -> Self {
        Self::default().listing("default", "p1", project)
    }

    /// The same, on a clock of its own at `now`.
    #[must_use]
    pub fn at(mut self, now: Instant) -> Self {
        self.clock = Arc::new(FixedClock::at(now));
        self
    }

    /// The same, on a clock of its own at `iso` (`2026-01-02T03:04:05Z`).
    ///
    /// # Panics
    /// `iso` isn't an ISO 8601 time.
    #[must_use]
    pub fn at_iso(mut self, iso: &str) -> Self {
        self.clock = Arc::new(FixedClock::at_iso(iso));
        self
    }

    /// Its clock, for a test to move.
    #[must_use]
    pub fn clock(&self) -> &Arc<FixedClock> {
        &self.clock
    }

    /// The same, atm's state folder in `dir` (`dir/state`), for what is kept there: a reviewer's drafts, the app's
    /// session.
    #[must_use]
    pub fn with_state_dir(mut self, dir: &Path) -> Self {
        self.state = dir.join("state");
        self
    }

    /// The same, its environment `environment` (an empty one unless a test gives it one).
    #[must_use]
    pub fn in_environment(mut self, environment: FakeEnvironment) -> Self {
        self.environment = environment;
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
            .with_clock(Arc::clone(&self.clock) as Arc<dyn atm_common::Clock>)
            .with_environment(Arc::new(self.environment.clone()))
            .with_scheme(Arc::new(scheme))
    }

    /// The project `id` of `default`, opened in [`Self::runtime`], as a command or a rule works on it.
    ///
    /// # Panics
    /// It isn't there, or can't be opened.
    #[must_use]
    pub fn open(&self, id: &str) -> Project {
        let default = WorkspaceId::default_workspace();
        let id = project_named(id);
        let listed = self
            .listed
            .iter()
            .find(|(w, _)| *w == default)
            .and_then(|(_, projects)| projects.iter().find(|(p, _)| *p == id))
            .map(|(_, listed)| listed)
            .expect("the project");
        let address = match listed {
            ListedProject::Memory(_) => {
                ProjectAddress::parse(&format!("memory:{default}.{id}")).expect("an address")
            }
            ListedProject::Folder(folder) => ProjectAddress::of_folder(folder),
        };
        self.runtime()
            .open_project(&address, false)
            .expect("the project opened")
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
