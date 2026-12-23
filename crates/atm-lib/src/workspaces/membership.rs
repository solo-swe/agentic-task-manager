//! The projects a workspace lists (ATM-840): a project atm knows joining another workspace by its ID, a folder the
//! user picked joining (set up first when it has no project yet), a project removed.

use std::path::{Path, PathBuf};

use atm_common::workspace_record::{AddedProject, RemovedProject};
use atm_common::{Error, PathText, ProjectAddress, ProjectId, Result, WorkspaceId};
use serde::ser::SerializeStruct;
use serde::{Deserialize, Serialize, Serializer};

use atm_fs::git::Git;

use super::Workspaces;
use crate::project::ProjectRuntime;

/// A project atm knows, joining a workspace (the server's POST body): its ID in the workspace that lists it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KnownProject {
    /// The workspace that lists it.
    pub workspace: WorkspaceId,
    /// Its ID there (never a path: an ID can't be one).
    pub project: ProjectId,
}

/// Where a project goes in its workspace's order (ATM-904, the server's PATCH body): just before `before`, or last
/// without one.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectPlace {
    pub before: Option<ProjectId>,
}

/// A workspace's projects in the user's order, after one moved (ATM-904).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ProjectOrder {
    pub workspace: WorkspaceId,
    pub projects: Vec<ProjectId>,
}

/// What adding a project the user named did (ATM-840): a folder they picked may have none yet; a project atm knows
/// always joins.
#[derive(Debug, Clone, PartialEq)]
pub enum ProjectAddition {
    /// The folder has no project yet: its root, for the page to offer setting one up there.
    NoProject(PathBuf),
    /// Its project joined the workspace.
    Added(Box<AddedProject>),
}

impl Serialize for ProjectAddition {
    /// `{result: "no_project", folder}`, or the addition's own fields.
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        match self {
            Self::NoProject(root) => {
                let mut fields = serializer.serialize_struct("ProjectAddition", 2)?;
                fields.serialize_field("result", "no_project")?;
                fields.serialize_field("folder", &root.shown())?;
                fields.end()
            }
            Self::Added(added) => added.serialize(serializer),
        }
    }
}

// Its TypeScript type, as its `Serialize` writes it
const _: () = {
    #[derive(Serialize, specta::Type)]
    #[serde(rename_all = "snake_case")]
    #[expect(dead_code, reason = "only its type is read, for TypeScript")]
    enum FolderResult {
        NoProject,
    }
    #[derive(Serialize, specta::Type)]
    #[serde(rename = "ProjectAddition", untagged)]
    #[expect(dead_code, reason = "only its type is read, for TypeScript")]
    enum ServedProjectAddition {
        NoProject {
            result: FolderResult,
            folder: String,
        },
        Added(Box<AddedProject>),
    }
    impl specta::Type for ProjectAddition {
        fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
            <ServedProjectAddition as specta::Type>::definition(types)
        }
    }
};

/// The project's root for a folder the user picked (ATM-840), as its version control names it: the folder must be an
/// absolute path to a folder, and the root's task folder neither a symlink nor leading outside the project (I6), as
/// `atm db init` checks where it runs.
fn project_folder(folder: &Path, git: &Git) -> Result<PathBuf> {
    if !folder.is_absolute() || !folder.is_dir() {
        return Err(Error::Invalid(format!("{}: not a folder", folder.shown())));
    }
    let root = atm_vcs::project_root(folder, git);
    atm_db::folder::check_task_folder(&root, &root.join(atm_common::TASK_DIR))?;
    Ok(root)
}

impl Workspaces {
    /// Whether the project at `root` has task data, as its store says: there, or in its main worktree (as its version
    /// control names it).
    fn has_task_data(&self, root: &Path) -> bool {
        let runtime = self.runtime();
        let has_data = |folder: &Path| {
            runtime
                .open_project(&ProjectAddress::of_folder(folder))
                .is_ok_and(|project| project.store().exists())
        };
        has_data(root) || has_data(&atm_vcs::main_worktree(root, runtime.git()))
    }

    /// Remove project `project`, by its ID, from workspace `id` only; its folder and tasks stay: `{removed, damaged}`.
    ///
    /// # Errors
    /// No such workspace or project, the state folder's lock or the file.
    pub fn remove_listed_project(
        &self,
        id: &WorkspaceId,
        project: &ProjectId,
    ) -> Result<RemovedProject> {
        let found = self.workspace(id)?;
        let entry = found.find(project).ok_or_else(|| {
            Error::NotFound(format!("no project {project} in the workspace {id}"))
        })?;
        found.remove_project(project.as_str(), &entry.folder())
    }

    /// Move project `project` of workspace `id` to `place` in its order (ATM-904: the sidebar's Projects section, the
    /// web app's chooser): the workspace's projects in their order afterwards.
    ///
    /// # Errors
    /// No such workspace or project, `before` the project itself, the state folder's lock or the file.
    pub fn move_listed_project(
        &self,
        id: &WorkspaceId,
        project: &ProjectId,
        place: &ProjectPlace,
    ) -> Result<ProjectOrder> {
        let projects = self
            .workspace(id)?
            .move_project(project, place.before.as_ref())?;
        Ok(ProjectOrder {
            workspace: id.clone(),
            projects,
        })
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
        let to = self.workspace(id)?;
        let entry = self.workspace(from)?.find(project).ok_or_else(|| {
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
    pub fn add_folder(&self, id: &WorkspaceId, folder: &Path) -> Result<ProjectAddition> {
        let to = self.workspace(id)?;
        let root = project_folder(folder, self.runtime().git())?;
        if !self.has_task_data(&root) {
            return Ok(ProjectAddition::NoProject(root));
        }
        to.add_project(Some(&folder.to_string_lossy()), folder)
            .map(|added| ProjectAddition::Added(Box::new(added)))
    }

    /// Set up a project in `folder` (`atm db init`'s work, the project named after its folder) and add it to workspace
    /// `id` only, the one the user added it to (ATM-840; unlike `atm db init`, it doesn't join `default` too): only
    /// after the page's confirmation, which names the folder. A folder with a project already is only added.
    /// `{result, project, damaged, set_up: whether it was set up here}`.
    ///
    /// # Errors
    /// As [`Self::add_folder`], and what setting it up refuses (a store or git error).
    pub fn set_up_folder(&self, id: &WorkspaceId, folder: &Path) -> Result<AddedProject> {
        let to = self.workspace(id)?;
        let root = project_folder(folder, self.runtime().git())?;
        let set_up = !self.has_task_data(&root);
        if set_up {
            let name = root
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let meta = atm_common::ProjectInfo::named(&name);
            crate::settings::set_up_project(self.runtime(), &root, Some(&meta))?;
        }
        let mut added = to.add_project(Some(&root.to_string_lossy()), &root)?;
        added.set_up = Some(set_up);
        Ok(added)
    }
}

#[cfg(test)]
mod tests;
