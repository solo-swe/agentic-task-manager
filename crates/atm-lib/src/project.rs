//! A project: its store, its version control and the actor working on it. The Python atm's `lib/project.py`.
//!
//! Opened from a folder in it (`Project::open`, ADR-003 §4): the project's settings file says which store and which
//! version control it uses, and atm-db's and atm-vcs's factories build them. Tests give it a store of their own
//! (`Project::with_store`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use atm_common::{Clock, Environment, Error, Result, SystemClock, SystemEnvironment};
use atm_db::working::ChangeData;
use atm_db::{ProjectSettings, Store};
use atm_vcs::Vcs;

use crate::maintenance::StoreMaintenance;

/// A review store a project was given, shared by everything that reads or writes its reviews (as file stores on one
/// folder share it).
pub type GivenReviews = Arc<std::sync::Mutex<dyn atm_review::ReviewStore + Send>>;

/// A project, as atm-lib works on it: everything goes through its store; changes are recorded as its actor's, at its
/// clock's time.
pub struct Project {
    store: Box<dyn Store>,
    actor: Option<String>,
    /// Where the time comes from (ATM-918): the system's, a fixed one in the unit tests
    clock: Arc<dyn Clock>,
    /// Where its environment variables come from (ATM-918): the process's, a fake in the unit tests
    environment: Arc<dyn Environment>,
    /// The version control it was given, over the one its settings name
    vcs: Option<Vcs>,
    /// The review store it was given, over the folder under its task folder
    reviews: Option<GivenReviews>,
    /// Where it was opened from, and what its settings say: none for a store given directly.
    opened: Option<(PathBuf, ProjectSettings)>,
}

impl Project {
    /// The project whose task data `store` holds, with no actor (reads need none), on the system's clock and in the
    /// process's environment.
    #[must_use]
    pub fn new(store: Box<dyn Store>) -> Self {
        Self {
            store,
            actor: None,
            clock: Arc::new(SystemClock),
            environment: Arc::new(SystemEnvironment),
            vcs: None,
            reviews: None,
            opened: None,
        }
    }

    /// The same project, on `clock`.
    #[must_use]
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    /// The same project, in `environment`.
    #[must_use]
    pub fn with_environment(mut self, environment: Arc<dyn Environment>) -> Self {
        self.environment = environment;
        self
    }

    /// Environment variable `name`, in its environment (none when unset or empty).
    #[must_use]
    pub fn var(&self, name: &str) -> Option<String> {
        self.environment.var(name)
    }

    /// atm's state folder, as its environment names it ([`atm_common::home::state_dir_in`]).
    #[must_use]
    pub fn state_dir(&self) -> PathBuf {
        atm_common::home::state_dir_in(&*self.environment)
    }

    /// Its clock.
    #[must_use]
    pub fn clock(&self) -> &Arc<dyn Clock> {
        &self.clock
    }

    /// The current time, by its clock: seconds since 1970.
    #[must_use]
    pub fn now(&self) -> i64 {
        self.clock.now()
    }

    /// The current time, by its clock, as atm writes it.
    #[must_use]
    pub fn now_iso(&self) -> String {
        self.clock.now_iso()
    }

    /// The project on `store`, without a folder: tests' way in, on the in-memory store.
    #[must_use]
    pub fn with_store(store: Box<dyn Store>) -> Self {
        Self::new(store)
    }

    /// The project at or above `cwd`, on the store its settings name. Nothing is read until its data is asked for.
    ///
    /// # Errors
    /// The task folder's checks, an unusable settings file, a store atm doesn't know.
    pub fn open(cwd: &Path) -> Result<Self> {
        Self::opened(atm_db::open(cwd, false)?)
    }

    /// The project at or above `cwd`, its task file read as far as it can be, saying what is wrong instead of refusing
    /// it (T-377): for showing it (the REST API, `atm task list --derived --tolerant`).
    ///
    /// # Errors
    /// As [`Project::open`].
    pub fn open_tolerant(cwd: &Path) -> Result<Self> {
        Self::opened(atm_db::open(cwd, true)?)
    }

    fn opened(opened: atm_db::ProjectStore) -> Result<Self> {
        // The version control is checked on open, so a project naming one atm doesn't know is refused at once
        atm_vcs::open(&opened.root, &opened.settings.vcs)?;
        // Another project's task, a dependency of one here, is looked up among the registered projects (ADR-007 §7)
        crate::foreign::install();
        Ok(Self {
            store: opened.store,
            actor: None,
            clock: Arc::new(SystemClock),
            environment: Arc::new(SystemEnvironment),
            vcs: None,
            reviews: None,
            opened: Some((opened.root, opened.settings)),
        })
    }

    /// The same project, worked on by `actor` (who changes are recorded as, DM-4.5).
    #[must_use]
    pub fn with_actor(mut self, actor: Option<String>) -> Self {
        self.actor = actor;
        self
    }

    /// Who works on it.
    #[must_use]
    pub fn actor(&self) -> Option<&str> {
        self.actor.as_deref()
    }

    /// Who works on it, as a review records them (ATM-681: the one place): "someone" when nobody is named.
    #[must_use]
    pub fn review_actor(&self) -> atm_review::Actor {
        atm_review::Actor(self.actor().unwrap_or("someone").to_string())
    }

    /// Its store.
    #[must_use]
    pub fn store(&self) -> &dyn Store {
        self.store.as_ref()
    }

    /// Its store, to change.
    pub fn store_mut(&mut self) -> &mut dyn Store {
        self.store.as_mut()
    }

    /// Change the task data under its lock, as the store's `change` does, and give back what `change` returned
    /// (ATM-681): nothing is written when it fails, and an error it deferred comes back after the writes, instead of
    /// its value.
    ///
    /// # Errors
    /// As the store's `change`: the lock, the files, `change`'s own error or the one it deferred.
    pub fn change<T>(&mut self, mut change: impl FnMut(&mut ChangeData) -> Result<T>) -> Result<T> {
        let mut out = None;
        self.store.change(&mut |work: &mut ChangeData| {
            out = Some(change(work)?);
            Ok(())
        })?;
        // The store runs a change once, so a store that returned without running it isn't one atm knows
        out.ok_or_else(|| {
            Error::failed("the task data wasn't changed: the store didn't run the change")
        })
    }

    /// The stored ID of the task a reference names (ADR-007 §5): in a keys-format file, a key, a key with an earlier
    /// prefix, an alias or a UUID becomes the task's UUID (archived tasks too); in a file from before task keys the
    /// reference is the ID, given back as it is (the command then says what it says of an unknown one).
    ///
    /// # Errors
    /// In a keys-format file, a reference that names no task (saying why), or several; task data that can't be read.
    pub fn resolve_task(&self, reference: &str) -> Result<String> {
        // `~ATM-538`, as atm printed a provisional key before ADR-009, is the key (ATM-594)
        let reference = atm_common::keys::without_draft_mark(reference);
        let document = self.store.document()?;
        if !atm_common::keys::keys_format(document) {
            return Ok(reference.to_string());
        }
        // Read where it is, never copied (ATM-708)
        let archive = self.store.list_archived()?;
        let found = atm_common::keys::resolve(document, &archive, reference)?;
        Ok(found
            .task
            .get("id")
            .and_then(serde_json::Value::as_str)
            .unwrap_or(reference)
            .to_string())
    }

    /// [`Project::resolve_task`], checked: the task is among the working tasks, as a command that changes it needs
    /// (ATM-682, audit C17: so `--dry-run` refuses what the real run would). Its stored ID.
    ///
    /// # Errors
    /// As [`Project::resolve_task`]; no such working task (saying when it is archived).
    pub fn working_task(&self, reference: &str) -> Result<String> {
        let id = self.resolve_task(reference)?;
        if self.store.get_task(&id)?.is_some() {
            return Ok(id);
        }
        let archived = self
            .store
            .list_archived()?
            .iter()
            .any(|t| t.get("id").and_then(serde_json::Value::as_str) == Some(id.as_str()));
        Err(crate::lookup::no_task(reference, archived))
    }

    /// A dependency or related task to store (ADR-007 §5, §7): a task of this project by [`Project::resolve_task`], or,
    /// when the key's prefix is another registered project's, that task as `<project id>:<UUID>`.
    ///
    /// # Errors
    /// No task of either; several projects with that key.
    pub fn resolve_dependency(&self, reference: &str) -> Result<String> {
        let reference = reference.trim();
        // Already another project's task (`<project id>:<UUID>`): kept when that task can be found (ADR-007 §8, the
        // way to name one whose key two projects share)
        if atm_common::rules::is_foreign_reference(reference) {
            return match crate::foreign::status(reference) {
                Some(_) => Ok(reference.to_string()),
                None => Err(atm_common::Error::NotFound(format!(
                    "no task {reference} among your registered projects"
                ))),
            };
        }
        match self.resolve_task(reference) {
            Ok(id) => Ok(id),
            Err(e) => {
                if !atm_common::keys::keys_format(self.store.document()?) {
                    return Err(e);
                }
                if atm_common::ids::valid_task_uuid(reference) {
                    // Another registered project's task by its UUID alone
                    return crate::foreign::find_uuid(reference, self.root()).ok_or(e);
                }
                match crate::foreign::resolve_in_other_project(reference, self.root())? {
                    Some(id) => Ok(id),
                    None => Err(e),
                }
            }
        }
    }

    /// [`Project::resolve_dependency`] for several.
    ///
    /// # Errors
    /// As [`Project::resolve_dependency`].
    pub fn resolve_dependencies(&self, references: &[String]) -> Result<Vec<String>> {
        references
            .iter()
            .map(|r| self.resolve_dependency(r))
            .collect()
    }

    /// [`Project::resolve_task`] for several.
    ///
    /// # Errors
    /// As [`Project::resolve_task`].
    pub fn resolve_tasks(&self, references: &[String]) -> Result<Vec<String>> {
        references.iter().map(|r| self.resolve_task(r)).collect()
    }

    /// How a task is named where atm keeps or hands on a reference to it (a review's tasks, `--json`, ATM-594): its key;
    /// its ID before task keys.
    #[must_use]
    pub fn task_key(&self, task: &atm_common::Task) -> String {
        let id = || {
            task.get("id")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        self.store
            .document()
            .ok()
            .and_then(|document| atm_common::keys::key_of(document, task))
            .unwrap_or_else(id)
    }

    /// How a task is shown to people: its key, plain from creation (ADR-009), in a keys-format file; its ID before task
    /// keys. The same as [`Project::task_key`] now that no key is provisional.
    #[must_use]
    pub fn task_label(&self, task: &atm_common::Task) -> String {
        self.task_key(task)
    }

    /// Its root folder, when it was opened from one.
    #[must_use]
    pub fn root(&self) -> Option<&Path> {
        self.opened.as_ref().map(|(root, _)| root.as_path())
    }

    /// What its settings file says (the defaults without one), when it was opened from a folder.
    #[must_use]
    pub fn settings(&self) -> Option<&ProjectSettings> {
        self.opened.as_ref().map(|(_, settings)| settings)
    }

    /// Its version control: the one it was given ([`Project::with_vcs`]), else as its settings name it when it was
    /// opened from a folder.
    #[must_use]
    pub fn vcs(&self) -> Option<Vcs> {
        if let Some(given) = &self.vcs {
            return Some(given.clone());
        }
        let (root, settings) = self.opened.as_ref()?;
        atm_vcs::open(root, &settings.vcs).ok().map(Vcs::from)
    }

    /// The same project on `vcs` (ATM-918): a unit test's fake version control.
    #[must_use]
    pub fn with_vcs(mut self, vcs: Vcs) -> Self {
        self.vcs = Some(vcs);
        self
    }

    /// The same project keeping its reviews in `reviews` (ATM-918), not its task folder: a unit test's store in memory.
    #[must_use]
    pub fn with_reviews(mut self, reviews: GivenReviews) -> Self {
        self.reviews = Some(reviews);
        self
    }

    /// The review store it was given ([`Project::with_reviews`]), if any.
    #[must_use]
    pub fn given_reviews(&self) -> Option<GivenReviews> {
        self.reviews.clone()
    }

    /// List it in the `default` workspace, which every project atm meets joins (refreshing its entry), and say the ID
    /// it has there (`meta.id`, or another when that one is taken) and whether it is listed (`meta.dashboard.listed`).
    ///
    /// # Errors
    /// A project given its store (no folder), the task folder's checks, the state folder's lock or file.
    pub fn join_default_workspace(&self) -> Result<(String, bool)> {
        let root = self.root().ok_or_else(|| {
            atm_common::Error::Invalid("a project without a folder joins no workspace".into())
        })?;
        let paths = atm_db::jsongit::paths::find_paths(root)?;
        atm_db::registry::register(&paths, true)?;
        Ok(atm_db::registry::registered_id(&paths))
    }

    /// The harness hook's cheap way into `default` (after every tool call): one read of the workspace's file, and
    /// joining it, without waiting for the lock, only when the project isn't in it yet or was last seen a day ago.
    /// Never fails: the hook must not disturb a tool call.
    pub fn join_default_workspace_if_needed(&self) {
        if let Some(root) = self.root()
            && let Ok(paths) = atm_db::jsongit::paths::find_paths(root)
        {
            let _ = atm_db::registry::register_if_needed(&paths);
        }
    }

    /// What only its store has (the JSON-in-git store's merge driver, migrations and file locations), or none for a
    /// store without such things.
    #[must_use]
    pub fn store_maintenance(&self) -> Option<StoreMaintenance> {
        let (root, settings) = self.opened.as_ref()?;
        (settings.store == atm_db::open::DEFAULT_STORE)
            .then(|| StoreMaintenance::at(root).with_clock(Arc::clone(&self.clock)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_given_its_store_has_no_folder_and_no_maintenance() {
        let store = atm_db::MemoryStore::new(vec![], vec![], &serde_json::Map::new()).unwrap();
        let project = Project::with_store(Box::new(store));
        assert!(project.root().is_none() && project.vcs().is_none());
        assert!(project.store_maintenance().is_none());
    }

    #[test]
    fn a_project_tells_the_time_by_its_clock() {
        let store = atm_db::MemoryStore::new(vec![], vec![], &serde_json::Map::new()).unwrap();
        let project = Project::with_store(Box::new(store)).with_clock(Arc::new(
            atm_common::FixedClock::at_iso("2026-05-01T08:00:00Z"),
        ));
        assert_eq!(project.now_iso(), "2026-05-01T08:00:00Z");
        assert_eq!(project.now(), project.clock().now());
    }

    #[test]
    fn a_project_works_through_the_version_control_it_was_given() {
        let mut git = atm_vcs::MockVersionControl::new();
        git.expect_head().return_const(Some("abc".to_owned()));
        let store = atm_db::MemoryStore::new(vec![], vec![], &serde_json::Map::new()).unwrap();
        let project = Project::with_store(Box::new(store)).with_vcs(Vcs::new(Arc::new(git)));
        assert_eq!(project.vcs().and_then(|v| v.head()).as_deref(), Some("abc"));
        // Without one given, a project with no folder has none
        let bare = atm_db::MemoryStore::new(vec![], vec![], &serde_json::Map::new()).unwrap();
        assert!(Project::with_store(Box::new(bare)).vcs().is_none());
    }

    #[test]
    fn a_project_reads_variables_from_its_environment() {
        let store = atm_db::MemoryStore::new(vec![], vec![], &serde_json::Map::new()).unwrap();
        let project = Project::with_store(Box::new(store)).with_environment(Arc::new(
            atm_common::FakeEnvironment::of(&[("ATM_SEED", "7")]),
        ));
        assert_eq!(project.var("ATM_SEED").as_deref(), Some("7"));
        assert_eq!(project.var("HOME"), None);
    }
}

/// A project opened from a folder, for real
#[cfg(test)]
mod integration_tests {
    use super::*;

    #[test]
    fn a_project_opened_from_its_folder_is_json_git_on_git() {
        let dir = std::env::temp_dir().join(format!("atm-lib-project-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(atm_common::TASK_DIR)).unwrap();
        let project = Project::open(&dir).unwrap();
        assert_eq!(project.settings(), Some(&ProjectSettings::default()));
        assert!(project.vcs().is_some() && project.store_maintenance().is_some());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
