use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use atm_common::{
    FakeEnvironment, FakeProcesses, FixedClock, Instant, ProjectAddress, ProjectEntry, ProjectId,
    WorkspaceId,
};
use atm_db::{
    CustomizationStore, MachineStore, MemoryCustomizationStore, MemoryMachineStore,
    MemoryServerRecordStore, MemoryStore, MemoryWatchStore, MemoryWorkspaceStore,
    ServerRecordStore, WatchStore,
};
use atm_fs::git::Git;
use atm_fs::git::scripted::ScriptedGit;
use atm_review::ReviewStore;
use atm_vcs::Vcs;

use crate::remote::{FakeLinkOpener, LinkOpener, MachineLinks};
use crate::schemes::{MemoryProject, MemoryScheme};
use crate::workspaces::Member;
use crate::{AtmConfig, AtmRuntime, Project, Workspaces};

const JOINED: Instant = Instant::from_unix_seconds(1_777_622_400);

#[derive(Clone)]
enum ListedProject {
    Memory(MemoryProject),
    Folder(PathBuf),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WorkspaceStorage {
    Memory,
    StateFolder,
}

/// The workspaces of an atm in memory and the projects each lists, in order: `default` always there.
#[derive(Clone)]
pub struct MemoryRuntime {
    listed: Vec<(WorkspaceId, Vec<(ProjectId, ListedProject)>)>,
    workspace_storage: WorkspaceStorage,
    state: PathBuf,
    clock: Arc<FixedClock>,
    environment: FakeEnvironment,
    processes: Arc<FakeProcesses>,
    git: Arc<ScriptedGit>,
    customization: Arc<MemoryCustomizationStore>,
    undo: Arc<atm_db::MemoryUndoStore>,
    watches: Arc<MemoryWatchStore>,
    server_record: Arc<MemoryServerRecordStore>,
    machines: Arc<MemoryMachineStore>,
    opener: Arc<FakeLinkOpener>,
    links: Arc<MachineLinks>,
}

impl Default for MemoryRuntime {
    fn default() -> Self {
        Self {
            listed: vec![(WorkspaceId::default_workspace(), Vec::new())],
            workspace_storage: WorkspaceStorage::Memory,
            state: "/nonexistent/atm-state".into(),
            clock: Arc::new(FixedClock::at(Self::NOW)),
            environment: FakeEnvironment::default(),
            processes: Arc::default(),
            git: Arc::default(),
            customization: Arc::default(),
            undo: Arc::default(),
            watches: Arc::default(),
            server_record: Arc::default(),
            machines: Arc::default(),
            opener: Arc::default(),
            links: Arc::new(MachineLinks::new(Arc::new(FakeLinkOpener::default()))),
        }
        .reaching(FakeLinkOpener::default())
    }
}

impl MemoryRuntime {
    /// Its clock's time unless a test sets another: 2026-05-01T08:00:30Z
    pub const NOW: Instant = Instant::from_unix_seconds(1_777_622_430);

    /// The clone ID its changes are stamped with.
    pub const REPLICA: &str = "a1";

    /// `default` listing the project holding `tasks` as `p1`.
    #[must_use]
    pub fn of(tasks: MemoryStore) -> Self {
        Self::default().listing("default", "p1", tasks)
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

    /// The same, atm's state folder in `dir` (`dir/state`), for what is kept there: the app's session.
    #[must_use]
    pub fn with_state_dir(mut self, dir: &Path) -> Self {
        self.state = dir.join("state");
        self
    }

    /// The same, atm's state folder `state` itself, for a test that writes what atm keeps there as atm would.
    #[must_use]
    pub fn in_state_folder(mut self, state: &Path) -> Self {
        self.state = state.to_path_buf();
        self
    }

    /// The same, its workspaces kept in the files of its state folder ([`Self::with_state_dir`]) as atm keeps them,
    /// rather than in memory: for a command that adds a project to a workspace or reads what one lists. No workspace
    /// lists the projects it is given in memory then; [`Self::open`] still opens them.
    #[must_use]
    pub fn keeping_workspaces_in_state_folder(mut self) -> Self {
        self.workspace_storage = WorkspaceStorage::StateFolder;
        self
    }

    /// The same, among `processes` (none unless a test gives them), shared by every runtime it builds.
    #[must_use]
    pub fn among(mut self, processes: FakeProcesses) -> Self {
        self.processes = Arc::new(processes);
        self
    }

    /// Its processes, for a test to see what was started and stopped.
    #[must_use]
    pub fn processes(&self) -> &Arc<FakeProcesses> {
        &self.processes
    }

    /// The same, asking `git` who runs atm (its user's name) and in which worktree.
    #[must_use]
    pub fn asking(mut self, git: ScriptedGit) -> Self {
        self.git = Arc::new(git);
        self
    }

    /// The same, its user's customization kept as `text` (a file's: one a newer atm wrote, one that isn't one).
    #[must_use]
    pub fn customized(mut self, text: &str) -> Self {
        self.customization = Arc::new(MemoryCustomizationStore::of_text(text));
        self
    }

    /// Its user's dashboard server's record, for a test to keep one (a server running) and see what was kept.
    #[must_use]
    pub fn server_record(&self) -> &dyn ServerRecordStore {
        &*self.server_record
    }

    /// The same, its user's machines kept as `text` (a file's: one a newer atm wrote, one that isn't one).
    #[must_use]
    pub fn with_machines_text(mut self, text: &str) -> Self {
        self.machines = Arc::new(MemoryMachineStore::of_text(text));
        self
    }

    /// The same, its machines' connections opened by `opener` (each kept once opened, for every runtime it builds).
    #[must_use]
    pub fn reaching(mut self, opener: FakeLinkOpener) -> Self {
        self.opener = Arc::new(opener);
        self.links = Arc::new(MachineLinks::new(
            Arc::clone(&self.opener) as Arc<dyn LinkOpener>
        ));
        self
    }

    /// How its machines' connections open, for a test to see which were opened.
    #[must_use]
    pub fn link_opener(&self) -> &Arc<FakeLinkOpener> {
        &self.opener
    }

    /// Its user's machines, for a test to see what was kept.
    #[must_use]
    pub fn machine_store(&self) -> &Arc<MemoryMachineStore> {
        &self.machines
    }

    /// Its user's customization, for a test to see what was kept.
    #[must_use]
    pub fn customization(&self) -> &Arc<MemoryCustomizationStore> {
        &self.customization
    }

    /// The same, its environment `environment` (an empty one unless a test gives it one).
    #[must_use]
    pub fn in_environment(mut self, environment: FakeEnvironment) -> Self {
        self.environment = environment;
        self
    }

    /// The same, the workspace `workspace` (made when not there yet) listing as `id` too a project in memory holding
    /// `tasks`, its reviews in a review store in memory of its own, without version control.
    ///
    /// # Panics
    /// `workspace` or `id` isn't an ID: a test gives valid ones.
    #[must_use]
    pub fn listing(mut self, workspace: &str, id: &str, tasks: MemoryStore) -> Self {
        self.workspace_mut(workspace).push((
            project_named(id),
            ListedProject::Memory(MemoryProject::new(tasks)),
        ));
        self
    }

    /// The same, the project `id` of `default` keeping its reviews in `reviews`.
    ///
    /// # Panics
    /// `default` lists no project `id` in memory.
    #[must_use]
    pub fn with_reviews(mut self, id: &str, reviews: Arc<Mutex<dyn ReviewStore + Send>>) -> Self {
        let project = self.memory_project_mut("default", id);
        *project = project.clone().with_reviews(reviews);
        self
    }

    /// The same, the project `id` of `default` holding in its local record what a claims store's file holding `stored`
    /// would give.
    ///
    /// # Panics
    /// `default` lists no project `id` in memory.
    #[must_use]
    pub fn with_claims(
        mut self,
        id: &str,
        stored: &serde_json::Map<String, serde_json::Value>,
    ) -> Self {
        let project = self.memory_project_mut("default", id);
        *project = project.clone().with_claims(stored);
        self
    }

    /// The same, the project `id` of `default` on `vcs`.
    ///
    /// # Panics
    /// `default` lists no project `id` in memory.
    #[must_use]
    pub fn with_vcs(self, id: &str, vcs: Vcs) -> Self {
        self.with_vcs_in("default", id, vcs)
    }

    /// The same, the project `id` of `workspace` on `vcs`.
    ///
    /// # Panics
    /// `workspace` lists no project `id` in memory.
    #[must_use]
    pub fn with_vcs_in(mut self, workspace: &str, id: &str, vcs: Vcs) -> Self {
        let project = self.memory_project_mut(workspace, id);
        *project = project.clone().with_vcs(vcs);
        self
    }

    fn memory_project_mut(&mut self, workspace: &str, id: &str) -> &mut MemoryProject {
        let id = project_named(id);
        self.workspace_mut(workspace)
            .iter_mut()
            .find_map(|(p, listed)| match listed {
                ListedProject::Memory(project) if *p == id => Some(project),
                _ => None,
            })
            .expect("a project in memory")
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
    /// may each list a project of their own as `p1`), those in folders by `file`; its workspaces in memory, or in its
    /// state folder's files ([`Self::keeping_workspaces_in_state_folder`]).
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
                entries.push(ProjectEntry::new(id, id.as_str(), &path, JOINED));
            }
            store = store.with_projects(workspace, entries);
        }
        let config = AtmConfig::new(self.state.clone());
        let runtime = match self.workspace_storage {
            WorkspaceStorage::Memory => AtmRuntime::new(config, Arc::new(store)),
            WorkspaceStorage::StateFolder => AtmRuntime::of(config),
        };
        let git = Git::of(Arc::clone(&self.git) as Arc<dyn atm_fs::git::GitCommands>);
        let stores = crate::stores::register_known_stores(atm_db::StoreRegistry::default(), &git);
        runtime
            .with_clock(Arc::clone(&self.clock) as Arc<dyn atm_common::Clock>)
            .with_replica(atm_common::ReplicaId::parse(Self::REPLICA).unwrap_or_default())
            .with_environment(Arc::new(self.environment.clone()))
            .with_processes(Arc::clone(&self.processes) as Arc<dyn atm_common::Processes>)
            .with_git(git)
            .with_scheme(Arc::new(scheme))
            .with_stores(stores)
            .with_customization(Arc::clone(&self.customization) as Arc<dyn CustomizationStore>)
            .with_undo(Arc::clone(&self.undo) as Arc<dyn atm_db::UndoStore>)
            .with_watches(Arc::clone(&self.watches) as Arc<dyn WatchStore>)
            .with_server_record(Arc::clone(&self.server_record) as Arc<dyn ServerRecordStore>)
            .with_machines(Arc::clone(&self.machines) as Arc<dyn MachineStore>)
            .with_links(Arc::clone(&self.links))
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
            .open_project(&address)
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
