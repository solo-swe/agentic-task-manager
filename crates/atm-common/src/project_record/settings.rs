//! The project's own settings read and set by what they are: its ID and name, its repository and logo, its short
//! name with the earlier ones, the counters atm keeps (the next task's number, the archive's size), its labels and
//! the tasks it deleted. Each is absent when the task file doesn't have it, or has something else there; a setting
//! written keeps the others as they are.

use serde_json::Number;

use super::ProjectRecord;
use crate::Actor;
use crate::Instant;
use crate::ids::{Label, ProjectKey, ProjectUid, TaskId};
use crate::project_info::{Creation, Tombstone, Workflow, put};

/// How long a claim lasts without a renewal, in minutes (`meta.lease_minutes` sets a project's own): two hours
/// (T-439), as every atm command an agent runs renews its claims.
pub const DEFAULT_LEASE_MINUTES: f64 = 120.0;

/// The longest lease: a year.
pub const MAX_LEASE_MINUTES: f64 = 365.0 * 24.0 * 60.0;

impl ProjectRecord {
    /// What the dashboard and other projects know the project by (`meta.id`).
    #[must_use]
    pub fn project_id(&self) -> Option<&ProjectUid> {
        self.info().id.as_ref()
    }

    /// The project is known by `id` from now on.
    pub fn set_project_id(&mut self, id: ProjectUid) {
        let info = self.info_mut();
        put(&mut info.id, &mut info.layout, "id", id);
    }

    /// What people call the project (`meta.project`).
    #[must_use]
    pub fn project_name(&self) -> Option<&str> {
        self.info().project.as_deref()
    }

    /// Whether the project shows on the dashboard: unless it opted out (`meta.dashboard.listed` is false).
    #[must_use]
    pub fn on_dashboard(&self) -> bool {
        self.info().dashboard.as_ref().and_then(|d| d.listed) != Some(false)
    }

    /// What the project is, in a line or two (`meta.description`).
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.info().description.as_deref()
    }

    /// When the project's task data was made (`meta.created`), when the file says it to the second (an earlier atm
    /// wrote the time; atm writes the day, which says no time).
    #[must_use]
    pub fn created_at(&self) -> Option<Instant> {
        match self.info().created {
            Some(Creation::Time(at)) => Some(at),
            Some(Creation::Day(_)) | None => None,
        }
    }

    /// The repository's web address (`meta.repository`), when one is set.
    #[must_use]
    pub fn repository(&self) -> Option<&str> {
        self.info()
            .repository
            .as_deref()
            .filter(|address| !address.is_empty())
    }

    /// The repository's web address is `address`.
    pub fn set_repository(&mut self, address: &str) {
        let info = self.info_mut();
        put(
            &mut info.repository,
            &mut info.layout,
            "repository",
            address.to_string(),
        );
    }

    /// The image `meta.logo` names, relative to the project: the path is checked where it is read.
    #[must_use]
    pub fn logo(&self) -> Option<&str> {
        self.info().logo.as_deref()
    }

    /// The logo is the image at `path`, relative to the project.
    pub fn set_logo(&mut self, path: &str) {
        let info = self.info_mut();
        put(&mut info.logo, &mut info.layout, "logo", path.to_string());
    }

    /// The project names no logo any more. Whether it named one (or had something else there).
    pub fn unset_logo(&mut self) -> bool {
        self.info.as_mut().is_some_and(|info| info.remove("logo"))
    }

    /// The project's lease length in minutes: `meta.lease_minutes` when it is a positive number (or a text of one),
    /// at most a year (ATM-666, audit L9: `inf` or 1e300 made a lease's seconds overflow, and no claim ever ran
    /// out); [`DEFAULT_LEASE_MINUTES`] otherwise.
    #[must_use]
    pub fn lease_minutes(&self) -> f64 {
        let info = self.info();
        let minutes = match &info.lease_minutes {
            Some(given) => given.minutes(),
            None if info.layout().refused("lease_minutes").is_some() => None,
            None => Some(DEFAULT_LEASE_MINUTES),
        };
        minutes
            .filter(|m| m.is_finite() && *m > 0.0)
            .map_or(DEFAULT_LEASE_MINUTES, |m| m.min(MAX_LEASE_MINUTES))
    }

    /// The project's earlier short names, oldest first, whose keys still find their tasks (`meta.key_history`).
    pub fn key_history(&self) -> impl Iterator<Item = &str> {
        self.info().key_history.iter().flatten().map(String::as_str)
    }

    /// The project's short name is `key`, and `history` its earlier ones (none: the file keeps no list of them).
    pub fn set_key(&mut self, key: ProjectKey, history: &[String]) {
        let info = self.info_mut();
        put(&mut info.key, &mut info.layout, "key", key);
        if history.is_empty() {
            info.remove("key_history");
        } else {
            put(
                &mut info.key_history,
                &mut info.layout,
                "key_history",
                history.to_vec(),
            );
        }
    }

    /// The number the next new task gets (`meta.next_number`, a keys-format file's), as the file has it.
    #[must_use]
    pub fn next_number(&self) -> Option<u64> {
        self.info().next_number
    }

    /// The next new task gets the number `next`.
    pub fn set_next_number(&mut self, next: u64) {
        let info = self.info_mut();
        put(&mut info.next_number, &mut info.layout, "next_number", next);
    }

    /// The next new task's number is worked out from the tasks' alone (no `meta.next_number`): a view of a collection
    /// numbered apart from the record's own (ADR-020).
    pub fn clear_next_number(&mut self) {
        self.info_mut().remove("next_number");
    }

    /// It says no next ID (`meta.next_id`).
    pub fn clear_next_id(&mut self) {
        self.info_mut().remove("next_id");
    }

    /// It says no count of the archive's tasks (`meta.archived`).
    pub fn clear_archived_count(&mut self) {
        self.info_mut().remove("archived");
    }

    /// The number the next new task's ID gets (`meta.next_id`, a legacy file's), when it is a whole number.
    #[must_use]
    pub fn next_id(&self) -> Option<i64> {
        self.info().next_id
    }

    /// The next new task's ID gets the number `next`.
    pub fn set_next_id(&mut self, next: i64) {
        let info = self.info_mut();
        put(&mut info.next_id, &mut info.layout, "next_id", next);
    }

    /// The archive holds `count` tasks (`meta.archived`): the dashboard shows it without loading the archive
    /// (dashboard D-5.4).
    pub fn set_archived_count(&mut self, count: u64) {
        let info = self.info_mut();
        put(&mut info.archived, &mut info.layout, "archived", count);
    }

    /// On an archive's record: tasks were last moved into it at `at` (`meta.archived_at`).
    pub fn set_archived_at(&mut self, at: Instant) {
        let info = self.info_mut();
        put(&mut info.archived_at, &mut info.layout, "archived_at", at);
    }

    /// How many days a finished task stays before it is archived, as the project's file writes the number
    /// (`meta.archive.keep_days`).
    #[must_use]
    pub fn keep_days(&self) -> Option<&Number> {
        self.info()
            .archive
            .as_ref()
            .and_then(|a| a.keep_days.as_ref())
    }

    /// Whether the file still has phases (`meta.phases`), from before sprints.
    #[must_use]
    pub fn has_phases(&self) -> bool {
        self.info()
            .phases
            .as_ref()
            .is_some_and(|phases| !phases.is_empty())
    }

    /// Whether the project lists `label` among its labels (`meta.labels`).
    #[must_use]
    pub fn defines_label(&self, label: &Label) -> bool {
        self.info().labels().any(|e| e.id() == Some(label.as_str()))
    }

    /// The text `meta.labels` gives `label` (e.g. "Dashboard" for dashboard).
    #[must_use]
    pub fn label_text(&self, label: &Label) -> Option<&str> {
        self.info()
            .labels()
            .find(|e| e.id() == Some(label.as_str()))?
            .label()
    }

    /// `label` leaves the project's labels; a list left empty goes with it. A project that lists no labels gets no
    /// list for this.
    pub fn drop_label(&mut self, label: &Label) {
        let label = label.as_str();
        let Some(info) = self.info.as_mut() else {
            return;
        };
        let Some(entries) = info.labels.as_mut() else {
            return;
        };
        let before = entries.len();
        entries.retain(|e| e.id() != Some(label));
        if entries.is_empty() {
            info.remove("labels");
        } else if entries.len() < before {
            info.layout.forget("labels");
        }
    }

    /// The label `from` is `to` in the project's labels, a text or an entry's `id`. A project that lists no labels
    /// gets no list for this.
    pub fn rename_label(&mut self, from: &Label, to: &Label) {
        let (from, to) = (from.as_str(), to.as_str());
        let Some(info) = self.info.as_mut() else {
            return;
        };
        let Some(entries) = info.labels.as_mut() else {
            return;
        };
        let mut renamed = false;
        for entry in entries.iter_mut().filter(|e| e.id() == Some(from)) {
            entry.rename(to);
            renamed = true;
        }
        if renamed {
            info.layout.forget("labels");
        }
    }

    /// A task deleted for good leaves its tombstone (`meta.deleted`): its stored ID and its key, when (`at`) and by
    /// whom, so a reference to it can say what became of it.
    pub fn bury(&mut self, id: Option<&TaskId>, key: &str, at: Instant, by: &Actor) {
        let tombstone = Tombstone::new(id.map(TaskId::as_str), key, at, &by.to_string());
        let info = self.info_mut();
        let mut deleted = info.deleted.take().unwrap_or_default();
        deleted.push(tombstone);
        put(&mut info.deleted, &mut info.layout, "deleted", deleted);
    }

    /// The workflow as the project sets it (`meta.workflow`), without the defaults; none when none is set (or what is
    /// set isn't an object).
    #[must_use]
    pub fn own_workflow(&self) -> Option<&Workflow> {
        self.info().workflow.as_ref()
    }

    /// The workflow is `workflow`, as given.
    pub fn set_workflow(&mut self, workflow: Workflow) {
        let info = self.info_mut();
        put(&mut info.workflow, &mut info.layout, "workflow", workflow);
    }
}

#[cfg(test)]
mod tests;
