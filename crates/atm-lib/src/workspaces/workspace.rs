//! One workspace: its list of projects as its file has it, each project opened from its entry, its subscription, and
//! adding and removing projects.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use atm_common::workspace_record::{
    AddedProject, ListedProject, ProjectList, PrunedProjects, RemovedProject,
};
use atm_common::{
    Error, MachineGroup, Order, PathText, ProjectAddress, ProjectEntry, ProjectId, Result,
    Revision, WorkspaceId,
};
use atm_db::{OnChange, StoreStamp, Subscription, WorkspaceStore, registry};

use super::listing::{RemoteListEntry, SummaryRecord, remote_entries};
use super::{MAX_SERVED_BYTES, Member};
use crate::project::ProjectRuntime;
use crate::settings::get_logo;
use crate::snapshot::project_stamp;
use crate::{AtmRuntime, Project};

/// One workspace: its list of projects, and each one's summary, computed again only when its task data or claims
/// changed, or the day did (the completions count by day), or a project its tasks depend on did (T-553).
pub struct Workspace {
    /// What it is kept in, and what its projects are opened with
    runtime: AtmRuntime,
    id: WorkspaceId,
    pub(super) summaries: Mutex<HashMap<String, SummaryRecord>>,
}

/// The file and content type of `project`'s logo (`meta.logo`, or one found), if it has one.
pub(super) fn logo_of(project: &Project) -> Option<(PathBuf, &'static str)> {
    let (found, _) = get_logo(project).ok()?;
    found.map(|logo| (logo.file, logo.content_type))
}

/// Whether a project's task data (by its store stamp) is too large to read in to show: its task file over
/// [`MAX_SERVED_BYTES`].
#[must_use]
pub fn too_large(stamp: &StoreStamp) -> bool {
    stamp.has_tasks() && stamp.size > MAX_SERVED_BYTES
}

/// What one of a workspace's projects is made of now: its store's data and its reviews (ATM-606: what waits on the
/// user is in its summary).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectStamp {
    pub store: StoreStamp,
    /// None without a review store
    pub reviews: Option<Revision>,
}

impl Workspace {
    pub(super) fn new(runtime: AtmRuntime, id: WorkspaceId) -> Self {
        Self {
            runtime,
            id,
            summaries: Mutex::new(HashMap::new()),
        }
    }

    fn store(&self) -> &dyn WorkspaceStore {
        self.runtime.workspace_store().as_ref()
    }

    /// Its ID.
    #[must_use]
    pub fn id(&self) -> &WorkspaceId {
        &self.id
    }

    /// What it is kept in and its projects opened with: its clock is the time its answers are given at.
    #[must_use]
    pub fn runtime(&self) -> &AtmRuntime {
        &self.runtime
    }

    /// How it looks: its name, icon and color, those set (ATM-839).
    pub(super) fn look(&self) -> atm_common::WorkspaceLook {
        self.store().look(&self.id)
    }

    /// Where its project `id`'s logo is served, relative to the dashboard: `p/<id>/logo` in `default` (the v1
    /// address), `api/v2/workspaces/<w>/projects/<id>/logo` in another.
    #[must_use]
    pub fn logo_route(&self, id: &ProjectId) -> String {
        if self.id.is_default() {
            format!("p/{id}/logo")
        } else {
            format!("api/v2/workspaces/{}/projects/{id}/logo", self.id())
        }
    }

    /// Its projects' entries as its store has them now, in the user's order (a cheap read, on every request).
    #[must_use]
    pub fn entries(&self) -> Vec<ProjectEntry> {
        self.store().projects(&self.id, Order::Display)
    }

    /// Its remote projects, a group per machine, as its file lists them (ATM-1043).
    #[must_use]
    pub fn machine_groups(&self) -> Vec<MachineGroup> {
        self.store().machine_groups(&self.id)
    }

    /// Its projects as its file lists them, each with `missing` (no readable task file there now): `{id, name, path,
    /// missing, …}`. For the Workspaces screen (ATM-844), which lists any workspace's projects: read without the lock,
    /// never writing, and not opening it (no `recent.json`), unlike [`Self::listing`]'s readers.
    #[must_use]
    pub fn members(&self) -> Vec<ListedProject> {
        self.entries()
            .into_iter()
            .map(|entry| ListedProject {
                missing: self.is_missing(&entry),
                entry,
            })
            .collect()
    }

    /// Its remote projects as its file lists them, each with its machine's name (ATM-1053: the Workspaces screen lists
    /// them after its own, by machine). Read as [`Self::members`] is, reaching no machine.
    #[must_use]
    pub fn remote_members(&self) -> Vec<RemoteListEntry> {
        remote_entries(&self.machine_groups(), &self.runtime().machines().list())
    }

    /// Whether `entry`'s project isn't there to read now: it can't be opened at its address, or its store holds no task
    /// data (whichever store it is: the project says, never a file looked at). Read tolerantly: data that is there but
    /// malformed is a project to show what is wrong with, never one to prune.
    fn is_missing(&self, entry: &ProjectEntry) -> bool {
        self.project_tolerant(entry)
            .map_or(true, |project| !project.store().exists())
    }

    /// What its record is at: it changes when the list does.
    #[must_use]
    pub fn stamp(&self) -> Option<Revision> {
        self.store().revision(&self.id)
    }

    /// The entry of its project `id`.
    #[must_use]
    pub fn find(&self, id: &ProjectId) -> Option<ProjectEntry> {
        self.entries().into_iter().find(|e| e.id() == Some(id))
    }

    /// The project of `entry`, opened by its address's scheme ([`AtmRuntime::open_project`]).
    ///
    /// # Errors
    /// An entry that has no address; as [`AtmRuntime::open_project`].
    pub fn project(&self, entry: &ProjectEntry) -> Result<Project> {
        self.runtime.open_project(&entry.address()?, false)
    }

    /// The project of `entry`, read tolerantly (to show it).
    ///
    /// # Errors
    /// As [`Workspace::project`].
    pub fn project_tolerant(&self, entry: &ProjectEntry) -> Result<Project> {
        self.runtime.open_project(&entry.address()?, true)
    }

    /// What the project is made of now, or none when it is missing, refused or has no task file.
    #[must_use]
    pub fn data_stamp(&self, entry: &ProjectEntry) -> Option<ProjectStamp> {
        let project = self.project(entry).ok()?;
        let store = project_stamp(&project);
        store.has_tasks().then(|| ProjectStamp {
            store,
            reviews: crate::review_pages::reviews_stamp(&project),
        })
    }

    /// The file and content type of a project's logo (`meta.logo`, or one found), if it has one.
    #[must_use]
    pub fn logo(&self, entry: &ProjectEntry) -> Option<(PathBuf, &'static str)> {
        logo_of(&self.project_tolerant(entry).ok()?)
    }

    /// Its project `id`, there and readable: where a request about one project starts.
    ///
    /// # Errors
    /// `NotFound`: "unknown project" when it has no such project, "not found" when the project's task data is missing
    /// or refused.
    pub fn member(&self, id: &ProjectId) -> Result<Member> {
        let entry = self
            .find(id)
            .ok_or_else(|| Error::NotFound("unknown project".into()))?;
        let stamp = self
            .data_stamp(&entry)
            .ok_or_else(|| Error::NotFound("not found".into()))?;
        Ok(Member {
            entry,
            stamp: stamp.store,
            runtime: self.runtime.clone(),
        })
    }

    /// `on_change`, called only when what the page shows of `entry`'s project changed ([`crate::shown`]), the project
    /// opened again each time.
    pub(super) fn on_shown_change(&self, entry: &ProjectEntry, on_change: OnChange) -> OnChange {
        let runtime = self.runtime.clone();
        let address = entry.address().ok();
        crate::shown::on_shown_change(
            move || {
                address
                    .as_ref()
                    .and_then(|a| runtime.open_project(a, false).ok())
            },
            on_change,
        )
    }

    /// Be told when it changes, until the subscription is dropped: its list (and the list of workspaces), and the data
    /// of each project it lists now that can be opened, their subscriptions merged. `on_change` runs on the stores'
    /// threads, and atm-lib holds no lock while it runs.
    ///
    /// # Errors
    /// Its list or a project's store can't be watched.
    pub fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        let mut parts = Vec::new();
        for entry in self.entries() {
            if let Ok(project) = self.project(&entry) {
                // Only what the page shows changing (ATM-767): a lease renewed alone tells nothing
                let shown = self.on_shown_change(&entry, Arc::clone(&on_change));
                parts.push(project.subscribe(shown)?);
                // Its reviews too, when it has some (ATM-606: what waits on the user is in its summary); a project
                // without a reviews folder isn't given one
                let has_reviews = project
                    .root()
                    .is_some_and(|r| r.join(atm_common::TASK_DIR).join("reviews").is_dir());
                if has_reviews {
                    let reviews = project.review_store();
                    let watched =
                        crate::reviews::ReviewStore::subscribe(&reviews, Arc::clone(&on_change));
                    parts.push(watched?);
                }
            }
        }
        parts.push(self.store().subscribe(on_change)?);
        Ok(Subscription::merged(parts))
    }

    /// Its projects, each with whether it is missing (a record that couldn't be read is replaced).
    ///
    /// # Errors
    /// The store.
    pub fn list_projects(&self) -> Result<ProjectList> {
        registry::list_projects(self.store(), &self.id, &|entry| self.is_missing(entry))
    }

    /// The folder `target` names, from `cwd` (`~` the home folder its runtime's environment names).
    fn target_folder(&self, target: &str, cwd: &Path) -> PathBuf {
        let home = self.runtime.environment().home_folder();
        atm_common::pathtext::normalize(&cwd.join(expand_home_in(target, home.as_deref())))
    }

    /// Add the project at `target` (a folder in it; `cwd` when none; `~` the home folder its runtime's environment
    /// names): the project whose root its version control names for the folder, listed by its main worktree, by what
    /// its store says of it.
    ///
    /// # Errors
    /// Not a folder, no task data there, a project that opted out of the dashboard, the store.
    pub fn add_project(&self, target: Option<&str>, cwd: &Path) -> Result<AddedProject> {
        let folder = match target.filter(|t| !t.is_empty()) {
            Some(t) => self.target_folder(t, cwd),
            None => cwd.to_path_buf(),
        };
        if !folder.is_dir() {
            return Err(Error::Invalid(format!(
                "{}: not a directory",
                target.unwrap_or_default()
            )));
        }
        let root = atm_vcs::project_root(&folder, self.runtime.git());
        let project = self
            .runtime
            .open_project(&ProjectAddress::of_folder(&root), true)?;
        let path = project.listed_folder().unwrap_or(root);
        let record = project.store().record().map_err(|_| {
            Error::failed(format!(
                "no task data in {}. Run /atm-create-tasks there first.",
                path.join(atm_common::TASK_DIR).shown()
            ))
        })?;
        registry::add_project(self.store(), &self.id, &path, record)
    }

    /// Remove the project with the ID or path `target` (`~` the home folder its runtime's environment names; a folder
    /// in a project naming that project, by the folder it is listed by).
    ///
    /// # Errors
    /// No such project, the store.
    pub fn remove_project(&self, target: &str, cwd: &Path) -> Result<RemovedProject> {
        let mut named = vec![self.target_folder(target, cwd).shown()];
        let folder = cwd.join(target);
        if !target.is_empty() && folder.is_dir() {
            let git = self.runtime.git();
            let root = atm_vcs::project_root(&atm_common::home::absolute(&folder), git);
            named.push(atm_vcs::main_worktree(&root, git).shown());
        }
        registry::remove_project(self.store(), &self.id, target, &named)
    }

    /// Move project `project` just before `before`, or last without one (ATM-904: the Projects section's order, the
    /// user's): its projects' IDs in their order afterwards.
    ///
    /// # Errors
    /// What [`atm_common::WorkspaceRecord::move_project`] refuses, the store.
    pub fn move_project(
        &self,
        project: &ProjectId,
        before: Option<&ProjectId>,
    ) -> Result<Vec<ProjectId>> {
        let mut order = Err(Error::NotFound(format!("no workspace {}", self.id)));
        self.store().update(&self.id, &mut |record| {
            let moved = record.move_project(project, before)?;
            order = Ok(record
                .projects()
                .iter()
                .filter_map(|e| e.id().cloned())
                .collect());
            Ok(moved)
        })?;
        order
    }

    /// Remove the projects whose task folder is gone.
    ///
    /// # Errors
    /// The store.
    pub fn prune(&self) -> Result<PrunedProjects> {
        registry::prune(self.store(), &self.id, &|entry| self.is_missing(entry))
    }
}

/// `~` and `~/…` in `home`; any other path, or without a home folder, as it is.
fn expand_home_in(path: &str, home: Option<&Path>) -> PathBuf {
    match (path.strip_prefix('~'), home) {
        (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with('/') => {
            home.join(rest.trim_start_matches('/'))
        }
        _ => PathBuf::from(path),
    }
}

#[cfg(test)]
mod tests;
