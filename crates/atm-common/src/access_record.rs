//! What the user opened, most recently first (`recent.json` in atm's state folder, ADR-013): the workspaces, and in
//! each the projects, for [`crate::Order::LastAccessed`]. An [`AccessRecord`] is read leniently ([`crate::stored`]), so
//! what atm doesn't know is written back as it was; it keeps writing `workspace` and `projects` (the last opened of
//! each), which an atm from before ADR-013 reads.

use serde::de::DeserializeOwned;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::stored::{StoredLayout, lenient, lenient_elements, lenient_object, stored_record};
use crate::{ProjectId, WorkspaceId};

/// How many workspaces, and projects per workspace, it remembers: older ones fall off the end.
const KEPT: usize = 100;

/// The workspaces and projects the user opened, most recently first.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct AccessRecord {
    /// The workspace opened last, as an atm from before ADR-013 reads it.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    workspace: Option<WorkspaceId>,
    /// Each workspace's project opened last, as an atm from before ADR-013 reads them.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    projects: Option<ByWorkspace<ProjectId>>,
    /// Everything opened, most recently first; none in a file from before ADR-013.
    #[serde(
        default,
        deserialize_with = "lenient_object",
        skip_serializing_if = "Option::is_none"
    )]
    accessed: Option<AccessLists>,
    #[serde(skip)]
    layout: StoredLayout,
}

stored_record!(AccessRecord, Serialize);

/// The lists of what was opened, most recently first: what is in them that isn't an ID is left out.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct AccessLists {
    #[serde(default, deserialize_with = "lenient_elements")]
    workspaces: Vec<WorkspaceId>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    projects: Option<ByWorkspace<RecentProjects>>,
}

/// The projects opened in a workspace, most recently first: what in the stored list isn't a project ID is left out.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
struct RecentProjects(#[serde(deserialize_with = "lenient_elements")] Vec<ProjectId>);

/// A stored object keyed by workspace ID, in the file's order: a key that isn't a workspace ID, or a value that isn't
/// read, is left out.
#[derive(Debug, Clone, PartialEq)]
struct ByWorkspace<T>(Vec<(WorkspaceId, T)>);

impl<T> Default for ByWorkspace<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> ByWorkspace<T> {
    fn get(&self, workspace: &WorkspaceId) -> Option<&T> {
        self.0.iter().find(|(w, _)| w == workspace).map(|(_, v)| v)
    }

    /// `value` is `workspace`'s, in its place when it had one, else last.
    fn insert(&mut self, workspace: WorkspaceId, value: T) {
        match self.0.iter_mut().find(|(w, _)| *w == workspace) {
            Some((_, own)) => *own = value,
            None => self.0.push((workspace, value)),
        }
    }

    fn remove(&mut self, workspace: &WorkspaceId) -> Option<T> {
        let at = self.0.iter().position(|(w, _)| w == workspace)?;
        Some(self.0.remove(at).1)
    }
}

impl<T: Serialize> Serialize for ByWorkspace<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (workspace, value) in &self.0 {
            map.serialize_entry(workspace, value)?;
        }
        map.end()
    }
}

impl<'de, T: DeserializeOwned> Deserialize<'de> for ByWorkspace<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let stored = Map::<String, Value>::deserialize(deserializer)?;
        Ok(Self(
            stored
                .into_iter()
                .filter_map(|(workspace, value)| {
                    Some((
                        WorkspaceId::parse(&workspace).ok()?,
                        serde_json::from_value(value).ok()?,
                    ))
                })
                .collect(),
        ))
    }
}

/// `list` with `id` first, once, at most [`KEPT`] long.
fn first<T: PartialEq + Clone>(list: Vec<T>, id: &T) -> Vec<T> {
    let mut next = vec![id.clone()];
    next.extend(list.into_iter().filter(|other| other != id));
    next.truncate(KEPT);
    next
}

impl AccessRecord {
    /// The record a stored value is: anything but an object holds nothing.
    #[must_use]
    pub fn from_value(value: Value) -> Self {
        serde_json::from_value(value).unwrap_or_default()
    }

    /// The workspaces opened, most recently first. A file from before ADR-013 gives the last one only.
    #[must_use]
    pub fn workspaces(&self) -> Vec<WorkspaceId> {
        match &self.accessed {
            Some(accessed) => accessed.workspaces.clone(),
            None => self.workspace.clone().into_iter().collect(),
        }
    }

    /// The projects opened in `workspace`, most recently first. A file from before ADR-013 gives the last one only.
    #[must_use]
    pub fn projects_in(&self, workspace: &WorkspaceId) -> Vec<ProjectId> {
        match &self.accessed {
            Some(accessed) => accessed
                .projects
                .as_ref()
                .and_then(|projects| projects.get(workspace))
                .map(|recent| recent.0.clone())
                .unwrap_or_default(),
            None => self
                .projects
                .as_ref()
                .and_then(|projects| projects.get(workspace))
                .cloned()
                .into_iter()
                .collect(),
        }
    }

    /// `workspace` was opened, and in it `project` when given: each goes first.
    pub fn open(&mut self, workspace: &WorkspaceId, project: Option<&ProjectId>) {
        let workspaces = first(self.workspaces(), workspace);
        let mut projects = self.projects_by_workspace();
        if let Some(project) = project {
            let theirs = first(self.projects_in(workspace), project);
            projects.insert(workspace.clone(), RecentProjects(theirs));
        }
        self.write(workspaces, projects);
    }

    /// `workspace` is gone, or is called `new` now: its place and its projects' follow it, or go.
    pub fn moved(&mut self, workspace: &WorkspaceId, new: Option<&WorkspaceId>) {
        let workspaces = self
            .workspaces()
            .into_iter()
            .filter_map(|w| match (&w == workspace, new) {
                (true, Some(new)) => Some(new.clone()),
                (true, None) => None,
                (false, _) => Some(w),
            })
            .collect();
        let mut projects = self.projects_by_workspace();
        if let Some(theirs) = projects.remove(workspace)
            && let Some(new) = new
        {
            projects.insert(new.clone(), theirs);
        }
        self.write(workspaces, projects);
    }

    /// Each workspace's projects opened, as lists, from what the file holds (a file from before ADR-013: its last).
    fn projects_by_workspace(&self) -> ByWorkspace<RecentProjects> {
        match &self.accessed {
            Some(accessed) => accessed.projects.clone().unwrap_or_default(),
            None => ByWorkspace(
                self.projects
                    .iter()
                    .flat_map(|last| &last.0)
                    .map(|(workspace, project)| {
                        (workspace.clone(), RecentProjects(vec![project.clone()]))
                    })
                    .collect(),
            ),
        }
    }

    /// The lists, and the last opened of each as an atm from before ADR-013 reads them.
    fn write(&mut self, workspaces: Vec<WorkspaceId>, projects: ByWorkspace<RecentProjects>) {
        self.workspace = workspaces.first().cloned();
        if self.workspace.is_none() {
            self.layout.forget("workspace");
        }
        self.projects = Some(ByWorkspace(
            projects
                .0
                .iter()
                .filter_map(|(w, recent)| recent.0.first().map(|p| (w.clone(), p.clone())))
                .collect(),
        ));
        self.accessed = Some(AccessLists {
            workspaces,
            projects: Some(projects),
        });
    }
}

#[cfg(test)]
mod tests;
