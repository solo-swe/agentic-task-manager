//! One workspace: its list of projects as its file has it, each project opened from its entry, its subscription, and
//! adding and removing projects.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use atm_common::{Error, Result};
use atm_db::registry::{DEFAULT_WORKSPACE, FileRegistry};
use atm_db::{OnChange, Subscription};
use serde_json::{Value, json};

use super::listing::SummaryRecord;
use super::{MAX_SERVED_BYTES, Member};
use crate::Project;
use crate::settings::get_logo;
use crate::snapshot::project_stamp;

/// One workspace: its list of projects, and each one's summary, computed again only when its task data or claims
/// changed, or the day did (the completions count by day), or a project its tasks depend on did (T-553).
pub struct Workspace {
    pub(super) registry: FileRegistry,
    /// Where the time comes from: the day its summaries are counted by
    pub(super) clock: Arc<dyn atm_common::Clock>,
    pub(super) summaries: Mutex<HashMap<String, SummaryRecord>>,
}

/// A project entry's folder.
#[must_use]
pub fn folder(entry: &Value) -> PathBuf {
    PathBuf::from(entry["path"].as_str().unwrap_or_default())
}

/// `[size, nanosecond mtime]` of a file, null if it doesn't exist.
#[must_use]
pub fn file_stamp(path: &Path) -> Value {
    let Ok(meta) = std::fs::metadata(path) else {
        return Value::Null;
    };
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    json!([meta.len(), mtime.to_string()])
}

/// Whether a project's task data (by its store stamp) is too large to read in to show.
#[must_use]
pub fn too_large(stamp: &Value) -> bool {
    stamp["tasks"][0]
        .as_u64()
        .is_some_and(|size| size > MAX_SERVED_BYTES)
}

impl Workspace {
    pub(super) fn new(registry: FileRegistry) -> Self {
        Self {
            registry,
            clock: Arc::new(atm_common::SystemClock),
            summaries: Mutex::new(HashMap::new()),
        }
    }

    /// Its ID.
    #[must_use]
    pub fn id(&self) -> &str {
        self.registry.id()
    }

    /// How it looks: its name, icon and color, those set (ATM-839).
    pub(super) fn look(&self) -> serde_json::Map<String, Value> {
        self.registry.look()
    }

    /// Where its project `id`'s logo is served, relative to the dashboard: `p/<id>/logo` in `default` (the v1
    /// address), `api/v2/workspaces/<w>/projects/<id>/logo` in another.
    #[must_use]
    pub fn logo_route(&self, id: &str) -> String {
        if self.id() == DEFAULT_WORKSPACE {
            format!("p/{id}/logo")
        } else {
            format!("api/v2/workspaces/{}/projects/{id}/logo", self.id())
        }
    }

    /// Its projects' entries as its file has them now (read without the lock, on every request).
    #[must_use]
    pub fn entries(&self) -> Vec<Value> {
        self.registry.entries()
    }

    /// Its projects as its file lists them, each with `missing` (no readable task file there now): `{id, name, path,
    /// missing, …}`. For the Workspaces screen (ATM-844), which lists any workspace's projects: read without the lock,
    /// never writing, and not opening it (no `recent.json`), unlike [`Self::listing`]'s readers.
    #[must_use]
    pub fn members(&self) -> Vec<Value> {
        self.entries()
            .into_iter()
            .map(|mut entry| {
                entry["missing"] = json!(atm_db::registry::is_missing(&entry));
                entry
            })
            .collect()
    }

    /// Its file's stamp: it changes when the list does.
    #[must_use]
    pub fn stamp(&self) -> Value {
        self.registry.stamp()
    }

    /// The entry of its project `id`.
    #[must_use]
    pub fn find(&self, id: &str) -> Option<Value> {
        self.entries()
            .into_iter()
            .find(|e| e.get("id").and_then(Value::as_str) == Some(id))
    }

    /// The project of `entry`.
    ///
    /// # Errors
    /// As [`Project::open`].
    pub fn project(entry: &Value) -> Result<Project> {
        Project::open(&folder(entry))
    }

    /// The project of `entry`, read tolerantly (to show it).
    ///
    /// # Errors
    /// As [`Project::open_tolerant`].
    pub fn project_tolerant(entry: &Value) -> Result<Project> {
        Project::open_tolerant(&folder(entry))
    }

    /// The project's store stamp (`{tasks, archive, claims, head, copies}`) and its reviews' (`reviews`, ATM-606: what
    /// waits on the user is in its summary), or none when it is missing or refused.
    #[must_use]
    pub fn data_stamp(entry: &Value) -> Option<Value> {
        let project = Self::project(entry).ok()?;
        let mut stamp = project_stamp(&project);
        if stamp["tasks"].is_null() {
            return None;
        }
        if let Some(map) = stamp.as_object_mut() {
            map.insert(
                "reviews".into(),
                crate::review_pages::reviews_stamp(&project),
            );
        }
        Some(stamp)
    }

    /// The file and content type of a project's logo (`meta.logo`, or one found), if it has one.
    #[must_use]
    pub fn logo(entry: &Value) -> Option<(PathBuf, &'static str)> {
        let project = Self::project_tolerant(entry).ok()?;
        let (found, _) = get_logo(&project).ok()?;
        found.map(|logo| (logo.file, logo.content_type))
    }

    /// Its project `id`, there and readable: where a request about one project starts.
    ///
    /// # Errors
    /// `NotFound`: "unknown project" when it has no such project, "not found" when the project's task data is missing
    /// or refused.
    pub fn member(&self, id: &str) -> Result<Member> {
        let entry = self
            .find(id)
            .ok_or_else(|| Error::NotFound("unknown project".into()))?;
        let stamp = Self::data_stamp(&entry).ok_or_else(|| Error::NotFound("not found".into()))?;
        Ok(Member { entry, stamp })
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
            if let Ok(project) = Self::project(&entry) {
                // Only what the page shows changing (ATM-767): a lease renewed alone tells nothing
                let shown = crate::shown::on_shown_change(folder(&entry), Arc::clone(&on_change));
                parts.push(project.store().subscribe(shown)?);
                // Its reviews too, when it has some (ATM-606: what waits on the user is in its summary); a project
                // without a reviews folder isn't given one
                let has_reviews = project
                    .root()
                    .is_some_and(|r| r.join(atm_common::TASK_DIR).join("reviews").is_dir());
                if has_reviews && let Ok(store) = crate::reviews::store(&project) {
                    parts.push(store.subscribe(Arc::clone(&on_change))?);
                }
            }
        }
        parts.push(self.registry.subscribe(on_change)?);
        Ok(Subscription::merged(parts))
    }

    /// `{projects: the entries, each with missing, damaged}`.
    ///
    /// # Errors
    /// The state folder's lock or the workspace's file.
    pub fn list_projects(&self) -> Result<Value> {
        self.registry.list_projects()
    }

    /// Add the project at `target` (a folder in it; `cwd` when none): `{result, project, damaged}`.
    ///
    /// # Errors
    /// Not a folder, no task file there, a project that opted out of the dashboard, the lock or the file.
    pub fn add_project(&self, target: Option<&str>, cwd: &Path) -> Result<Value> {
        self.registry.add_project(target, cwd)
    }

    /// Remove the project with the ID or path `target`: `{removed, damaged}`.
    ///
    /// # Errors
    /// No such project, the lock or the file.
    pub fn remove_project(&self, target: &str, cwd: &Path) -> Result<Value> {
        self.registry.remove_project(target, cwd)
    }

    /// Remove the projects whose task folder is gone: `{removed, damaged}`.
    ///
    /// # Errors
    /// The lock or the file.
    pub fn prune(&self) -> Result<Value> {
        self.registry.prune()
    }
}
