//! A project folder as a workspace lists it (ADR-003, ADR-013): the entry made from what the folder's project stores
//! of itself, the project registered in `default` when atm meets it, a folder added, a project removed, those whose
//! folder is gone pruned. The workspaces themselves are a [`WorkspaceStore`]'s; this module looks into the folders,
//! which the store never does.
//!
//! A linked git worktree registers its repository's main worktree.

use std::path::{Path, PathBuf};
use std::time::Duration;

use atm_common::sha1::sha1_hex;
use atm_common::workspace_record::{
    AddedProject, ListedProject, ProjectList, PrunedProjects, Registration, RemovedProject,
};
use atm_common::{
    Error, Instant, Order, PathText, ProjectEntry, ProjectId, ProjectRecord, Result, TASK_DIR,
    TASKS_FILE, WorkspaceId, WorkspaceListing, WorkspaceRecord,
};
use serde_json::Value;

use atm_common::project_config::STORE_DATABASE_KEY;

use crate::Store;
use crate::folder::ProjectFolder;
use crate::git::Git;
use crate::jsongit::files::read_json;
use crate::jsongit::lock::lock;
use crate::open::StoreKind;
use crate::sidedb::{DatabaseName, SidedbStore};
use crate::workspace_store::files::{
    LEGACY_REGISTRY_FILE, read_record, registry_file, write_record,
};
use crate::workspace_store::{WorkspaceChangeReport, WorkspaceStore};

/// Where the state folder notes the legacy registry it last took in: its size and modification time.
pub const LEGACY_ADOPTED_FILE: &str = "legacy-adopted.txt";

/// How long between `seen_at` updates, so the registry isn't rewritten on every command.
const SEEN_EVERY: Duration = Duration::from_hours(24);

/// The projects an older atm listed in the legacy folder after its content moved (T-501), added to the `default`
/// workspace of `home` when the legacy registry changed since it was last taken in. Only added, never removed, and
/// only those with a readable tasks.json there (a missing folder stays out). Skipped while the state folder's lock is
/// taken (the next read takes them in), so it never waits and never runs inside a locked change. The paths added.
///
/// # Errors
/// The `default` workspace's file can't be read or written.
pub fn adopt_legacy_projects(legacy: &Path, home: &Path) -> Result<Vec<String>> {
    let source = legacy.join(LEGACY_REGISTRY_FILE);
    let Ok(meta) = std::fs::metadata(&source) else {
        return Ok(Vec::new());
    };
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    let stamp = format!("{} {modified}\n", meta.len());
    let seen = home.join(LEGACY_ADOPTED_FILE);
    if std::fs::read_to_string(&seen).is_ok_and(|s| s == stamp) {
        return Ok(Vec::new());
    }
    let Ok(held) = lock(home, Some(0.0)) else {
        return Ok(Vec::new());
    };
    let theirs: WorkspaceListing = read_json(&source)
        .and_then(|listing| serde_json::from_value(listing).ok())
        .unwrap_or_default();
    let file = registry_file(home);
    let (mut registry, _) = read_record(&file)?;
    let mut added = Vec::new();
    for entry in theirs.projects() {
        let path = entry.path();
        if registry.position(path).is_some() {
            continue;
        }
        let folder = Path::new(path);
        if let Some(project) = stored_project(folder)
            && update_entry(&mut registry, folder, &project) == Registration::Added
        {
            added.push(path.to_string());
        }
    }
    if !added.is_empty() {
        write_record(&file, &registry)?;
    }
    atm_common::home::write_private_atomic(&seen, &stamp)
        .map_err(|e| Error::failed(format!("{}: {e}", seen.shown())))?;
    drop(held);
    Ok(added)
}

/// [`adopt_legacy_projects`] for the state folder `home` from `legacy`, the folder an older atm may still write to
/// (`legacy_folder_of`), when there is one. A failure leaves the `default` workspace as it was and is said on stderr
/// (the server's log, for the server); the next read tries again.
pub(crate) fn adopt_moved_away_projects(legacy: Option<&Path>, home: &Path) {
    let said = adopted_from(legacy.map(Path::to_path_buf), home);
    // Nothing at all when nothing is said
    eprint!("{}", said.map(|line| line + "\n").unwrap_or_default());
}

/// [`adopt_legacy_projects`] from `legacy`, when there is one: what to say when it fails, none otherwise.
fn adopted_from(legacy: Option<PathBuf>, home: &Path) -> Option<String> {
    let legacy = legacy?;
    let failed = adopt_legacy_projects(&legacy, home).err()?;
    Some(format!(
        "atm: couldn't add the projects an older atm listed in {}: {failed}",
        legacy.shown()
    ))
}

fn text(path: &Path) -> String {
    path.shown()
}

/// The ID for the project at `path`: `wanted` unless another project already has it or it isn't a valid ID; then one
/// made from the path, so two projects never shadow each other (F18).
fn unique_id(registry: &WorkspaceRecord, path: &str, wanted: &str) -> ProjectId {
    let taken = registry
        .projects()
        .iter()
        .filter(|e| e.path() != path)
        .any(|e| e.id().is_some_and(|id| id == wanted));
    let valid = ProjectId::parse(wanted);
    if let Ok(id) = &valid
        && !taken
    {
        return id.clone();
    }
    let suffix = &sha1_hex(path.as_bytes())[..7];
    let base = if valid.is_ok() && wanted.len() <= 56 {
        wanted
    } else {
        "p"
    };
    ProjectId::parse(&format!("{base}-{suffix}"))
        .expect("an ID of at most 56 characters and 8 more is one")
}

/// What the project at `path` stores of itself, or none without a readable tasks.json (one with a list of tasks).
fn stored_project(path: &Path) -> Option<ProjectRecord> {
    let Some(data) = read_json(&path.join(TASK_DIR).join(TASKS_FILE)) else {
        return stored_on_sidedb(path);
    };
    if !data.get("tasks").is_some_and(Value::is_array) {
        return None;
    }
    serde_json::from_value(data).ok()
}

/// The record of the project at `path` whose config keeps its tasks on sidedb (ATM-1082: so its workspaces list it,
/// and the service follows it); none for another store, or a database not created yet.
fn stored_on_sidedb(path: &Path) -> Option<ProjectRecord> {
    let config = crate::open::read_config(&path.join(TASK_DIR)).ok()?;
    if !matches!(StoreKind::of(&config), Ok(StoreKind::Sidedb)) {
        return None;
    }
    let repo = sidedb::GitRepository::open(&sidedb::RepositoryOptions::new(path)).ok()?;
    let name = DatabaseName::of(config.get(STORE_DATABASE_KEY));
    SidedbStore::of(repo, name, None).record().ok().cloned()
}

/// `meta.id`, else `p` and 7 hex characters of the path's SHA-1 (stable until `meta.id` is set).
fn project_id(project: &ProjectRecord, path: &str) -> String {
    match project.project_id() {
        Some(id) => id.to_string(),
        None => format!("p{}", &sha1_hex(path.as_bytes())[..7]),
    }
}

fn project_name(project: &ProjectRecord, path: &Path) -> String {
    project
        .project_name()
        .filter(|p| !p.is_empty())
        .map_or_else(
            || {
                path.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            },
            String::from,
        )
}

/// Whether a project entry's folder has no readable task file now (the listings' `missing`, what `prune` removes). The
/// registry judges folders only: a project at another scheme's address (ADR-013 §5) is that scheme's to open, so it is
/// never missing here; an entry with no address is.
#[must_use]
pub fn is_missing(entry: &ProjectEntry) -> bool {
    match entry.address() {
        Ok(address) => address
            .folder()
            .is_some_and(|folder| stored_project(&folder).is_none()),
        Err(_) => true,
    }
}

/// Whether the entry's `seen_at` is a day old (or unreadable): time to refresh it.
fn seen_long_ago(entry: &ProjectEntry) -> bool {
    entry.seen_at().is_none_or(|seen| {
        Instant::now()
            .duration_since(seen)
            .is_some_and(|age| age >= SEEN_EVERY)
    })
}

/// Add, refresh or (when the project opted out) remove the entry for `path`. Returns what happened.
fn update_entry(
    registry: &mut WorkspaceRecord,
    path: &Path,
    project: &ProjectRecord,
) -> Registration {
    let key = text(path);
    let at = registry.position(&key);
    if !project.on_dashboard() {
        if let Some(at) = at {
            registry.remove(at);
            return Registration::Removed;
        }
        return Registration::Unlisted;
    }
    let stamp = Instant::now();
    let id = unique_id(registry, &key, &project_id(project, &key));
    let name = project_name(project, path);
    let Some(entry) = at.and_then(|at| registry.project_mut(at)) else {
        registry.add(ProjectEntry::new(&id, &name, &key, stamp));
        return Registration::Added;
    };
    let changed = entry.id() != Some(&id) || entry.name() != Some(name.as_str());
    if !changed && !seen_long_ago(entry) {
        return Registration::Unchanged;
    }
    entry.refresh(&id, &name, stamp);
    Registration::Updated
}

/// The project in `folder`, by its main worktree, and what it stores of itself; none without a tasks.json.
fn registered_folder(folder: &ProjectFolder) -> Option<(PathBuf, ProjectRecord)> {
    let path = folder.main_worktree();
    let project = stored_project(&path).or_else(|| stored_project(folder.root()))?;
    Some((path, project))
}

fn damaged(report: &WorkspaceChangeReport) -> Option<String> {
    report.damaged.as_deref().map(PathText::shown)
}

/// List the project in `folder` in `store`'s `default` workspace (its main worktree). With `wait` false the store is
/// tried once and the project is skipped if another change is under way (a hook never waits). Returns what the
/// registry did, `busy` when skipped, or none when the project has no tasks.json.
///
/// # Errors
/// The store, when waiting.
pub fn register(
    store: &dyn WorkspaceStore,
    folder: &ProjectFolder,
    wait: bool,
) -> Result<Option<&'static str>> {
    let Some((path, project)) = registered_folder(folder) else {
        return Ok(None);
    };
    let default = WorkspaceId::default_workspace();
    let mut result = Registration::Unchanged;
    let mut change = |record: &mut WorkspaceRecord| {
        result = update_entry(record, &path, &project);
        Ok(!matches!(
            result,
            Registration::Unchanged | Registration::Unlisted
        ))
    };
    if wait {
        store.update(&default, &mut change)?;
    } else if store.try_update(&default, &mut change)?.is_none() {
        return Ok(Some("busy"));
    }
    Ok(Some(result.name()))
}

/// (id, listed) of the project in `folder` as `store`'s `default` workspace has it: the ID it gave the project
/// (`meta.id`, or another when that one is taken), and whether it is listed on the dashboard.
#[must_use]
pub fn registered_id(store: &dyn WorkspaceStore, folder: &ProjectFolder) -> (String, bool) {
    let path = folder.main_worktree();
    let project = stored_project(&path)
        .or_else(|| stored_project(folder.root()))
        .unwrap_or_default();
    let key = text(&path);
    let given = store
        .projects(&WorkspaceId::default_workspace(), Order::Display)
        .into_iter()
        .find(|e| e.path() == key)
        .and_then(|e| e.id().map(|id| id.as_str().to_string()));
    (
        given.unwrap_or_else(|| project_id(&project, &key)),
        project.on_dashboard(),
    )
}

/// A command's cheap path: one read of `default`, and registering (without waiting) only when the project isn't
/// listed yet or was last seen a day ago.
///
/// # Errors
/// The store, when it has to be written.
pub fn register_if_needed(
    store: &dyn WorkspaceStore,
    folder: &ProjectFolder,
) -> Result<Option<&'static str>> {
    let path = text(&folder.main_worktree());
    let entry = store
        .projects(&WorkspaceId::default_workspace(), Order::Display)
        .into_iter()
        .find(|e| e.path() == path);
    if entry.is_some_and(|e| !seen_long_ago(&e)) {
        return Ok(Some("unchanged"));
    }
    register(store, folder, false)
}

/// The main worktree folder of the project at `target` (a folder in it; here when none), and what it stores of
/// itself.
fn resolve_project(
    target: Option<&str>,
    cwd: &Path,
    git: &Git,
    home: Option<&Path>,
) -> Result<(PathBuf, ProjectRecord)> {
    let folder = match target.filter(|t| !t.is_empty()) {
        Some(t) => atm_common::pathtext::normalize(&cwd.join(expand_home_in(t, home))),
        None => cwd.to_path_buf(),
    };
    if !folder.is_dir() {
        return Err(Error::Invalid(format!(
            "{}: not a directory",
            target.unwrap_or_default()
        )));
    }
    let found = ProjectFolder::find(&folder, git)?;
    let path = found.main_worktree();
    let project = stored_project(&path)
        .or_else(|| stored_project(found.root()))
        .ok_or_else(|| {
            Error::failed(format!(
                "no tasks.json in {}. Run /atm-create-tasks there first.",
                path.join(TASK_DIR).shown()
            ))
        })?;
    Ok((path, project))
}

/// `~` and `~/…` in `home`; any other path, or without a home folder, as it is.
fn expand_home_in(path: &str, home: Option<&Path>) -> PathBuf {
    match (path.strip_prefix('~'), home) {
        (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with('/') => {
            home.join(rest.trim_start_matches('/'))
        }
        _ => PathBuf::from(path),
    }
}

/// `workspace`'s projects, each with whether it is missing (no readable tasks.json there now); a record that couldn't
/// be read is replaced first.
///
/// # Errors
/// No such workspace, the store.
pub fn list_projects(store: &dyn WorkspaceStore, workspace: &WorkspaceId) -> Result<ProjectList> {
    let updated = store.update(workspace, &mut |_| Ok(false))?;
    let projects = store
        .projects(workspace, Order::Display)
        .into_iter()
        .map(|entry| ListedProject {
            missing: is_missing(&entry),
            entry,
        })
        .collect();
    Ok(ProjectList {
        projects,
        damaged: damaged(&updated),
    })
}

/// Add the project at `target` (a folder in it; `cwd` when none; `~` the user's `home`) to `workspace`: what that did,
/// and its entry.
///
/// # Errors
/// Not a folder, no tasks.json there, a project that opted out of the dashboard, no such workspace, the store.
pub fn add_project(
    store: &dyn WorkspaceStore,
    workspace: &WorkspaceId,
    target: Option<&str>,
    cwd: &Path,
    git: &Git,
    home: Option<&Path>,
) -> Result<AddedProject> {
    let (path, stored) = resolve_project(target, cwd, git, home)?;
    if !stored.on_dashboard() {
        return Err(Error::failed(format!(
            "{} opts out of the dashboard (meta.dashboard.listed is false)",
            path.shown()
        )));
    }
    let mut result = Registration::Unchanged;
    let mut project = None;
    let updated = store.update(workspace, &mut |record| {
        result = update_entry(record, &path, &stored);
        project = record
            .position(&text(&path))
            .map(|at| record.projects()[at].clone());
        Ok(true)
    })?;
    Ok(AddedProject {
        result,
        project,
        damaged: damaged(&updated),
        set_up: None,
    })
}

/// Remove the project with the ID or path `target` (`~` the user's `home`) from `workspace`: its entry.
///
/// # Errors
/// No target, no such project or workspace, the store.
pub fn remove_project(
    store: &dyn WorkspaceStore,
    workspace: &WorkspaceId,
    target: &str,
    cwd: &Path,
    git: &Git,
    home: Option<&Path>,
) -> Result<RemovedProject> {
    if target.is_empty() {
        return Err(Error::Invalid(
            "remove needs a project ID or path (see `atm workspace projects`)".into(),
        ));
    }
    let mut candidates = vec![
        target.to_string(),
        text(&atm_common::pathtext::normalize(
            &cwd.join(expand_home_in(target, home)),
        )),
    ];
    let folder = cwd.join(target);
    if folder.is_dir()
        && let Ok(found) = ProjectFolder::find(&atm_common::home::absolute(&folder), git)
    {
        candidates.push(text(&found.main_worktree()));
    }
    let named = |value: &str| candidates.iter().any(|c| c == value);
    let mut removed = None;
    let updated = store.update(workspace, &mut |record| {
        let at = record
            .projects()
            .iter()
            .position(|e| e.id().is_some_and(|id| named(id.as_str())) || named(e.path()));
        removed = at.map(|at| record.remove(at));
        Ok(removed.is_some())
    })?;
    let removed = removed.ok_or_else(|| {
        Error::failed(format!(
            "no project {target} in the workspace {workspace} (see `atm workspace projects`)"
        ))
    })?;
    Ok(RemovedProject {
        removed,
        damaged: damaged(&updated),
    })
}

/// Remove `workspace`'s projects whose task folder is gone: their entries.
///
/// # Errors
/// No such workspace, the store.
pub fn prune(store: &dyn WorkspaceStore, workspace: &WorkspaceId) -> Result<PrunedProjects> {
    let mut gone = Vec::new();
    let updated = store.update(workspace, &mut |record| {
        gone = record.take(is_missing);
        Ok(!gone.is_empty())
    })?;
    Ok(PrunedProjects {
        removed: gone,
        damaged: damaged(&updated),
    })
}

#[cfg(test)]
mod tests;
