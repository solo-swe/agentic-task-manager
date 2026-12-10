//! The projects a workspace lists (ATM-840): a project atm knows joining another workspace by its ID, a folder the
//! user picked joining (set up first when it has no project yet), a project removed; and which registered projects
//! share a short name.

use std::path::{Path, PathBuf};

use atm_common::workspace_record::{AddedProject, RemovedProject};
use atm_common::{Error, ProjectAddress, ProjectId, Result, WorkspaceId};
use serde::ser::SerializeStruct;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Map, Value, json};

use super::Workspaces;

/// A project atm knows, joining a workspace (the server's POST body): its ID in the workspace that lists it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KnownProject {
    /// The workspace that lists it.
    pub workspace: WorkspaceId,
    /// Its ID there (never a path: an ID can't be one).
    pub project: ProjectId,
}

/// What adding a folder the user picked did (ATM-840).
#[derive(Debug, Clone, PartialEq)]
pub enum FolderAddition {
    /// The folder has no project yet: its root, for the page to offer setting one up there.
    NoProject(PathBuf),
    /// Its project joined the workspace.
    Added(Box<AddedProject>),
}

impl Serialize for FolderAddition {
    /// `{result: "no_project", folder}`, or the addition's own fields.
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        match self {
            Self::NoProject(root) => {
                let mut fields = serializer.serialize_struct("FolderAddition", 2)?;
                fields.serialize_field("result", "no_project")?;
                fields.serialize_field("folder", &root.to_string_lossy())?;
                fields.end()
            }
            Self::Added(added) => added.serialize(serializer),
        }
    }
}

impl FolderAddition {
    /// The addition as it is served.
    #[must_use]
    pub fn to_value(&self) -> Value {
        json!(self)
    }
}

/// The project's root for a folder the user picked (ATM-840): it must be an absolute path to a folder, and its task
/// folder neither a symlink nor leading outside the project (I6), as `atm db init` checks where it runs.
fn project_folder(folder: &Path) -> Result<PathBuf> {
    if !folder.is_absolute() || !folder.is_dir() {
        return Err(Error::Invalid(format!(
            "{}: not a folder",
            folder.to_string_lossy()
        )));
    }
    Ok(atm_db::jsongit::paths::find_paths(folder)?.root)
}

/// Whether the project at `root` has its task file, there or in its main worktree.
fn has_task_file(root: &Path) -> bool {
    let tasks = |r: &Path| r.join(atm_common::TASK_DIR).join(atm_common::TASKS_FILE);
    tasks(root).is_file() || tasks(&atm_db::jsongit::paths::main_worktree(root)).is_file()
}

impl Workspaces {
    /// Remove project `project`, by its ID, from workspace `id` only; its folder and tasks stay: `{removed, damaged}`.
    ///
    /// # Errors
    /// No such workspace or project, the state folder's lock or the file.
    pub fn remove_listed_project(
        &self,
        id: &WorkspaceId,
        project: &ProjectId,
    ) -> Result<RemovedProject> {
        let found = self.existing(id)?;
        let entry = found.find(project).ok_or_else(|| {
            Error::NotFound(format!("no project {project} in the workspace {id}"))
        })?;
        found.remove_project(project.as_str(), &entry.folder())
    }

    /// Add to workspace `id` the project `project` of workspace `from` (ATM-840): a project atm knows, named by its ID
    /// there (an ID is never a path). `{result, project, damaged}`, as [`Workspace::add_project`].
    ///
    /// # Errors
    /// No such workspace or project, the project's folder no longer a project, the state folder's lock or the file.
    pub fn add_known_project(
        &self,
        id: &WorkspaceId,
        from: &WorkspaceId,
        project: &ProjectId,
    ) -> Result<AddedProject> {
        let to = self.existing(id)?;
        let entry = self.existing(from)?.find(project).ok_or_else(|| {
            Error::NotFound(format!("no project {project} in the workspace {from}"))
        })?;
        let path = entry.folder();
        to.add_project(Some(&path.to_string_lossy()), &path)
    }

    /// Add to workspace `id` the project in `folder`, a folder the user picked in the app (ATM-840), checked as
    /// `atm db init` checks where it runs: an absolute path to a folder, its task folder neither a symlink nor leading
    /// outside the project (I6). A folder with no project yet answers `{result: "no_project", folder: the project's
    /// root}`, for the page to offer [`Self::set_up_folder`]; else `{result, project, damaged}`.
    ///
    /// # Errors
    /// No such workspace, not an absolute path to a folder, a symlinked task folder, a project that opted out of the
    /// dashboard, the state folder's lock or the file.
    pub fn add_folder(&self, id: &WorkspaceId, folder: &Path) -> Result<FolderAddition> {
        let to = self.existing(id)?;
        let root = project_folder(folder)?;
        if !has_task_file(&root) {
            return Ok(FolderAddition::NoProject(root));
        }
        to.add_project(Some(&folder.to_string_lossy()), folder)
            .map(|added| FolderAddition::Added(Box::new(added)))
    }

    /// Set up a project in `folder` (`atm db init`'s work, the project named after its folder) and add it to workspace
    /// `id` only, the one the user added it to (ATM-840; unlike `atm db init`, it doesn't join `default` too): only
    /// after the page's confirmation, which names the folder. A folder with a project already is only added.
    /// `{result, project, damaged, set_up: whether it was set up here}`.
    ///
    /// # Errors
    /// As [`Self::add_folder`], and what setting it up refuses (a store or git error).
    pub fn set_up_folder(&self, id: &WorkspaceId, folder: &Path) -> Result<AddedProject> {
        let to = self.existing(id)?;
        let root = project_folder(folder)?;
        let set_up = !has_task_file(&root);
        if set_up {
            let name = root
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let mut meta = Map::new();
            meta.insert("project".into(), json!(name));
            crate::settings::set_up_project(self.runtime(), &root, Some(&meta))?;
        }
        let mut added = to.add_project(Some(&root.to_string_lossy()), &root)?;
        added.set_up = Some(set_up);
        Ok(added)
    }

    /// The registered projects, in any workspace, whose short name (`meta.key`, ADR-007 §2) is `key` in any case, other
    /// than the one at `except` (the project asking, by where its runtime found it; a folder's however it is spelled):
    /// `(workspace, project's name)`, for `atm project key set`'s warning. A project that can't be read is left out.
    #[must_use]
    pub fn key_users(
        &self,
        key: &str,
        except: Option<&ProjectAddress>,
    ) -> Vec<(WorkspaceId, String)> {
        let except = except.cloned().map(crate::foreign::same_place);
        let mut found = Vec::new();
        for id in self.ids() {
            let Some(workspace) = self.get(&id) else {
                continue;
            };
            for entry in workspace.entries() {
                let here = entry.address().ok().map(crate::foreign::same_place);
                if here.is_some() && here == except {
                    continue;
                }
                let Ok(project) = workspace.project_tolerant(&entry) else {
                    continue;
                };
                let Ok(record) = project.store().record() else {
                    continue;
                };
                if atm_common::keys::project_key(record)
                    .is_some_and(|k| k.eq_ignore_ascii_case(key))
                {
                    let name = entry
                        .name()
                        .or(entry.id().map(ProjectId::as_str))
                        .unwrap_or_default();
                    found.push((id.clone(), name.to_string()));
                }
            }
        }
        found
    }
}

#[cfg(test)]
mod tests;
