//! The project's own settings read and set by what they are: its ID and name, its repository and logo, its short
//! name with the earlier ones, the counters atm keeps (the next task's number, the archive's size), its labels and
//! the tasks it deleted. Each is absent when the task file doesn't have it, and a setting written keeps the others
//! as they are.

use serde_json::{Map, Value, json};

use super::ProjectRecord;
use crate::Instant;
use crate::error::Result;
use crate::py::{py_str, truthy};
use crate::vocabulary::workflow_of;

/// How long a claim lasts without a renewal, in minutes (`meta.lease_minutes` sets a project's own): two hours
/// (T-439), as every atm command an agent runs renews its claims.
pub const DEFAULT_LEASE_MINUTES: f64 = 120.0;

/// The longest lease: a year.
pub const MAX_LEASE_MINUTES: f64 = 365.0 * 24.0 * 60.0;

/// A `meta.labels` entry's ID: the entry itself when it is a text, else its `id`.
fn label_id(entry: &Value) -> Option<&str> {
    entry
        .as_str()
        .or_else(|| entry.get("id").and_then(Value::as_str))
}

impl ProjectRecord {
    fn text_setting(&self, name: &str) -> Option<&str> {
        self.setting(name).and_then(Value::as_str)
    }

    fn set(&mut self, name: &str, value: Value) {
        self.meta_mut().insert(name.into(), value);
    }

    /// What the dashboard and other projects know the project by (`meta.id`).
    #[must_use]
    pub fn project_id(&self) -> Option<&str> {
        self.text_setting("id")
    }

    /// The project is known by `id` from now on.
    pub fn set_project_id(&mut self, id: &str) {
        self.set("id", json!(id));
    }

    /// What people call the project (`meta.project`).
    #[must_use]
    pub fn project_name(&self) -> Option<&str> {
        self.text_setting("project")
    }

    /// Whether the project shows on the dashboard: unless it opted out (`meta.dashboard.listed` is false).
    #[must_use]
    pub fn on_dashboard(&self) -> bool {
        self.setting("dashboard").and_then(|d| d.get("listed")) != Some(&Value::Bool(false))
    }

    /// What the project is, in a line or two (`meta.description`).
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.text_setting("description")
    }

    /// The day the project's task data was made (`meta.created`), as the file has it.
    #[must_use]
    pub fn created(&self) -> Option<&str> {
        self.text_setting("created")
    }

    /// The repository's web address (`meta.repository`), when one is set.
    #[must_use]
    pub fn repository(&self) -> Option<String> {
        self.setting("repository").filter(|r| truthy(r)).map(py_str)
    }

    /// The repository's web address is `address`.
    pub fn set_repository(&mut self, address: &str) {
        self.set("repository", json!(address));
    }

    /// What `meta.logo` says, whatever it is: the image's path is checked where it is read.
    #[must_use]
    pub fn logo(&self) -> Option<&Value> {
        self.setting("logo")
    }

    /// The logo is the image at `path`, relative to the project.
    pub fn set_logo(&mut self, path: &str) {
        self.set("logo", json!(path));
    }

    /// The project names no logo any more. Whether it named one.
    pub fn unset_logo(&mut self) -> bool {
        self.meta_mut().shift_remove("logo").is_some()
    }

    /// The project's lease length in minutes: `meta.lease_minutes` when it is a positive number (or a text of one),
    /// at most a year (ATM-666, audit L9: `inf` or 1e300 made a lease's seconds overflow, and no claim ever ran
    /// out); [`DEFAULT_LEASE_MINUTES`] otherwise.
    #[must_use]
    pub fn lease_minutes(&self) -> f64 {
        let minutes = match self.setting("lease_minutes") {
            None => Some(DEFAULT_LEASE_MINUTES),
            Some(Value::Number(n)) => n.as_f64(),
            Some(Value::String(s)) => s.trim().parse().ok(),
            Some(Value::Bool(b)) => Some(f64::from(u8::from(*b))),
            Some(_) => None,
        };
        minutes
            .filter(|m| m.is_finite() && *m > 0.0)
            .map_or(DEFAULT_LEASE_MINUTES, |m| m.min(MAX_LEASE_MINUTES))
    }

    /// The project's earlier short names, oldest first, whose keys still find their tasks (`meta.key_history`).
    pub fn key_history(&self) -> impl Iterator<Item = &str> {
        self.setting("key_history")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
    }

    /// The project's short name is `key`, and `history` its earlier ones (none: the file keeps no list of them).
    pub fn set_key(&mut self, key: &str, history: &[String]) {
        self.set("key", json!(key));
        if history.is_empty() {
            self.meta_mut().shift_remove("key_history");
        } else {
            self.set("key_history", json!(history));
        }
    }

    /// The number the next new task gets (`meta.next_number`, a keys-format file's), as the file has it.
    #[must_use]
    pub fn next_number(&self) -> Option<u64> {
        self.setting("next_number").and_then(Value::as_u64)
    }

    /// The next new task gets the number `next`.
    pub fn set_next_number(&mut self, next: u64) {
        self.set("next_number", json!(next));
    }

    /// The number the next new task's ID gets (`meta.next_id`, a legacy file's), when it is a whole number.
    #[must_use]
    pub fn next_id(&self) -> Option<i64> {
        match self.setting("next_id") {
            Some(Value::Number(n)) if n.is_i64() || n.is_u64() => n.as_i64(),
            _ => None,
        }
    }

    /// The next new task's ID gets the number `next`.
    pub fn set_next_id(&mut self, next: i128) {
        self.set("next_id", json!(next));
    }

    /// The archive holds `count` tasks (`meta.archived`): the dashboard shows it without loading the archive
    /// (dashboard D-5.4).
    pub fn set_archived_count(&mut self, count: usize) {
        self.set("archived", json!(count));
    }

    /// On an archive's record: tasks were last moved into it at `at` (`meta.archived_at`).
    pub fn set_archived_at(&mut self, at: Instant) {
        self.set("archived_at", json!(at));
    }

    /// How many days a finished task stays before it is archived, as the project's file says it
    /// (`meta.archive.keep_days`), whatever it says.
    #[must_use]
    pub fn stored_keep_days(&self) -> Option<&Value> {
        self.setting("archive").and_then(|a| a.get("keep_days"))
    }

    /// Whether the file still has phases (`meta.phases`), from before sprints.
    #[must_use]
    pub fn has_phases(&self) -> bool {
        self.setting("phases").is_some_and(truthy)
    }

    /// Whether the project lists `label` among its labels (`meta.labels`).
    #[must_use]
    pub fn defines_label(&self, label: &str) -> bool {
        self.setting("labels")
            .and_then(Value::as_array)
            .is_some_and(|list| list.iter().any(|e| label_id(e) == Some(label)))
    }

    /// The text `meta.labels` gives `label` (e.g. "Dashboard" for dashboard).
    #[must_use]
    pub fn label_text(&self, label: &str) -> Option<&str> {
        self.setting("labels")
            .and_then(Value::as_array)?
            .iter()
            .find(|e| label_id(e) == Some(label))?
            .get("label")
            .and_then(Value::as_str)
    }

    /// `label` leaves the project's labels; a list left empty goes with it. A project that lists no labels gets no
    /// list for this.
    pub fn drop_label(&mut self, label: &str) {
        if self.setting("labels").is_none() {
            return;
        }
        let meta = self.meta_mut();
        if let Some(entries) = meta.get_mut("labels").and_then(Value::as_array_mut) {
            entries.retain(|e| label_id(e) != Some(label));
            if entries.is_empty() {
                meta.shift_remove("labels");
            }
        }
    }

    /// The label `from` is `to` in the project's labels, a text or an entry's `id`. A project that lists no labels
    /// gets no list for this.
    pub fn rename_label(&mut self, from: &str, to: &str) {
        if self.setting("labels").is_none() {
            return;
        }
        let Some(entries) = self
            .meta_mut()
            .get_mut("labels")
            .and_then(Value::as_array_mut)
        else {
            return;
        };
        for entry in entries {
            if entry.as_str() == Some(from) {
                *entry = json!(to);
            } else if let Some(object) = entry.as_object_mut()
                && object.get("id").and_then(Value::as_str) == Some(from)
            {
                object.insert("id".into(), json!(to));
            }
        }
    }

    /// A task deleted for good leaves its tombstone (`meta.deleted`): its stored ID and its key, when (`at`) and by
    /// whom, so a reference to it can say what became of it.
    pub fn bury(&mut self, id: Option<&str>, key: &str, at: Instant, by: &str) {
        let tombstone = json!({"id": id, "key": key, "at": at, "by": by});
        let meta = self.meta_mut();
        match meta.get_mut("deleted").and_then(Value::as_array_mut) {
            Some(deleted) => deleted.push(tombstone),
            None => {
                meta.insert("deleted".into(), json!([tombstone]));
            }
        }
    }

    /// The project's workflow with its defaults, none when none is set.
    ///
    /// # Errors
    /// A workflow atm can't follow.
    pub fn workflow(&self) -> Result<Option<Map<String, Value>>> {
        match self.meta() {
            Some(meta) => workflow_of(meta),
            None => workflow_of(&Map::new()),
        }
    }

    /// The workflow as the file has it (`meta.workflow`), without the defaults: empty when none is set.
    #[must_use]
    pub fn stored_workflow(&self) -> Map<String, Value> {
        self.setting("workflow")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default()
    }

    /// The workflow is `workflow`, as given.
    pub fn set_workflow(&mut self, workflow: Map<String, Value>) {
        self.set("workflow", Value::Object(workflow));
    }
}

#[cfg(test)]
mod tests;
