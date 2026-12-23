//! What the user opened, most recently first (`recent.conf` in atm's state folder, config; ADR-013): the workspaces,
//! and in each the projects, for [`crate::Order::LastAccessed`].
//!
//! ```text
//! recent.0 = work
//! recent.0.projects.0 = p2
//! recent.0.projects.1 = p1
//! recent.1 = default
//! ```
//!
//! What isn't an ID is left out when it is read. `recent.json`, from before the state folder was config, is read only to
//! move it ([`AccessRecord::from_json`]).

use serde::Deserialize;

use crate::json_record::{lenient, lenient_elements, lenient_fields, lenient_object};
use crate::{ConfigEntry, ConfigValues, ProjectId, WorkspaceId};

/// How many workspaces, and projects per workspace, it remembers: older ones fall off the end.
const KEPT: usize = 100;
/// Its list in its file.
const RECENT: &str = "recent";
/// A workspace's projects, under its entry.
const PROJECTS: &str = "projects";

/// The workspaces and projects the user opened, most recently first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccessRecord {
    opened: Vec<OpenedWorkspace>,
}

/// A workspace opened, and its projects opened, most recently first.
#[derive(Debug, Clone, PartialEq, Eq)]
struct OpenedWorkspace {
    workspace: WorkspaceId,
    projects: Vec<ProjectId>,
}

/// `list` with `id` first, once, at most [`KEPT`] long.
fn first<T: PartialEq + Clone>(list: Vec<T>, id: &T) -> Vec<T> {
    let mut next = vec![id.clone()];
    next.extend(list.into_iter().filter(|other| other != id));
    next.truncate(KEPT);
    next
}

impl AccessRecord {
    /// What the file's config `values` holds.
    #[must_use]
    pub fn from_config(values: &ConfigValues) -> Self {
        let opened = values
            .list(RECENT)
            .iter()
            .filter_map(|entry| {
                Some(OpenedWorkspace {
                    workspace: WorkspaceId::parse(entry.value.as_deref()?).ok()?,
                    projects: entry
                        .keys
                        .list(PROJECTS)
                        .iter()
                        .filter_map(|p| ProjectId::parse(p.value.as_deref()?).ok())
                        .collect(),
                })
            })
            .collect();
        Self { opened }
    }

    /// Its config, as its file holds it.
    #[must_use]
    pub fn to_config(&self) -> ConfigValues {
        let entries: Vec<ConfigEntry> = self
            .opened
            .iter()
            .map(|opened| {
                let projects: Vec<ConfigEntry> = opened
                    .projects
                    .iter()
                    .map(|p| ConfigEntry {
                        value: Some(p.to_string()),
                        keys: ConfigValues::default(),
                    })
                    .collect();
                let mut keys = ConfigValues::default();
                let _ = keys.set_list(PROJECTS, &projects);
                ConfigEntry {
                    value: Some(opened.workspace.to_string()),
                    keys,
                }
            })
            .collect();
        let mut values = ConfigValues::default();
        let _ = values.set_list(RECENT, &entries);
        values
    }

    /// What `recent.json`'s text holds, read leniently to move it: from before ADR-013 (each workspace's last project,
    /// the last workspace) or after (the lists). Text that isn't such an object holds nothing.
    #[must_use]
    pub fn from_json(text: &str) -> Self {
        let Ok(file) = serde_json::from_str::<AccessFile>(text) else {
            return Self::default();
        };
        let (workspaces, projects) = match file.accessed {
            Some(lists) => (lists.workspaces, lists.projects.unwrap_or_default().0),
            None => (
                file.workspace.into_iter().collect(),
                file.projects
                    .unwrap_or_default()
                    .0
                    .into_iter()
                    .map(|(w, p)| (w, RecentProjects(vec![p])))
                    .collect(),
            ),
        };
        let mut opened: Vec<OpenedWorkspace> = workspaces
            .into_iter()
            .map(|workspace| OpenedWorkspace {
                workspace,
                projects: Vec::new(),
            })
            .collect();
        for (workspace, recent) in projects {
            match opened.iter_mut().find(|o| o.workspace == workspace) {
                Some(own) => own.projects = recent.0,
                None => opened.push(OpenedWorkspace {
                    workspace,
                    projects: recent.0,
                }),
            }
        }
        opened.truncate(KEPT);
        Self { opened }
    }

    /// The workspaces opened, most recently first.
    #[must_use]
    pub fn workspaces(&self) -> Vec<WorkspaceId> {
        self.opened.iter().map(|o| o.workspace.clone()).collect()
    }

    /// The projects opened in `workspace`, most recently first.
    #[must_use]
    pub fn projects_in(&self, workspace: &WorkspaceId) -> Vec<ProjectId> {
        self.opened
            .iter()
            .find(|o| o.workspace == *workspace)
            .map(|o| o.projects.clone())
            .unwrap_or_default()
    }

    /// `workspace` was opened, and in it `project` when given: each goes first.
    pub fn open(&mut self, workspace: &WorkspaceId, project: Option<&ProjectId>) {
        let mut projects = self.projects_in(workspace);
        if let Some(project) = project {
            projects = first(projects, project);
        }
        let this = OpenedWorkspace {
            workspace: workspace.clone(),
            projects,
        };
        self.opened.retain(|o| o.workspace != *workspace);
        self.opened.insert(0, this);
        self.opened.truncate(KEPT);
    }

    /// `workspace` is gone, or is called `new` now: its place and its projects' follow it, or go.
    pub fn moved(&mut self, workspace: &WorkspaceId, new: Option<&WorkspaceId>) {
        match new {
            Some(new) => {
                for opened in &mut self.opened {
                    if opened.workspace == *workspace {
                        opened.workspace = new.clone();
                    }
                }
            }
            None => self.opened.retain(|o| o.workspace != *workspace),
        }
    }
}

/// `recent.json`, as atm wrote it before the state folder was config.
#[derive(Deserialize)]
struct AccessFile {
    /// The workspace opened last, before ADR-013.
    #[serde(default, deserialize_with = "lenient")]
    workspace: Option<WorkspaceId>,
    /// Each workspace's project opened last, before ADR-013.
    #[serde(default, deserialize_with = "lenient")]
    projects: Option<ByWorkspace<ProjectId>>,
    /// Everything opened, most recently first, from ADR-013 on.
    #[serde(default, deserialize_with = "lenient_object")]
    accessed: Option<AccessLists>,
}

/// The lists of what was opened, most recently first: what is in them that isn't an ID is left out.
#[derive(Default, Deserialize)]
struct AccessLists {
    #[serde(default, deserialize_with = "lenient_elements")]
    workspaces: Vec<WorkspaceId>,
    #[serde(default, deserialize_with = "lenient")]
    projects: Option<ByWorkspace<RecentProjects>>,
}

/// The projects opened in a workspace, most recently first: what in the stored list isn't a project ID is left out.
#[derive(Default, Deserialize)]
#[serde(transparent)]
struct RecentProjects(#[serde(deserialize_with = "lenient_elements")] Vec<ProjectId>);

/// A stored object keyed by workspace ID, in the file's order: a key that isn't a workspace ID, or a value that isn't
/// read, is left out.
struct ByWorkspace<T>(Vec<(WorkspaceId, T)>);

impl<T> Default for ByWorkspace<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<'de, T: serde::de::DeserializeOwned> Deserialize<'de> for ByWorkspace<T> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error as _;
        let fields = lenient_fields(deserializer)?
            .ok_or_else(|| D::Error::custom("not an object keyed by workspace"))?;
        Ok(Self(
            fields
                .into_iter()
                .filter_map(|(workspace, value)| {
                    Some((WorkspaceId::parse(&workspace).ok()?, value?))
                })
                .collect(),
        ))
    }
}

#[cfg(test)]
mod tests;
