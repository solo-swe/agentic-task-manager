//! The user's project registry, the `default` workspace (`<state>/workspaces/default.json`, ADR-003; it was
//! `projects.json` before, and is renamed the first time it is used): the projects the dashboard server shows (its
//! format is docs/multi-project-api.md §5.1). T-491 gives atm-lib its workspaces on top of it.
//!
//! One file per state folder, guarded by the folder's lock (never taken while holding a project's), written
//! atomically. A linked git worktree registers its repository's main worktree.

use std::path::{Path, PathBuf};

use atm_common::PathText;

use atm_common::home::{ensure_home, state_dir, write_private_atomic};
use atm_common::py::to_json;
use atm_common::sha1::sha1_hex;
use atm_common::time::{format_iso, now, now_iso, parse_iso};
use atm_common::{Error, Result, TASK_DIR, TASKS_FILE};
use serde_json::{Map, Value, json};

use crate::jsongit::files::read_json;
use crate::jsongit::lock::lock;
use crate::jsongit::paths::{Paths, find_paths, main_worktree};
use crate::subscription::{OnChange, Subscription};

/// The registry's file, the `default` workspace, in the state folder.
pub const REGISTRY_FILE: &str = "workspaces/default.json";
/// Its name before ADR-003, renamed to [`REGISTRY_FILE`] when found.
pub const LEGACY_REGISTRY_FILE: &str = "projects.json";

/// The registry's file in the state folder `home`: an old `projects.json` there is renamed into place first (one
/// atomic step; if two processes race, one renames and the other finds it done).
#[must_use]
pub fn registry_file(home: &Path) -> PathBuf {
    let file = home.join(REGISTRY_FILE);
    let legacy = home.join(LEGACY_REGISTRY_FILE);
    if !file.exists() && legacy.is_file() {
        if let Some(folder) = file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let _ = std::fs::rename(&legacy, &file);
    }
    file
}
/// Where the state folder notes the legacy registry it last took in: its size and modification time.
pub const LEGACY_ADOPTED_FILE: &str = "legacy-adopted.txt";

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
    let theirs = read_json(&source).unwrap_or(Value::Null);
    let file = registry_file(home);
    let (mut registry, _) = read_registry(&file)?;
    let mut added = Vec::new();
    for entry in entries(&theirs) {
        let Some(path) = entry.get("path").and_then(Value::as_str) else {
            continue;
        };
        if position(&registry, path).is_some() {
            continue;
        }
        let folder = Path::new(path);
        if let Some(project) = project_meta(folder)
            && update_entry(&mut registry, folder, &project) == "added"
        {
            added.push(path.to_string());
        }
    }
    if !added.is_empty() {
        write_registry(&file, &registry)?;
    }
    write_private_atomic(&seen, &stamp)
        .map_err(|e| Error::failed(format!("{}: {e}", seen.shown())))?;
    drop(held);
    Ok(added)
}

/// [`adopt_legacy_projects`] for the state folder `home`, when an older atm may still write to the legacy folder
/// (`legacy_folder_of`). A failure leaves the `default` workspace as it was and is said on stderr (the server's log,
/// for the server); the next read tries again.
fn adopt_moved_away_projects(home: &Path) {
    if let Some(legacy) = atm_common::home::legacy_folder_of(home)
        && let Err(e) = adopt_legacy_projects(&legacy, home)
    {
        eprintln!(
            "atm: couldn't add the projects an older atm listed in {}: {e}",
            legacy.shown()
        );
    }
}

const REGISTRY_VERSION: u64 = 1;
/// Seconds between `seen_at` updates, so the registry isn't rewritten on every command.
const SEEN_EVERY: i64 = 24 * 3600;

/// A project ID is a key in URLs (`#project=<id>`, `p/<id>/…`): letters, digits, `.`, `_` and `-`.
fn valid_project_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

fn text(path: &Path) -> String {
    path.shown()
}

fn entries(registry: &Value) -> &[Value] {
    registry["projects"].as_array().map_or(&[], Vec::as_slice)
}

fn entries_mut(registry: &mut Value) -> &mut Vec<Value> {
    if !registry["projects"].is_array() {
        registry["projects"] = json!([]);
    }
    registry["projects"]
        .as_array_mut()
        .expect("made a list just above")
}

/// The ID for the project at `path`: `wanted` unless another project already has it or it isn't a valid ID; then one
/// made from the path, so two projects never shadow each other (F18).
fn unique_id(registry: &Value, path: &str, wanted: &str) -> String {
    let taken = entries(registry)
        .iter()
        .filter(|e| e.get("path").and_then(Value::as_str) != Some(path))
        .any(|e| e.get("id").and_then(Value::as_str) == Some(wanted));
    if valid_project_id(wanted) && !taken {
        return wanted.to_string();
    }
    let suffix = &sha1_hex(path.as_bytes())[..7];
    let base = if valid_project_id(wanted) && wanted.len() <= 56 {
        wanted
    } else {
        "p"
    };
    format!("{base}-{suffix}")
}

/// The meta of the project at `path`, or none without a readable tasks.json.
fn project_meta(path: &Path) -> Option<Map<String, Value>> {
    let data = read_json(&path.join(TASK_DIR).join(TASKS_FILE))?;
    if !data.get("tasks").is_some_and(Value::is_array) {
        return None;
    }
    Some(
        data.get("meta")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default(),
    )
}

/// `meta.id`, else `p` and 7 hex characters of the path's SHA-1 (stable until `meta.id` is set).
fn project_id(meta: &Map<String, Value>, path: &str) -> String {
    match meta
        .get("id")
        .and_then(Value::as_str)
        .filter(|i| !i.is_empty())
    {
        Some(id) => id.to_string(),
        None => format!("p{}", &sha1_hex(path.as_bytes())[..7]),
    }
}

fn project_name(meta: &Map<String, Value>, path: &Path) -> String {
    meta.get("project")
        .and_then(Value::as_str)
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

/// Whether the project shows on the dashboard: unless `meta.dashboard.listed` is false.
fn listed(meta: &Map<String, Value>) -> bool {
    meta.get("dashboard").and_then(|d| d.get("listed")) != Some(&Value::Bool(false))
}

/// Whether a project entry's folder has no readable task file now (the listings' `missing`).
#[must_use]
pub fn is_missing(entry: &Value) -> bool {
    entry
        .get("path")
        .and_then(Value::as_str)
        .is_none_or(|p| project_meta(Path::new(p)).is_none())
}

fn empty_registry() -> Value {
    json!({"version": REGISTRY_VERSION, "projects": []})
}

/// The registry and, when its file was unreadable, where it was moved (`default.json.damaged-<time>`; an empty
/// registry replaces it). Called holding the registry's lock.
fn read_registry(path: &Path) -> Result<(Value, Option<String>)> {
    if !path.exists() {
        return Ok((empty_registry(), None));
    }
    let data = read_json(path);
    let usable = data
        .as_ref()
        .and_then(|d| d.get("projects"))
        .and_then(Value::as_array)
        .is_some_and(|list| {
            list.iter()
                .all(|e| e.get("path").is_some_and(Value::is_string))
        });
    if let (true, Some(data)) = (usable, data) {
        return Ok((data, None));
    }
    let stamp: String = format_iso(now())
        .chars()
        .filter(|c| *c != '-' && *c != ':')
        .collect();
    let damaged = format!("{}.damaged-{stamp}", path.shown());
    std::fs::rename(path, &damaged).map_err(|e| Error::failed(format!("{}: {e}", path.shown())))?;
    Ok((empty_registry(), Some(damaged)))
}

fn write_registry(path: &Path, registry: &Value) -> Result<()> {
    if let Some(folder) = path.parent() {
        ensure_home(folder).map_err(|e| Error::failed(format!("{}: {e}", folder.shown())))?;
    }
    write_private_atomic(path, &(to_json(registry) + "\n"))
        .map_err(|e| Error::failed(format!("{}: {e}", path.shown())))
}

fn position(registry: &Value, path: &str) -> Option<usize> {
    entries(registry)
        .iter()
        .position(|e| e.get("path").and_then(Value::as_str) == Some(path))
}

/// Whether the entry's `seen_at` is a day old (or unreadable): time to refresh it.
fn seen_long_ago(entry: &Value) -> bool {
    entry
        .get("seen_at")
        .and_then(Value::as_str)
        .and_then(parse_iso)
        .is_none_or(|seen| now() - seen >= SEEN_EVERY)
}

/// Add, refresh or (when the project opted out) remove the entry for `path`. Returns what happened: `added`,
/// `updated`, `unchanged`, `removed` or `unlisted`.
fn update_entry(registry: &mut Value, path: &Path, meta: &Map<String, Value>) -> &'static str {
    let key = text(path);
    let at = position(registry, &key);
    if !listed(meta) {
        if let Some(at) = at {
            entries_mut(registry).remove(at);
            return "removed";
        }
        return "unlisted";
    }
    let stamp = now_iso();
    let id = unique_id(registry, &key, &project_id(meta, &key));
    let name = project_name(meta, path);
    let Some(at) = at else {
        entries_mut(registry).push(json!({
            "id": id, "name": name, "path": key, "added_at": stamp, "seen_at": stamp,
        }));
        return "added";
    };
    let entry = &mut entries_mut(registry)[at];
    let changed = entry.get("id").and_then(Value::as_str) != Some(id.as_str())
        || entry.get("name").and_then(Value::as_str) != Some(name.as_str());
    if !changed && !seen_long_ago(entry) {
        return "unchanged";
    }
    entry["id"] = json!(id);
    entry["name"] = json!(name);
    entry["seen_at"] = json!(stamp);
    "updated"
}

/// The project of `paths`, by its main worktree, and its meta; none without a tasks.json.
fn registered_folder(paths: &Paths) -> Option<(PathBuf, Map<String, Value>)> {
    let path = main_worktree(&paths.root);
    let meta = project_meta(&path).or_else(|| project_meta(&paths.root))?;
    Some((path, meta))
}

fn home() -> Result<PathBuf> {
    let home = state_dir();
    ensure_home(&home).map_err(|e| Error::failed(format!("{}: {e}", home.shown())))?;
    Ok(home)
}

/// List the project of `paths` on the dashboard (its main worktree). With `wait` false the registry's lock is tried
/// once and the project is skipped if it is taken (the plugin's hook never waits). Returns what the registry did,
/// `busy` when skipped, or none when the project has no tasks.json.
///
/// # Errors
/// The registry's lock or file, when waiting.
pub fn register(paths: &Paths, wait: bool) -> Result<Option<&'static str>> {
    let Some((path, meta)) = registered_folder(paths) else {
        return Ok(None);
    };
    let home = home()?;
    adopt_moved_away_projects(&home);
    let held = match lock(&home, if wait { None } else { Some(0.0) }) {
        Ok(held) => held,
        Err(_) if !wait => return Ok(Some("busy")),
        Err(e) => return Err(e),
    };
    let file = registry_file(&home);
    let (mut registry, _) = read_registry(&file)?;
    let result = update_entry(&mut registry, &path, &meta);
    if !matches!(result, "unchanged" | "unlisted") {
        write_registry(&file, &registry)?;
    }
    drop(held);
    Ok(Some(result))
}

/// (id, listed) of the project of `paths` as the registry has it: the ID it gave the project (`meta.id`, or another
/// when that one is taken), and whether it is listed on the dashboard.
#[must_use]
pub fn registered_id(paths: &Paths) -> (String, bool) {
    let path = main_worktree(&paths.root);
    let meta = project_meta(&path)
        .or_else(|| project_meta(&paths.root))
        .unwrap_or_default();
    let key = text(&path);
    let registry = read_json(&registry_file(&state_dir())).unwrap_or(Value::Null);
    let given = registry
        .get("projects")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|e| e.get("path").and_then(Value::as_str) == Some(key.as_str()))
        .and_then(|e| e.get("id"))
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .map(String::from);
    (
        given.unwrap_or_else(|| project_id(&meta, &key)),
        listed(&meta),
    )
}

/// The plugin hook's cheap path, run after every tool call: one read of the registry, and registering (without
/// waiting for the lock) only when the project isn't listed yet or was last seen a day ago.
///
/// # Errors
/// The registry's file, when it has to be written.
pub fn register_if_needed(paths: &Paths) -> Result<Option<&'static str>> {
    let path = text(&main_worktree(&paths.root));
    let registry = read_json(&registry_file(&state_dir())).unwrap_or(Value::Null);
    let entry = registry
        .get("projects")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|e| e.get("path").and_then(Value::as_str) == Some(path.as_str()));
    if entry.is_some_and(|e| !seen_long_ago(e)) {
        return Ok(Some("unchanged"));
    }
    register(paths, false)
}

/// The main worktree folder of the project at `target` (a folder in it; here when none), and its meta.
fn resolve_project(target: Option<&str>, cwd: &Path) -> Result<(PathBuf, Map<String, Value>)> {
    let folder = match target.filter(|t| !t.is_empty()) {
        Some(t) => crate::jsongit::logo::normalize(&cwd.join(expand_home(t))),
        None => cwd.to_path_buf(),
    };
    if !folder.is_dir() {
        return Err(Error::Invalid(format!(
            "{}: not a directory",
            target.unwrap_or_default()
        )));
    }
    let paths = find_paths(&folder)?;
    let path = main_worktree(&paths.root);
    let meta = project_meta(&path)
        .or_else(|| project_meta(&paths.root))
        .ok_or_else(|| {
            Error::failed(format!(
                "no tasks.json in {}. Run /atm-create-tasks there first.",
                path.join(TASK_DIR).shown()
            ))
        })?;
    Ok((path, meta))
}

/// `~` and `~/…` as the user's home folder, as Python's `expanduser` reads them.
fn expand_home(path: &str) -> PathBuf {
    match (path.strip_prefix('~'), atm_common::home::home_dir()) {
        (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with('/') => {
            home.join(rest.trim_start_matches('/'))
        }
        _ => PathBuf::from(path),
    }
}

/// The workspace every project atm meets joins, which always exists (ADR-003 §1).
pub const DEFAULT_WORKSPACE: &str = "default";
/// The folder of the workspaces' files in the state folder.
pub const WORKSPACES_DIR: &str = "workspaces";

/// A workspace ID is a file name and a key in URLs: letters, digits, `.`, `_` and `-`, not starting with `.`.
#[must_use]
pub fn valid_workspace_id(id: &str) -> bool {
    valid_project_id(id) && !id.starts_with('.')
}

/// A workspace's file in the state folder `home`: `workspaces/<id>.json` (`default`'s renamed from `projects.json`
/// first, [`registry_file`]).
#[must_use]
pub fn workspace_file(home: &Path, id: &str) -> PathBuf {
    if id == DEFAULT_WORKSPACE {
        return registry_file(home);
    }
    home.join(WORKSPACES_DIR).join(format!("{id}.json"))
}

/// A workspace's list of projects, its file in the state folder (`workspaces/<id>.json`; the `default` one is the
/// registry). Each method holds the state folder's lock while it reads and writes, and says where an unreadable file
/// was moved (`damaged`).
#[derive(Debug, Clone)]
pub struct FileRegistry {
    home: PathBuf,
    workspace: String,
}

impl Default for FileRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl FileRegistry {
    /// The registry (the `default` workspace) of atm's state folder.
    #[must_use]
    pub fn new() -> Self {
        Self::at(&state_dir())
    }

    /// The registry (the `default` workspace) of the state folder `home` (the server's, given on its command line).
    #[must_use]
    pub fn at(home: &Path) -> Self {
        Self::workspace(home, DEFAULT_WORKSPACE)
    }

    /// The workspace `id` of the state folder `home` (a valid ID: [`valid_workspace_id`]).
    #[must_use]
    pub fn workspace(home: &Path, id: &str) -> Self {
        Self {
            home: home.to_path_buf(),
            workspace: id.to_string(),
        }
    }

    /// Its ID.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.workspace
    }

    /// Whether its file is there (`default` always counts as there).
    #[must_use]
    pub fn exists(&self) -> bool {
        self.workspace == DEFAULT_WORKSPACE || self.file().is_file()
    }

    /// Its file.
    #[must_use]
    pub fn file(&self) -> PathBuf {
        workspace_file(&self.home, &self.workspace)
    }

    /// The entries as the file has them now, without the lock (the server reads them on every request): those with
    /// a `path`.
    #[must_use]
    pub fn entries(&self) -> Vec<Value> {
        if self.workspace == DEFAULT_WORKSPACE {
            adopt_moved_away_projects(&self.home);
        }
        let registry = read_json(&self.file()).unwrap_or(Value::Null);
        registry
            .get("projects")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter(|e| e.get("path").is_some_and(Value::is_string))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The file's size and modification time, null while there is none: it changes when the list does.
    #[must_use]
    pub fn stamp(&self) -> Value {
        let Ok(meta) = std::fs::metadata(self.file()) else {
            return Value::Null;
        };
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_nanos());
        json!([meta.len(), mtime.to_string()])
    }

    /// Be told when its list changes, until the subscription is dropped (see [`subscribe`]: as the workspaces' files
    /// share a folder, also when another workspace's does, or one is made, renamed or removed, which the list of
    /// workspaces shows).
    ///
    /// # Errors
    /// Its folder can't be watched.
    pub fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        subscribe(&self.home, on_change)
    }

    fn locked(&self) -> Result<crate::jsongit::lock::Lock> {
        ensure_home(&self.home)
            .map_err(|e| Error::failed(format!("{}: {e}", self.home.shown())))?;
        lock(&self.home, None)
    }

    /// `{projects: the entries, each with missing (no readable tasks.json there now), damaged}`.
    ///
    /// # Errors
    /// The registry's lock or file.
    pub fn list_projects(&self) -> Result<Value> {
        if self.workspace == DEFAULT_WORKSPACE {
            adopt_moved_away_projects(&self.home);
        }
        let held = self.locked()?;
        let (registry, damaged) = read_registry(&self.file())?;
        if damaged.is_some() {
            write_registry(&self.file(), &registry)?;
        }
        drop(held);
        let projects: Vec<Value> = entries(&registry)
            .iter()
            .map(|e| {
                let mut entry = e.clone();
                entry["missing"] = json!(is_missing(e));
                entry
            })
            .collect();
        Ok(json!({"projects": projects, "damaged": damaged}))
    }

    /// Register the project at `target` (a folder in it; here when none): `{result, project: its entry, damaged}`.
    ///
    /// # Errors
    /// Not a folder, no tasks.json there, a project that opted out of the dashboard, the registry's lock or file.
    pub fn add_project(&self, target: Option<&str>, cwd: &Path) -> Result<Value> {
        let (path, meta) = resolve_project(target, cwd)?;
        if !listed(&meta) {
            return Err(Error::failed(format!(
                "{} opts out of the dashboard (meta.dashboard.listed is false)",
                path.shown()
            )));
        }
        let held = self.locked()?;
        let (mut registry, damaged) = read_registry(&self.file())?;
        let result = update_entry(&mut registry, &path, &meta);
        write_registry(&self.file(), &registry)?;
        drop(held);
        let project = position(&registry, &text(&path))
            .map_or(Value::Null, |at| entries(&registry)[at].clone());
        Ok(json!({"result": result, "project": project, "damaged": damaged}))
    }

    /// Unregister the project with the ID or path `target`: `{removed: its entry, damaged}`.
    ///
    /// # Errors
    /// No target, no such project, the registry's lock or file.
    pub fn remove_project(&self, target: &str, cwd: &Path) -> Result<Value> {
        if target.is_empty() {
            return Err(Error::Invalid(
                "remove needs a project ID or path (see `atm workspace projects`)".into(),
            ));
        }
        let mut candidates = vec![
            target.to_string(),
            text(&crate::jsongit::logo::normalize(
                &cwd.join(expand_home(target)),
            )),
        ];
        let folder = cwd.join(target);
        if folder.is_dir()
            && let Ok(paths) = find_paths(&atm_common::home::absolute(&folder))
        {
            candidates.push(text(&main_worktree(&paths.root)));
        }
        let held = self.locked()?;
        let (mut registry, damaged) = read_registry(&self.file())?;
        let matches = |e: &Value, key: &str| {
            e.get(key)
                .and_then(Value::as_str)
                .is_some_and(|v| candidates.iter().any(|c| c == v))
        };
        let at = entries(&registry)
            .iter()
            .position(|e| matches(e, "id") || matches(e, "path"));
        let removed = at.map(|at| entries_mut(&mut registry).remove(at));
        if removed.is_some() || damaged.is_some() {
            write_registry(&self.file(), &registry)?;
        }
        drop(held);
        let removed = removed.ok_or_else(|| {
            Error::failed(format!(
                "no project {target} in the workspace {} (see `atm workspace projects`)",
                self.workspace
            ))
        })?;
        Ok(json!({"removed": removed, "damaged": damaged}))
    }

    /// Unregister the projects whose task folder is gone: `{removed: their entries, damaged}`.
    ///
    /// # Errors
    /// The registry's lock or file.
    pub fn prune(&self) -> Result<Value> {
        let held = self.locked()?;
        let (mut registry, damaged) = read_registry(&self.file())?;
        let (gone, kept): (Vec<Value>, Vec<Value>) =
            entries(&registry).iter().cloned().partition(is_missing);
        if !gone.is_empty() || damaged.is_some() {
            *entries_mut(&mut registry) = kept;
            write_registry(&self.file(), &registry)?;
        }
        drop(held);
        Ok(json!({"removed": gone, "damaged": damaged}))
    }

    /// Make the workspace's file, with no projects, unless it is there already. Whether it made it.
    ///
    /// # Errors
    /// An invalid ID, the state folder's lock or the file.
    pub fn create(&self) -> Result<bool> {
        if !valid_workspace_id(&self.workspace) {
            return Err(Error::Invalid(format!(
                "{:?} isn't a workspace ID (letters, digits, '.', '_' and '-')",
                self.workspace
            )));
        }
        let held = self.locked()?;
        let file = self.file();
        let made = !file.exists();
        if made {
            write_registry(&file, &empty_registry())?;
        }
        drop(held);
        Ok(made)
    }

    /// Delete the workspace's file (its projects stay where they are, and in the other workspaces that list them).
    ///
    /// # Errors
    /// `default` (always there), no such workspace, the state folder's lock or the file.
    pub fn delete(&self) -> Result<()> {
        if self.workspace == DEFAULT_WORKSPACE {
            return Err(Error::Refused(
                "the default workspace is always there: it can't be deleted".into(),
            ));
        }
        let held = self.locked()?;
        let file = self.file();
        if !valid_workspace_id(&self.workspace) || !file.is_file() {
            return Err(self.unknown());
        }
        std::fs::remove_file(&file).map_err(|e| Error::failed(format!("{}: {e}", file.shown())))?;
        reorder_after(&self.home, &self.workspace, None)?;
        drop(held);
        Ok(())
    }

    /// Rename the workspace to `new` (its file moves; its projects keep their IDs).
    ///
    /// # Errors
    /// `default` on either side, an invalid or taken new ID, no such workspace, the state folder's lock or the file.
    pub fn rename(&self, new: &str) -> Result<()> {
        if self.workspace == DEFAULT_WORKSPACE || new == DEFAULT_WORKSPACE {
            return Err(Error::Refused(
                "the default workspace keeps its name, and no other can take it".into(),
            ));
        }
        if !valid_workspace_id(new) {
            return Err(Error::Invalid(format!(
                "{new:?} isn't a workspace ID (letters, digits, '.', '_' and '-')"
            )));
        }
        let held = self.locked()?;
        let file = self.file();
        if !valid_workspace_id(&self.workspace) || !file.is_file() {
            return Err(self.unknown());
        }
        let target = workspace_file(&self.home, new);
        if target.exists() {
            return Err(Error::Invalid(format!(
                "there is a workspace {new} already"
            )));
        }
        std::fs::rename(&file, &target)
            .map_err(|e| Error::failed(format!("{}: {e}", file.shown())))?;
        reorder_after(&self.home, &self.workspace, Some(new))?;
        drop(held);
        Ok(())
    }

    fn unknown(&self) -> Error {
        Error::NotFound(format!(
            "no workspace {} (see `atm workspace list`)",
            self.workspace
        ))
    }

    /// How the workspace looks (ATM-839, docs/workspaces-sidebar-design.md §4.1): `{name, icon, color}` from its file,
    /// each only when set. A workspace without them shows its ID and initial on a neutral color. An icon that isn't one
    /// of the workspace icons (an emoji from before ATM-885) isn't given: it shows its initial.
    #[must_use]
    pub fn look(&self) -> Map<String, Value> {
        let registry = read_json(&self.file()).unwrap_or(Value::Null);
        LOOK_FIELDS
            .iter()
            .filter_map(|field| {
                registry
                    .get(*field)
                    .and_then(Value::as_str)
                    .filter(|v| {
                        *field != "icon" || atm_common::workspace_icons::is_workspace_icon(v)
                    })
                    .map(|v| ((*field).to_string(), json!(v)))
            })
            .collect()
    }

    /// Change how the workspace looks: each of `name`, `icon` and `color` given is set, or cleared when empty; one not
    /// given stays. Its look afterwards.
    ///
    /// # Errors
    /// No such workspace, a name that isn't one (empty is clearing; over 64 characters, or a control character), an
    /// icon that isn't one of the workspace icons, a color that isn't one of [`WORKSPACE_COLORS`], the state folder's
    /// lock or the file.
    pub fn edit_look(
        &self,
        name: Option<&str>,
        icon: Option<&str>,
        color: Option<&str>,
    ) -> Result<Map<String, Value>> {
        if let Some(name) = name.filter(|n| !n.is_empty()) {
            check_workspace_name(name)?;
        }
        if let Some(icon) = icon.filter(|i| !i.is_empty()) {
            check_workspace_icon(icon)?;
        }
        if let Some(color) = color.filter(|c| !c.is_empty())
            && !WORKSPACE_COLORS.contains(&color)
        {
            return Err(Error::Invalid(format!(
                "{color:?} isn't a workspace color: one of {}",
                WORKSPACE_COLORS.join(", ")
            )));
        }
        let held = self.locked()?;
        if !valid_workspace_id(&self.workspace) || !self.exists() {
            return Err(self.unknown());
        }
        let (mut registry, _damaged) = read_registry(&self.file())?;
        for (field, value) in [("name", name), ("icon", icon), ("color", color)] {
            match value {
                Some("") => {
                    if let Some(map) = registry.as_object_mut() {
                        map.remove(field);
                    }
                }
                Some(v) => registry[field] = json!(v),
                None => {}
            }
        }
        write_registry(&self.file(), &registry)?;
        drop(held);
        Ok(self.look())
    }
}

/// The fields of a workspace's file that say how it looks (ATM-839).
const LOOK_FIELDS: [&str; 3] = ["name", "icon", "color"];

/// The colors a workspace can have (ATM-839): the projects' palette (ATM-795), by name, in its order.
pub const WORKSPACE_COLORS: [&str; 8] = [
    "green", "blue", "purple", "orange", "pink", "cyan", "yellow", "red",
];

/// A workspace's display name: not empty, at most 64 characters, no control character.
fn check_workspace_name(name: &str) -> Result<()> {
    if name.trim().is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
        return Err(Error::Invalid(format!(
            "{name:?} isn't a workspace name: 1 to 64 characters, no control characters"
        )));
    }
    Ok(())
}

/// One of the workspace icons (ATM-885: Lucide's, by name, `atm_common::workspace_icons`).
fn check_workspace_icon(icon: &str) -> Result<()> {
    if !atm_common::workspace_icons::is_workspace_icon(icon) {
        return Err(Error::Invalid(format!(
            "{icon:?} isn't a workspace icon: one of the Lucide names the Workspaces screen offers, such as \
             briefcase, house or rocket"
        )));
    }
    Ok(())
}

/// The workspaces' order, a file in their folder (ATM-839): its name starts with `.`, so it is never a workspace, and
/// the folder's watchers see it change.
pub const ORDER_FILE: &str = ".order.json";

fn read_order(home: &Path) -> Vec<String> {
    read_json(&home.join(WORKSPACES_DIR).join(ORDER_FILE))
        .and_then(|v| v.get("order").cloned())
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|v| v.as_str().map(String::from))
        .collect()
}

fn write_order(home: &Path, order: &[String]) -> Result<()> {
    let folder = home.join(WORKSPACES_DIR);
    ensure_home(&folder).map_err(|e| Error::failed(format!("{}: {e}", folder.shown())))?;
    let file = folder.join(ORDER_FILE);
    write_private_atomic(
        &file,
        &(to_json(&json!({"version": 1, "order": order})) + "\n"),
    )
    .map_err(|e| Error::failed(format!("{}: {e}", file.shown())))
}

/// The workspaces of the state folder `home` in the user's order (ATM-839): those the order lists, as it lists them,
/// then the others as [`workspace_ids`] has them (`default` first, the rest sorted). A workspace the order names but
/// that is gone is left out.
#[must_use]
pub fn ordered_workspace_ids(home: &Path) -> Vec<String> {
    let all = workspace_ids(home);
    let mut ordered: Vec<String> = read_order(home)
        .into_iter()
        .filter(|id| all.contains(id))
        .collect();
    ordered.dedup();
    for id in all {
        if !ordered.contains(&id) {
            ordered.push(id);
        }
    }
    ordered
}

/// Move workspace `id` just before `before`, or to the end without one: the order the switcher and the list show.
///
/// # Errors
/// No such workspace (either), `before` the workspace itself, the state folder's lock or the order's file.
pub fn move_workspace(home: &Path, id: &str, before: Option<&str>) -> Result<Vec<String>> {
    let unknown = |w: &str| Error::NotFound(format!("no workspace {w} (see `atm workspace list`)"));
    if before == Some(id) {
        return Err(Error::Invalid(format!("{id} can't move before itself")));
    }
    ensure_home(home).map_err(|e| Error::failed(format!("{}: {e}", home.shown())))?;
    let held = lock(home, None)?;
    let mut order = ordered_workspace_ids(home);
    let Some(at) = order.iter().position(|w| w == id) else {
        return Err(unknown(id));
    };
    if let Some(before) = before
        && !order.iter().any(|w| w == before)
    {
        return Err(unknown(before));
    }
    let moved = order.remove(at);
    let to = before
        .and_then(|b| order.iter().position(|w| w == b))
        .unwrap_or(order.len());
    order.insert(to, moved);
    write_order(home, &order)?;
    drop(held);
    Ok(order)
}

/// The order with workspace `id` renamed to `new` (it keeps its place), or dropped (`new` None); untouched when the
/// order doesn't name it. Called holding the state folder's lock.
fn reorder_after(home: &Path, id: &str, new: Option<&str>) -> Result<()> {
    let order = read_order(home);
    if !order.iter().any(|w| w == id) {
        return Ok(());
    }
    let next: Vec<String> = order
        .into_iter()
        .filter_map(|w| match (w == id, new) {
            (true, Some(new)) => Some(new.to_string()),
            (true, None) => None,
            (false, _) => Some(w),
        })
        .collect();
    write_order(home, &next)
}

/// Be told when the workspaces of the state folder `home` change: one's list of projects, or one made, renamed or
/// removed (their files, in one folder), until the subscription is dropped. `on_change` runs on the watcher's thread.
/// Before any workspace's file is written there is nothing to watch, and nothing is told.
///
/// # Errors
/// The folder can't be watched.
pub fn subscribe(home: &Path, on_change: OnChange) -> Result<Subscription> {
    crate::subscription::watch(&[home.join(WORKSPACES_DIR)], on_change)
}

/// The IDs of the workspaces in the state folder `home`, sorted, `default` first and always there.
#[must_use]
pub fn workspace_ids(home: &Path) -> Vec<String> {
    let mut ids: Vec<String> = std::fs::read_dir(home.join(WORKSPACES_DIR))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.strip_suffix(".json").map(String::from)
        })
        .filter(|id| valid_workspace_id(id) && id != DEFAULT_WORKSPACE)
        .collect();
    ids.sort();
    ids.insert(0, DEFAULT_WORKSPACE.into());
    ids
}

/// What was opened last, in the state folder: `recent.json`.
pub const RECENT_FILE: &str = "recent.json";

/// What `recent.json` says (`{workspace, projects: {<workspace>: <project id>}}`), an empty object without one.
#[must_use]
pub fn read_recent(home: &Path) -> Map<String, Value> {
    read_json(&home.join(RECENT_FILE))
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

/// Write `recent.json`, atomically, under the state folder's lock.
///
/// # Errors
/// The state folder's lock or the file.
pub fn write_recent(home: &Path, recent: &Map<String, Value>) -> Result<()> {
    ensure_home(home).map_err(|e| Error::failed(format!("{}: {e}", home.shown())))?;
    let held = lock(home, None)?;
    let file = home.join(RECENT_FILE);
    let written = write_private_atomic(&file, &(to_json(&Value::Object(recent.clone())) + "\n"))
        .map_err(|e| Error::failed(format!("{}: {e}", file.shown())));
    drop(held);
    written
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod integration_tests;
