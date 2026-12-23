//! A project in a folder as a workspace lists it (ADR-003, ADR-013): the entry made from what the project says of
//! itself (its record, as its store gives it), the project registered in `default` when atm meets it, a folder added, a
//! project removed, those missing pruned. The workspaces themselves are a [`WorkspaceStore`]'s.
//!
//! It knows no store and no version control: atm-lib opens the project and gives it the record and the folder the
//! project is listed by (its main worktree, as its version control names it: a project met in any of its worktrees is
//! listed once), and judges which entries are missing.

use std::path::{Path, PathBuf};
use std::time::Duration;

use atm_common::sha1::sha1_hex;
use atm_common::workspace_record::{
    AddedProject, ListedProject, ProjectList, PrunedProjects, Registration, RemovedProject,
};
use atm_common::{
    Error, Instant, Order, PathText, ProjectEntry, ProjectId, ProjectRecord, Result, TASK_DIR,
    WorkspaceId, WorkspaceRecord,
};

use crate::workspace_store::files::{
    LEGACY_REGISTRY_FILE, read_record, registry_file, write_record,
};
use crate::workspace_store::{WorkspaceChangeReport, WorkspaceStore};
use atm_fs::lock::lock;

/// Where the state folder notes the legacy registry it last took in: its size and modification time.
pub const LEGACY_ADOPTED_FILE: &str = "legacy-adopted.txt";

/// How long between `seen_at` updates, so the registry isn't rewritten on every command.
const SEEN_EVERY: Duration = Duration::from_hours(24);

/// The projects an older atm listed in the legacy folder after its content moved (T-501), added to the `default`
/// workspace of `home` when the legacy registry changed since it was last taken in, by the ID and name it gave them.
/// Only added, never removed, and only those whose folder still holds a task folder (a missing folder stays out).
/// Skipped while the state folder's lock is taken (the next read takes them in), so it never waits and never runs
/// inside a locked change. The paths added.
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
    // An older atm's file, JSON
    let theirs: WorkspaceRecord = std::fs::read_to_string(&source)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let file = registry_file(home);
    let (mut registry, _) = read_record(&file)?;
    let mut added = Vec::new();
    for entry in theirs.projects() {
        let path = entry.path();
        if registry.position(path).is_some() || !Path::new(path).join(TASK_DIR).is_dir() {
            continue;
        }
        let wanted = entry.id().map(ProjectId::as_str).unwrap_or_default();
        let id = unique_id(&registry, path, wanted);
        let name = entry
            .name()
            .filter(|n| !n.is_empty())
            .map_or_else(|| folder_name(Path::new(path)), str::to_owned);
        registry.add(ProjectEntry::new(&id, &name, path, Instant::now()));
        added.push(path.to_string());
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

/// The name of the folder at `path`, the last part of it.
fn folder_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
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
        .map_or_else(|| folder_name(path), String::from)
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

fn damaged(report: &WorkspaceChangeReport) -> Option<String> {
    report.damaged.as_deref().map(PathText::shown)
}

/// List the project listed by the folder `path` (its main worktree), whose record is `project`, in `store`'s `default`
/// workspace. With `wait` false the store is tried once and the project is skipped if another change is under way (a
/// hook never waits). Returns what the registry did, or `busy` when skipped.
///
/// # Errors
/// The store, when waiting.
pub fn register(
    store: &dyn WorkspaceStore,
    path: &Path,
    project: &ProjectRecord,
    wait: bool,
) -> Result<&'static str> {
    let default = WorkspaceId::default_workspace();
    let mut result = Registration::Unchanged;
    let mut change = |record: &mut WorkspaceRecord| {
        result = update_entry(record, path, project);
        Ok(!matches!(
            result,
            Registration::Unchanged | Registration::Unlisted
        ))
    };
    if wait {
        store.update(&default, &mut change)?;
    } else if store.try_update(&default, &mut change)?.is_none() {
        return Ok("busy");
    }
    Ok(result.name())
}

/// (id, listed) of the project listed by the folder `path`, whose record is `project`, as `store`'s `default`
/// workspace has it: the ID it gave the project (`meta.id`, or another when that one is taken), and whether it is
/// listed on the dashboard.
#[must_use]
pub fn registered_id(
    store: &dyn WorkspaceStore,
    path: &Path,
    project: &ProjectRecord,
) -> (String, bool) {
    let key = text(path);
    let given = store
        .projects(&WorkspaceId::default_workspace(), Order::Display)
        .into_iter()
        .find(|e| e.path() == key)
        .and_then(|e| e.id().map(|id| id.as_str().to_string()));
    (
        given.unwrap_or_else(|| project_id(project, &key)),
        project.on_dashboard(),
    )
}

/// Whether `store`'s `default` workspace lists the folder `path` and saw it less than a day ago: a command's cheap
/// path, one read, registering only when it doesn't.
#[must_use]
pub fn seen_lately(store: &dyn WorkspaceStore, path: &Path) -> bool {
    let key = text(path);
    store
        .projects(&WorkspaceId::default_workspace(), Order::Display)
        .into_iter()
        .find(|e| e.path() == key)
        .is_some_and(|e| !seen_long_ago(&e))
}

/// `workspace`'s projects, each with whether it is `missing` (not there to read now, as atm-lib judges by opening it);
/// a record that couldn't be read is replaced first.
///
/// # Errors
/// No such workspace, the store.
pub fn list_projects(
    store: &dyn WorkspaceStore,
    workspace: &WorkspaceId,
    missing: &dyn Fn(&ProjectEntry) -> bool,
) -> Result<ProjectList> {
    let updated = store.update(workspace, &mut |_| Ok(false))?;
    let projects = store
        .projects(workspace, Order::Display)
        .into_iter()
        .map(|entry| ListedProject {
            missing: missing(&entry),
            entry,
        })
        .collect();
    Ok(ProjectList {
        projects,
        damaged: damaged(&updated),
    })
}

/// Add to `workspace` the project listed by the folder `path` (its main worktree), whose record is `stored`: what that
/// did, and its entry.
///
/// # Errors
/// A project that opted out of the dashboard, no such workspace, the store.
pub fn add_project(
    store: &dyn WorkspaceStore,
    workspace: &WorkspaceId,
    path: &Path,
    stored: &ProjectRecord,
) -> Result<AddedProject> {
    if !stored.on_dashboard() {
        return Err(Error::failed(format!(
            "{} opts out of the dashboard (meta.dashboard.listed is false)",
            path.shown()
        )));
    }
    let mut result = Registration::Unchanged;
    let mut project = None;
    let updated = store.update(workspace, &mut |record| {
        result = update_entry(record, path, stored);
        project = record
            .position(&text(path))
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

/// Remove from `workspace` the project `target` names (an ID or a path, as the user gave it), matched by its ID or its
/// folder among `named` (atm-lib's readings of the target: as it is, as a path, and the folder its project is listed
/// by): its entry.
///
/// # Errors
/// No target, no such project or workspace, the store.
pub fn remove_project(
    store: &dyn WorkspaceStore,
    workspace: &WorkspaceId,
    target: &str,
    named: &[String],
) -> Result<RemovedProject> {
    if target.is_empty() {
        return Err(Error::Invalid(
            "remove needs a project ID or path (see `atm workspace projects`)".into(),
        ));
    }
    let named = |value: &str| value == target || named.iter().any(|c| c == value);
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

/// Remove `workspace`'s projects that are `missing` (as atm-lib judges by opening them): their entries.
///
/// # Errors
/// No such workspace, the store.
pub fn prune(
    store: &dyn WorkspaceStore,
    workspace: &WorkspaceId,
    missing: &dyn Fn(&ProjectEntry) -> bool,
) -> Result<PrunedProjects> {
    let mut gone = Vec::new();
    let updated = store.update(workspace, &mut |record| {
        gone = record.take(missing);
        Ok(!gone.is_empty())
    })?;
    Ok(PrunedProjects {
        removed: gone,
        damaged: damaged(&updated),
    })
}

#[cfg(test)]
mod tests;
