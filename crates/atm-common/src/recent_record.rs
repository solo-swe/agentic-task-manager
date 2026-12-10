//! What was opened last (`recent.json` in atm's state folder): the workspace, and in each workspace the project. A
//! [`RecentRecord`] owns what the file holds, so what atm doesn't know is written back as it was.

use serde::{Serialize, Serializer};
use serde_json::{Map, Value, json};

const WORKSPACE: &str = "workspace";
const PROJECTS: &str = "projects";

/// The workspace and the projects opened last.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RecentRecord {
    fields: Map<String, Value>,
}

impl RecentRecord {
    /// The record a stored value is: anything but an object holds nothing.
    #[must_use]
    pub fn from_value(value: Value) -> Self {
        match value {
            Value::Object(fields) => Self { fields },
            _ => Self::default(),
        }
    }

    /// The workspace opened last, by its ID.
    #[must_use]
    pub fn workspace(&self) -> Option<&str> {
        self.fields.get(WORKSPACE).and_then(Value::as_str)
    }

    /// The project opened last in workspace `id`, by its ID there.
    #[must_use]
    pub fn project_in(&self, id: &str) -> Option<&str> {
        self.fields
            .get(PROJECTS)
            .and_then(|p| p.get(id))
            .and_then(Value::as_str)
    }

    /// Workspace `id` was opened, and in it `project` when given.
    pub fn open(&mut self, id: &str, project: Option<&str>) {
        self.fields.insert(WORKSPACE.into(), json!(id));
        if let Some(project) = project {
            let projects = self
                .fields
                .entry(PROJECTS)
                .or_insert_with(|| Value::Object(Map::new()));
            if !projects.is_object() {
                *projects = Value::Object(Map::new());
            }
            projects[id] = json!(project);
        }
    }
}

impl Serialize for RecentRecord {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.fields.serialize(serializer)
    }
}

#[cfg(test)]
mod tests;
