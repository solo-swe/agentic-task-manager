//! What the user opened, most recently first (`recent.json` in atm's state folder, ADR-013): the workspaces, and in
//! each the projects, for [`crate::Order::LastAccessed`]. An [`AccessRecord`] owns what the file holds, so what atm
//! doesn't know is written back as it was; it keeps writing `workspace` and `projects` (the last opened of each), which
//! an atm from before ADR-013 reads.

use serde::{Serialize, Serializer};
use serde_json::{Map, Value, json};

use crate::{ProjectId, WorkspaceId};

const WORKSPACE: &str = "workspace";
const PROJECTS: &str = "projects";
const ACCESSED: &str = "accessed";
const WORKSPACES: &str = "workspaces";
/// How many workspaces, and projects per workspace, it remembers: older ones fall off the end.
const KEPT: usize = 100;

/// The workspaces and projects the user opened, most recently first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AccessRecord {
    fields: Map<String, Value>,
}

/// The IDs of a stored list, those that are IDs, in its order.
fn ids<T>(list: Option<&Value>, parse: fn(&str) -> crate::Result<T>) -> Vec<T> {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter_map(|id| parse(id).ok())
        .collect()
}

/// `list` with `id` first, once, at most [`KEPT`] long.
fn first(list: Vec<String>, id: &str) -> Vec<String> {
    let mut next = vec![id.to_string()];
    next.extend(list.into_iter().filter(|other| other != id));
    next.truncate(KEPT);
    next
}

impl AccessRecord {
    /// The record a stored value is: anything but an object holds nothing.
    #[must_use]
    pub fn from_value(value: Value) -> Self {
        match value {
            Value::Object(fields) => Self { fields },
            _ => Self::default(),
        }
    }

    fn accessed(&self) -> Option<&Map<String, Value>> {
        self.fields.get(ACCESSED).and_then(Value::as_object)
    }

    /// The workspaces opened, most recently first. A file from before ADR-013 gives the last one only.
    #[must_use]
    pub fn workspaces(&self) -> Vec<WorkspaceId> {
        match self.accessed() {
            Some(accessed) => ids(accessed.get(WORKSPACES), WorkspaceId::parse),
            None => self
                .fields
                .get(WORKSPACE)
                .and_then(Value::as_str)
                .and_then(|id| WorkspaceId::parse(id).ok())
                .into_iter()
                .collect(),
        }
    }

    /// The projects opened in `workspace`, most recently first. A file from before ADR-013 gives the last one only.
    #[must_use]
    pub fn projects_in(&self, workspace: &WorkspaceId) -> Vec<ProjectId> {
        match self.accessed() {
            Some(accessed) => ids(
                accessed
                    .get(PROJECTS)
                    .and_then(|p| p.get(workspace.as_str())),
                ProjectId::parse,
            ),
            None => self
                .fields
                .get(PROJECTS)
                .and_then(|p| p.get(workspace.as_str()))
                .and_then(Value::as_str)
                .and_then(|id| ProjectId::parse(id).ok())
                .into_iter()
                .collect(),
        }
    }

    /// `workspace` was opened, and in it `project` when given: each goes first.
    pub fn open(&mut self, workspace: &WorkspaceId, project: Option<&ProjectId>) {
        let workspaces: Vec<String> = self.workspaces().iter().map(ToString::to_string).collect();
        let workspaces = first(workspaces, workspace.as_str());
        let mut projects = self.projects_by_workspace();
        if let Some(project) = project {
            let theirs: Vec<String> = self
                .projects_in(workspace)
                .iter()
                .map(ToString::to_string)
                .collect();
            projects.insert(
                workspace.to_string(),
                json!(first(theirs, project.as_str())),
            );
        }
        self.write(&workspaces, &projects);
    }

    /// `workspace` is gone, or is called `new` now: its place and its projects' follow it, or go.
    pub fn moved(&mut self, workspace: &WorkspaceId, new: Option<&WorkspaceId>) {
        let workspaces: Vec<String> = self
            .workspaces()
            .iter()
            .filter_map(|w| match (w == workspace, new) {
                (true, Some(new)) => Some(new.to_string()),
                (true, None) => None,
                (false, _) => Some(w.to_string()),
            })
            .collect();
        let mut projects = self.projects_by_workspace();
        if let Some(theirs) = projects.shift_remove(workspace.as_str())
            && let Some(new) = new
        {
            projects.insert(new.to_string(), theirs);
        }
        self.write(&workspaces, &projects);
    }

    /// Each workspace's projects opened, as lists, from what the file holds (a file from before ADR-013: its last).
    fn projects_by_workspace(&self) -> Map<String, Value> {
        let workspaces = match self.accessed() {
            Some(accessed) => accessed.get(PROJECTS).and_then(Value::as_object).cloned(),
            None => self
                .fields
                .get(PROJECTS)
                .and_then(Value::as_object)
                .cloned(),
        };
        workspaces
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(id, _)| WorkspaceId::parse(&id).ok())
            .map(|id| {
                let theirs: Vec<String> = self
                    .projects_in(&id)
                    .iter()
                    .map(ToString::to_string)
                    .collect();
                (id.to_string(), json!(theirs))
            })
            .collect()
    }

    /// The lists, and the last opened of each as an atm from before ADR-013 reads them.
    fn write(&mut self, workspaces: &[String], projects: &Map<String, Value>) {
        match workspaces.first() {
            Some(last) => self.fields.insert(WORKSPACE.into(), json!(last)),
            None => self.fields.shift_remove(WORKSPACE),
        };
        let last: Map<String, Value> = projects
            .iter()
            .filter_map(|(w, list)| list.get(0).map(|p| (w.clone(), p.clone())))
            .collect();
        self.fields.insert(PROJECTS.into(), Value::Object(last));
        self.fields.insert(
            ACCESSED.into(),
            json!({WORKSPACES: workspaces, PROJECTS: projects}),
        );
    }
}

impl Serialize for AccessRecord {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.fields.serialize(serializer)
    }
}

#[cfg(test)]
mod tests;
