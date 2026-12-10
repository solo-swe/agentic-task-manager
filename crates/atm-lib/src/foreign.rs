//! Other projects' tasks (ADR-007 §7): a dependency or related task in another project, stored as
//! `<project id>:<UUID>` ([`ForeignReference`]) and written by its key (`ATM-978`). Found among the projects the
//! workspaces of the atm a project runs in list ([`AtmRuntime::of_project`]), opened by their schemes, read only,
//! through the same store and its checks: only their status, name and key are used, and nothing in them is run or
//! followed further (docs/security-architecture.md).
//!
//! **One cache for the rules and the display** (docs/cross-project-freshness-design.md §5.1, option B), the runtime's
//! [`ForeignProjectCache`], shared by the threads of a long-lived process (`atm serve`, the app) and by every runtime on
//! the files of one state folder:
//! - **the registry** (which projects the workspaces list, at which addresses, in which workspaces), kept while the
//!   workspaces' stamps are unchanged;
//! - **each listed project** (its record, archive and vocabulary, as read), by its address, kept while its store's
//!   `stamp()` for its task data (`tasks`, `archive`) is unchanged. The project is opened (its scheme's checks, no task
//!   data read) and its stamp asked for on every use, so a change is seen on the next use.
//!
//! Both also expire after [`FRESH_FOR`], against coarse file timestamps (a write within their resolution that keeps
//! the size). A project that can't be opened (its folder gone) is unregistered on the next use; one removed from the
//! workspaces changes their stamps, so the registry is read again. The cache's lock is never held while reading a
//! project.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use atm_common::keys::{key_of, keys_format, project_key, resolve};
use atm_common::rules::ForeignDependency;
use atm_common::{
    Error, ForeignReference, Kind, ProjectAddress, ProjectRecord, Result, Revision, Task,
    Vocabulary,
};
use serde::Serialize;

use crate::AtmRuntime;
use crate::project::Project;

/// How long a cached project or registry stands without being read again, even when its stamp is unchanged.
pub const FRESH_FOR: Duration = Duration::from_secs(5);

/// A project the workspaces list: its address as listed, the address of the place it really is (two addresses of one
/// folder are one project), and where it is listed (each workspace that lists it).
struct ProjectRegistration {
    address: ProjectAddress,
    real: ProjectAddress,
    places: Vec<ProjectPlace>,
}

/// The projects the workspaces list, and what they were read for.
struct Registry {
    /// Each workspace's ID and its stamp
    stamp: Vec<(String, Option<Revision>)>,
    at: Instant,
    projects: Arc<Vec<ProjectRegistration>>,
}

/// A listed project's task data, as read.
struct Snapshot {
    meta_id: Option<String>,
    record: ProjectRecord,
    archive: Vec<Task>,
    vocabulary: Option<Vocabulary>,
    /// Changes each time the data read differs from what was cached ([`version`]).
    generation: u64,
}

impl Snapshot {
    fn key(&self) -> Option<&str> {
        project_key(&self.record)
    }

    fn same_data(&self, other: &Self) -> bool {
        self.record == other.record
            && self.archive == other.archive
            && self.vocabulary == other.vocabulary
    }
}

/// A cached project: its stamp when read, when it was read, what was read (none when its task data can't be read).
struct Entry {
    stamp: TaskDataStamp,
    at: Instant,
    snapshot: Option<Arc<Snapshot>>,
    reads: u64,
}

/// What a project's task data is now: its working tasks' and archive's revisions.
type TaskDataStamp = (Option<Revision>, Option<Revision>);

#[derive(Default)]
struct CacheState {
    registry: Option<Registry>,
    /// By the address the workspaces list them at.
    projects: HashMap<ProjectAddress, Entry>,
    /// Where a project ID was found last, to look there first.
    ids: HashMap<String, ProjectAddress>,
    /// The other projects' IDs each project's tasks name ([`named_by`]), by its address, with its stamp when worked out.
    named: HashMap<ProjectAddress, (TaskDataStamp, Vec<String>)>,
}

/// What an atm has read of the projects its workspaces list, to answer for other projects' tasks (see the module): the
/// registry, and each project's task data, each kept while its stamp is unchanged and it is fresh.
pub struct ForeignProjectCache {
    state: Mutex<CacheState>,
    fresh_for: Duration,
}

impl Default for ForeignProjectCache {
    /// One whose reads stand [`FRESH_FOR`].
    fn default() -> Self {
        Self::new(FRESH_FOR)
    }
}

impl ForeignProjectCache {
    /// One that reads a project or the registry again once what it read is `fresh_for` old, even unchanged.
    #[must_use]
    pub fn new(fresh_for: Duration) -> Self {
        Self {
            state: Mutex::default(),
            fresh_for,
        }
    }

    /// The cache of the runtimes on the files of the state folder `state_dir`: one per folder in a process, so every
    /// runtime a command builds for its projects shares what was read.
    pub(crate) fn of_state_folder(state_dir: &Path) -> Arc<Self> {
        type Caches = Mutex<HashMap<PathBuf, Arc<ForeignProjectCache>>>;
        static CACHES: OnceLock<Caches> = OnceLock::new();
        let mut caches = CACHES
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        Arc::clone(caches.entry(state_dir.to_path_buf()).or_default())
    }

    fn lock(&self) -> MutexGuard<'_, CacheState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The projects `runtime`'s workspaces list, every one once (a project in several workspaces is one), as they list
    /// them now.
    fn registry(&self, runtime: &AtmRuntime) -> Arc<Vec<ProjectRegistration>> {
        let workspaces = runtime.workspaces();
        let listed: Vec<_> = workspaces
            .ids()
            .iter()
            .filter_map(|id| workspaces.get(id))
            .collect();
        let stamp: Vec<(String, Option<Revision>)> = listed
            .iter()
            .map(|w| (w.id().to_string(), w.stamp()))
            .collect();
        if let Some(known) = &self.lock().registry
            && known.stamp == stamp
            && known.at.elapsed() < self.fresh_for
        {
            return Arc::clone(&known.projects);
        }
        let mut projects: Vec<ProjectRegistration> = Vec::new();
        for workspace in &listed {
            for entry in workspace.entries() {
                let Ok(address) = entry.address() else {
                    continue;
                };
                let real = same_place(address.clone());
                let place = ProjectPlace {
                    workspace: workspace.id().to_string(),
                    project: entry.id().map(String::from),
                };
                match projects.iter_mut().find(|p| p.real == real) {
                    Some(known) => known.places.push(place),
                    None => projects.push(ProjectRegistration {
                        address,
                        real,
                        places: vec![place],
                    }),
                }
            }
        }
        let projects = Arc::new(projects);
        let mut state = self.lock();
        // A project the workspaces don't list any more is forgotten
        let listed: HashSet<&ProjectAddress> = projects.iter().map(|p| &p.address).collect();
        state.projects.retain(|address, _| listed.contains(address));
        state.registry = Some(Registry {
            stamp,
            at: Instant::now(),
            projects: Arc::clone(&projects),
        });
        projects
    }

    /// The task data of the project listed at `address`: as cached while its stamp is unchanged and the entry fresh,
    /// else read again. None when the project can't be opened (its folder gone, refused) or its task data read.
    fn snapshot(&self, runtime: &AtmRuntime, address: &ProjectAddress) -> Option<Arc<Snapshot>> {
        let Ok(project) = runtime.open_project(address, true) else {
            self.lock().projects.remove(address);
            return None;
        };
        let stamp = data_stamp(&project);
        let (previous, reads) = match self.lock().projects.get(address) {
            Some(e) if e.stamp == stamp && e.at.elapsed() < self.fresh_for => {
                return e.snapshot.clone();
            }
            Some(e) => (e.snapshot.clone(), e.reads),
            None => (None, 0),
        };
        // Read without the lock; the stamp was taken first, so a change meanwhile is read again on the next use
        let snapshot = match (previous, read(&project)) {
            (Some(old), Some(new)) if old.same_data(&new) => Some(old),
            (_, new) => new.map(Arc::new),
        };
        self.lock().projects.insert(
            address.clone(),
            Entry {
                stamp,
                at: Instant::now(),
                snapshot: snapshot.clone(),
                reads: reads + 1,
            },
        );
        snapshot
    }

    /// Every listed project that can be read, but the one at `except` (the place it really is).
    fn registered(
        &self,
        runtime: &AtmRuntime,
        except: Option<&ProjectAddress>,
    ) -> Vec<ForeignProject> {
        self.registry(runtime)
            .iter()
            .filter(|p| except != Some(&p.real))
            .filter_map(|p| {
                Some(ForeignProject {
                    address: p.address.clone(),
                    places: p.places.clone(),
                    snapshot: self.snapshot(runtime, &p.address)?,
                })
            })
            .collect()
    }

    /// The listed project whose `meta.id` is `id`: where it was found last first, else each in turn.
    fn project_by_id(&self, runtime: &AtmRuntime, id: &str) -> Option<ForeignProject> {
        let projects = self.registry(runtime);
        let found = |p: &ProjectRegistration| {
            let snapshot = self.snapshot(runtime, &p.address)?;
            (snapshot.meta_id.as_deref() == Some(id)).then(|| ForeignProject {
                address: p.address.clone(),
                places: p.places.clone(),
                snapshot,
            })
        };
        let last = self.lock().ids.get(id).cloned();
        if let Some(last) = last
            && let Some(other) = projects.iter().find(|p| p.address == last).and_then(found)
        {
            return Some(other);
        }
        let other = projects.iter().find_map(found)?;
        self.lock()
            .ids
            .insert(id.to_string(), other.address.clone());
        Some(other)
    }

    /// The listed projects whose key is `key`, in any case, but the one at `except`.
    fn with_key(
        &self,
        runtime: &AtmRuntime,
        key: &str,
        except: Option<&ProjectAddress>,
    ) -> Vec<ForeignProject> {
        self.registered(runtime, except)
            .into_iter()
            .filter(|o| {
                o.snapshot
                    .key()
                    .is_some_and(|k| k.eq_ignore_ascii_case(key))
            })
            .collect()
    }
}

/// What a project's task data is now, by its store's stamp.
fn data_stamp(project: &Project) -> TaskDataStamp {
    project.store().stamp().task_data()
}

fn read(project: &Project) -> Option<Snapshot> {
    static GENERATION: AtomicU64 = AtomicU64::new(0);
    let store = project.store();
    let record = store.record().ok()?.clone();
    let meta_id = record.project_id().map(String::from);
    Some(Snapshot {
        meta_id,
        archive: store
            .list_archived()
            .map(|a| a.into_iter().cloned().collect())
            .unwrap_or_default(),
        vocabulary: store.vocabulary().ok().cloned(),
        record,
        generation: GENERATION.fetch_add(1, Ordering::Relaxed),
    })
}

/// A listed project, read.
struct ForeignProject {
    address: ProjectAddress,
    places: Vec<ProjectPlace>,
    snapshot: Arc<Snapshot>,
}

/// `project`'s address as the place it really is, as the registry compares them; none for a store given directly.
fn own_place(project: &Project) -> Option<ProjectAddress> {
    project.address().map(same_place)
}

/// The other project that `name` names among those [`other_projects`] lists: its key in any case, or its `meta.id`
/// (ATM-772: `atm inbox add --project`), opened to be changed. Only the user's registered projects, as ADR-007 §7 finds
/// another project's task.
///
/// # Errors
/// `NotFound` for none, naming the registered ones; `Invalid` when its key names several (name one by its ID); as
/// [`AtmRuntime::open_project`] for the one found.
pub fn registered_project(project: &Project, name: &str) -> Result<Project> {
    let name = name.trim();
    let others = listed_others(project);
    let found: Vec<&OtherProject> = others
        .iter()
        .filter(|o| {
            o.key
                .as_deref()
                .is_some_and(|k| k.eq_ignore_ascii_case(name))
                || o.id.as_deref() == Some(name)
        })
        .collect();
    match found.as_slice() {
        [one] => AtmRuntime::of_project(project).open_project(&one.address, false),
        [] => {
            let mut names: Vec<&str> = others
                .iter()
                .filter_map(|o| o.key.as_deref().or(o.id.as_deref()))
                .filter(|n| !n.is_empty())
                .collect();
            names.sort_unstable();
            Err(Error::NotFound(format!(
                "no registered project {name:?}{}",
                if names.is_empty() {
                    " (no other project is registered: atm workspace add-project registers one)"
                        .to_string()
                } else {
                    format!(" (registered: {})", names.join(", "))
                }
            )))
        }
        several => Err(Error::Invalid(format!(
            "{name:?} is the key of {} registered projects: name one by its ID ({})",
            several.len(),
            several
                .iter()
                .filter_map(|o| o.id.as_deref())
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}

/// Every project the workspaces of the atm `project` runs in list ([`AtmRuntime::of_project`]), each once (a project
/// in several workspaces is one), but itself, opened by its scheme as far as it can be; one that can't be opened is
/// left out, as is one whose task data can't be read (ATM-810: the questions other projects' inboxes ask about what
/// this one left there).
#[must_use]
pub fn other_projects(project: &Project) -> Vec<Project> {
    listed_others(project)
        .into_iter()
        .map(|o| o.project)
        .collect()
}

/// Another project as [`other_projects`] finds it: where, its key and ID, and the project.
struct OtherProject {
    address: ProjectAddress,
    key: Option<String>,
    id: Option<String>,
    project: Project,
}

fn listed_others(project: &Project) -> Vec<OtherProject> {
    let runtime = AtmRuntime::of_project(project);
    let workspaces = runtime.workspaces();
    let mut seen: Vec<ProjectAddress> = own_place(project).into_iter().collect();
    let mut others = Vec::new();
    for workspace in workspaces.ids().iter().filter_map(|id| workspaces.get(id)) {
        for entry in workspace.entries() {
            let Ok(address) = entry.address() else {
                continue;
            };
            let place = same_place(address.clone());
            if seen.contains(&place) {
                continue;
            }
            seen.push(place);
            let Ok(other) = runtime.open_project(&address, true) else {
                continue;
            };
            let Ok(record) = other.store().record() else {
                continue;
            };
            let key = project_key(record).map(String::from);
            let id = record.project_id().map(String::from);
            others.push(OtherProject {
                address,
                key,
                id,
                project: other,
            });
        }
    }
    others
}

fn real(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// `address`, a folder's as the folder it really is: two addresses of one place are one.
fn same_place(address: ProjectAddress) -> ProjectAddress {
    match address.folder() {
        Some(folder) => ProjectAddress::of_folder(&real(&folder)),
        None => address,
    }
}

/// What another project's task is, for the rules ([`atm_common::rules::unfinished_dependencies`]): whether a dependency
/// on it is met (its status's kind, or archived) and its status; None when it can't be found. As its project is now
/// (see the module's cache), among those `runtime`'s workspaces list (a project's: [`AtmRuntime::of_project`]).
#[must_use]
pub fn status(runtime: &AtmRuntime, reference: &ForeignReference) -> Option<ForeignDependency> {
    let other = runtime
        .foreign_cache()
        .project_by_id(runtime, reference.project())?;
    let snapshot = &other.snapshot;
    let found = resolve(&snapshot.record, &snapshot.archive, reference.task()).ok()?;
    let status = found.task.status().map(String::from);
    // The one rule (ATM-667, `rules::dependency_met`), on that project's tasks: an archived task is finished, done
    // unless skipped; a skipped one is met only as a done task's duplicate
    let kind_of = |task: &Task, archived: bool| {
        let kind = snapshot.vocabulary.as_ref().and_then(|v| task.kind(v));
        match (archived, kind) {
            (true, Some(Kind::Skipped)) | (false, _) => kind,
            (true, _) => Some(Kind::Done),
        }
    };
    let duplicate_done = |id: &str| {
        resolve(&snapshot.record, &snapshot.archive, id)
            .is_ok_and(|d| kind_of(d.task, d.archived) == Some(Kind::Done))
    };
    let met = atm_common::rules::dependency_met(
        kind_of(found.task, found.archived),
        found.task,
        &duplicate_done,
    );
    Some(ForeignDependency { met, status })
}

/// How another project's task reads: its key (`~` while provisional); its UUID's first 8 characters when another
/// listed project uses the same key too, as the key would be ambiguous (ADR-007 §8); None when it can't be found. Among
/// the projects `runtime`'s workspaces list.
#[must_use]
pub fn label(runtime: &AtmRuntime, reference: &ForeignReference) -> Option<String> {
    let cache = runtime.foreign_cache();
    let other = cache.project_by_id(runtime, reference.project())?;
    let snapshot = &other.snapshot;
    let task = resolve(&snapshot.record, &snapshot.archive, reference.task())
        .ok()?
        .task;
    let key = key_of(&snapshot.record, task)?;
    let prefix = snapshot.key()?;
    if cache.with_key(runtime, prefix, None).len() > 1 {
        let uuid = task.id().unwrap_or_default();
        return Some(uuid.chars().take(8).collect());
    }
    Some(key)
}

/// The project IDs the working tasks of `project` depend on (`<project id>:<UUID>` in `dependencies`), each once: what
/// its rules read of other projects.
#[must_use]
pub fn referenced(project: &Project) -> Vec<String> {
    let mut ids: Vec<String> = project
        .store()
        .list_tasks()
        .unwrap_or_default()
        .into_iter()
        .flat_map(Task::dependencies)
        .filter_map(ForeignReference::parse)
        .map(|r| r.project().to_string())
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

/// The other projects' IDs a project's tasks name, the archive's too, in `dependencies`, `related` and
/// `duplicate_of`, each once: everything its task views show of other projects (`derived.foreign`, `ready`). Worked
/// out on a read of the project and remembered, in the cache of the atm it runs in, while its task data's stamp is
/// unchanged, so asking costs a stamp (docs/cross-project-freshness-design.md §5.3 D: a new reference changes the
/// stamp, so it is never missed).
#[must_use]
pub fn named_by(project: &Project) -> Vec<String> {
    let runtime = AtmRuntime::of_project(project);
    let cache = runtime.foreign_cache();
    let address = project.address();
    let stamp = data_stamp(project);
    if let Some(address) = &address
        && let Some((known, ids)) = cache.lock().named.get(address)
        && *known == stamp
    {
        return ids.clone();
    }
    // Read without the lock; the stamp was taken first, so a change meanwhile is worked out again on the next ask
    let store = project.store();
    let tasks: Vec<Task> = store
        .list_tasks()
        .unwrap_or_default()
        .into_iter()
        .cloned()
        .chain(
            store
                .list_archived()
                .unwrap_or_default()
                .into_iter()
                .cloned(),
        )
        .collect();
    let mut ids: Vec<String> = tasks
        .iter()
        .flat_map(|t| t.dependencies().chain(t.related()).chain(t.duplicate_of()))
        .filter_map(ForeignReference::parse)
        .map(|r| r.project().to_string())
        .collect();
    ids.sort();
    ids.dedup();
    if let Some(address) = address {
        cache.lock().named.insert(address, (stamp, ids.clone()));
    }
    ids
}

/// What some other projects' task data is now: per project, in the order asked, the generation of its data as read,
/// none for one that can't be found. It changes when one's data does. Served as a list, for an `ETag`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ProjectVersions(pub Vec<Option<u64>>);

/// [`version`] of the projects `project`'s tasks name ([`named_by`]): it changes when their task data does, for the
/// `ETag`s of what shows them (the tasks route, the workspace's list).
#[must_use]
pub fn named_version(project: &Project) -> ProjectVersions {
    version(&AtmRuntime::of_project(project), &named_by(project))
}

/// What the projects with these IDs, among those `runtime`'s workspaces list, are now: for a cache of what was worked
/// out from them (a project's summary).
#[must_use]
pub fn version(runtime: &AtmRuntime, ids: &[String]) -> ProjectVersions {
    let cache = runtime.foreign_cache();
    ProjectVersions(
        ids.iter()
            .map(|id| {
                cache
                    .project_by_id(runtime, id)
                    .map(|o| o.snapshot.generation)
            })
            .collect(),
    )
}

/// Where a project is registered: a workspace, and the project's ID in it (a dashboard address names a project by
/// these; none when the workspace's file gives it none).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectPlace {
    /// The workspace's ID.
    pub workspace: String,
    /// The project's ID in it.
    pub project: Option<String>,
}

/// A registered project, as a view of one of its tasks shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForeignRegistration {
    /// The project's name, as its settings give it.
    pub name: Option<String>,
    /// Where it is registered.
    pub places: Vec<ProjectPlace>,
}

/// What a view shows of another project's task, found: only these are read from the other project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForeignTaskFacts {
    /// Its name ("" when it has none).
    pub name: String,
    /// Its status there.
    pub status: Option<String>,
    /// Whether it is in that project's archive.
    pub archived: bool,
    /// Its status's kind there; done when archived.
    pub kind: Option<Kind>,
    /// Its key, in a project with task keys, and whether another registered project uses the same key prefix
    /// (ADR-007 §8: the key alone would be ambiguous).
    pub key: Option<(String, bool)>,
}

/// What became of looking another project's task up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForeignTaskState {
    /// No registered project has that ID, or it can't be opened (served as `reason: unregistered`).
    Unregistered,
    /// The project is registered but has no such task (served as `reason: missing`).
    Missing(ForeignRegistration),
    /// Found.
    Found(ForeignRegistration, ForeignTaskFacts),
}

/// Another project's task as a task's view shows it (ADR-007 §7), named `<project id>:<UUID>`. Served as
/// `{project, project_name?, places?, found, reason?}` and, found, its facts: `name`, `status`, `archived`, then
/// `kind`, `key` and `ambiguous` when it has them; the project's name and places only when it is registered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForeignTask {
    /// The project ID the reference names.
    pub project: String,
    /// What was found.
    pub state: ForeignTaskState,
}

impl ForeignTask {
    /// Its facts, when it was found.
    #[must_use]
    pub fn found(&self) -> Option<(&ForeignRegistration, &ForeignTaskFacts)> {
        match &self.state {
            ForeignTaskState::Found(registration, facts) => Some((registration, facts)),
            _ => None,
        }
    }
}

impl Serialize for ForeignTask {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("project", &self.project)?;
        let (registration, facts, reason) = match &self.state {
            ForeignTaskState::Unregistered => (None, None, Some("unregistered")),
            ForeignTaskState::Missing(r) => (Some(r), None, Some("missing")),
            ForeignTaskState::Found(r, f) => (Some(r), Some(f), None),
        };
        if let Some(registration) = registration {
            map.serialize_entry("project_name", &registration.name)?;
            map.serialize_entry("places", &registration.places)?;
        }
        map.serialize_entry("found", &facts.is_some())?;
        if let Some(reason) = reason {
            map.serialize_entry("reason", reason)?;
        }
        if let Some(facts) = facts {
            map.serialize_entry("name", &facts.name)?;
            map.serialize_entry("status", &facts.status)?;
            map.serialize_entry("archived", &facts.archived)?;
            if let Some(kind) = facts.kind {
                map.serialize_entry("kind", &kind)?;
            }
            if let Some((key, ambiguous)) = &facts.key {
                map.serialize_entry("key", key)?;
                map.serialize_entry("ambiguous", ambiguous)?;
            }
        }
        map.end()
    }
}

/// The other projects' tasks a task names, by reference, in the order it names them: served as an object, by
/// reference (`<project id>:<UUID>`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ForeignTasks(Vec<(ForeignReference, ForeignTask)>);

impl ForeignTasks {
    /// Add the task `reference` names; a reference given again keeps its place and first answer.
    pub fn insert(&mut self, reference: ForeignReference, task: ForeignTask) {
        if self.get(&reference).is_none() {
            self.0.push((reference, task));
        }
    }

    /// The task `reference` names.
    #[must_use]
    pub fn get(&self, reference: &ForeignReference) -> Option<&ForeignTask> {
        self.0.iter().find(|(r, _)| r == reference).map(|(_, t)| t)
    }

    /// Whether it names none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Serialize for ForeignTasks {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(r, t)| (r.to_string(), t)))
    }
}

/// Other projects' tasks as a task's view shows them (ADR-007 §7), looked up once each for one read of a project: the
/// listed projects are checked once, and each reference looked up once.
pub struct Lookup {
    runtime: AtmRuntime,
    projects: Option<Vec<ForeignProject>>,
    seen: HashMap<ForeignReference, ForeignTask>,
}

impl Lookup {
    /// The lookups of `project`'s views: among the projects the workspaces of the atm it runs in list.
    #[must_use]
    pub fn of(project: &Project) -> Self {
        Self {
            runtime: AtmRuntime::of_project(project),
            projects: None,
            seen: HashMap::new(),
        }
    }

    /// What the dashboard shows of the task `reference` names.
    pub fn view(&mut self, reference: &ForeignReference) -> ForeignTask {
        if let Some(known) = self.seen.get(reference) {
            return known.clone();
        }
        let runtime = &self.runtime;
        let projects = self
            .projects
            .get_or_insert_with(|| runtime.foreign_cache().registered(runtime, None));
        let answer = look_up(projects, reference);
        self.seen.insert(reference.clone(), answer.clone());
        answer
    }
}

/// [`Lookup::view`], among the listed `projects`.
fn look_up(projects: &[ForeignProject], reference: &ForeignReference) -> ForeignTask {
    let answer = |state| ForeignTask {
        project: reference.project().to_string(),
        state,
    };
    let Some(other) = projects
        .iter()
        .find(|o| o.snapshot.meta_id.as_deref() == Some(reference.project()))
    else {
        return answer(ForeignTaskState::Unregistered);
    };
    let snapshot = &other.snapshot;
    let record = &snapshot.record;
    let registration = ForeignRegistration {
        name: record.project_name().map(String::from),
        places: other.places.clone(),
    };
    let Ok(found) = resolve(record, &snapshot.archive, reference.task()) else {
        return answer(ForeignTaskState::Missing(registration));
    };
    let task = found.task;
    let kind = if found.archived {
        Some(Kind::Done)
    } else {
        snapshot.vocabulary.as_ref().and_then(|v| task.kind(v))
    };
    let key = key_of(record, task).map(|key| {
        let prefix = snapshot.key().unwrap_or_default();
        let sharing = projects
            .iter()
            .filter(|o| {
                o.snapshot
                    .key()
                    .is_some_and(|k| k.eq_ignore_ascii_case(prefix))
            })
            .count();
        (key, sharing > 1)
    });
    answer(ForeignTaskState::Found(
        registration,
        ForeignTaskFacts {
            name: task.name().unwrap_or_default().to_string(),
            status: task.status().map(String::from),
            archived: found.archived,
            kind,
            key,
        },
    ))
}

/// Another listed project's task by its UUID alone, never `project`'s own.
#[must_use]
pub fn find_uuid(project: &Project, uuid: &str) -> Option<ForeignReference> {
    let runtime = AtmRuntime::of_project(project);
    runtime
        .foreign_cache()
        .registered(&runtime, own_place(project).as_ref())
        .into_iter()
        .find_map(|other| {
            let snapshot = &other.snapshot;
            resolve(&snapshot.record, &snapshot.archive, uuid).ok()?;
            ForeignReference::of(snapshot.meta_id.as_deref()?, uuid)
        })
}

/// A key of another listed project's task (`ATM-978` from `LFB`), never `project`'s own. None when the key's prefix is
/// no other project's.
///
/// # Errors
/// Several projects with that key (rename one: ADR-007 §8); the task not in that project; a project without an ID.
pub fn resolve_in_other_project(
    project: &Project,
    reference: &str,
) -> Result<Option<ForeignReference>> {
    let Some((prefix, _)) = reference.trim().rsplit_once('-') else {
        return Ok(None);
    };
    let runtime = AtmRuntime::of_project(project);
    let projects = runtime
        .foreign_cache()
        .with_key(&runtime, prefix, own_place(project).as_ref());
    let other = match projects.as_slice() {
        [] => return Ok(None),
        [one] => one,
        many => {
            return Err(Error::failed(format!(
                "{} projects use the key {prefix}: rename one with atm project key set, or give the task's UUID",
                many.len()
            )));
        }
    };
    let snapshot = &other.snapshot;
    if !keys_format(&snapshot.record) {
        return Ok(None);
    }
    let found = resolve(&snapshot.record, &snapshot.archive, reference)?;
    let id = snapshot.meta_id.as_deref().ok_or_else(|| {
        Error::failed(format!(
            "the project with the key {prefix} has no meta.id (atm db init gives it one)"
        ))
    })?;
    let uuid = found.task.id().unwrap_or_default();
    ForeignReference::of(id, uuid).map(Some).ok_or_else(|| {
        Error::failed(format!(
            "the task {reference} of the project {id} has no UUID (atm db migrate gives it one)"
        ))
    })
}

#[cfg(test)]
mod tests;
