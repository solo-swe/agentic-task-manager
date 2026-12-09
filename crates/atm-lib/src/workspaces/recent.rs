//! What was opened last (`recent.json` in the state folder): the workspace, and in each, the project.

use atm_common::Result;
use atm_db::registry::{DEFAULT_WORKSPACE, read_recent, write_recent};
use serde_json::{Map, Value, json};

use super::Workspaces;

impl Workspaces {
    /// The workspace opened last, if it is still there; else `default`.
    #[must_use]
    pub fn recent(&self) -> String {
        read_recent(&self.home)
            .get("workspace")
            .and_then(Value::as_str)
            .filter(|id| self.get(id).is_some())
            .unwrap_or(DEFAULT_WORKSPACE)
            .to_string()
    }

    /// Workspace `id` was opened (in the dashboard or the app): remember it, writing only when it wasn't already the
    /// last opened, so a poll doesn't rewrite the file.
    ///
    /// # Errors
    /// The state folder's lock or `recent.json`.
    pub fn opened(&self, id: &str) -> Result<()> {
        let recent = read_recent(&self.home);
        if recent.get("workspace").and_then(Value::as_str) == Some(id) {
            return Ok(());
        }
        self.set_recent(id, None)
    }

    /// The project opened last in workspace `id`, if any.
    #[must_use]
    pub fn recent_project(&self, id: &str) -> Option<String> {
        read_recent(&self.home)
            .get("projects")
            .and_then(|p| p.get(id))
            .and_then(Value::as_str)
            .map(String::from)
    }

    /// Remember that workspace `id` was opened (and in it, `project`).
    ///
    /// # Errors
    /// The state folder's lock or `recent.json`.
    pub fn set_recent(&self, id: &str, project: Option<&str>) -> Result<()> {
        let mut recent = read_recent(&self.home);
        recent.insert("workspace".into(), json!(id));
        if let Some(project) = project {
            let projects = recent
                .entry("projects")
                .or_insert_with(|| Value::Object(Map::new()));
            if !projects.is_object() {
                *projects = Value::Object(Map::new());
            }
            projects[id] = json!(project);
        }
        write_recent(&self.home, &recent)
    }
}

#[cfg(test)]
mod tests;
