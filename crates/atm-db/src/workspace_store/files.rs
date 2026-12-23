//! Workspaces in files, in atm's state folder (ADR-003 §1), each file config ([`atm_common::config`]):
//! `workspaces/<id>.conf` each, their order in `workspaces/.order.conf` (ATM-839), what the user opened in
//! `recent.conf`. Every change holds the state folder's lock (never taken while holding a project's) and writes
//! atomically; reads take no lock (the server reads on every request).
//!
//! The JSON files an earlier atm wrote (`workspaces/<id>.json`, `default`'s first `projects.json`, `.order.json`,
//! `recent.json`) are moved to config the first time they are met: read leniently, written as config, and removed; one
//! that can't be read is moved aside (`<file>.damaged-<time>`).

use std::path::{Path, PathBuf};

use atm_common::home::{ensure_home, write_private_atomic};
use atm_common::{
    AccessRecord, ConfigValues, Error, FileStamp, Instant, MachineGroup, Order, PathText,
    ProjectEntry, ProjectId, Result, Revision, WorkspaceId, WorkspaceListing, WorkspaceLook,
    WorkspaceOrder, WorkspaceRecord,
};

use super::{
    LookEdit, WorkspaceChangeReport, WorkspaceStore, accessed_first, check_deletable,
    check_renamable, display_order, entry_id, moved, taken, unknown,
};
use crate::jsongit::lock::{Lock, lock};
use crate::subscription::{OnChange, Subscription};

/// The `default` workspace's file in the state folder.
pub const REGISTRY_FILE: &str = "workspaces/default.conf";
/// Its name before ADR-003, moved to [`REGISTRY_FILE`] when found.
pub const LEGACY_REGISTRY_FILE: &str = "projects.json";
/// The folder of the workspaces' files in the state folder.
pub const WORKSPACES_DIR: &str = "workspaces";
/// A workspace's file's extension.
const EXTENSION: &str = "conf";
/// The extension of a workspace's file an earlier atm wrote, moved to config.
const JSON_EXTENSION: &str = "json";
/// The workspaces' order, a file in their folder (ATM-839): its name starts with `.`, so it is never a workspace, and
/// the folder's watchers see it change.
pub const ORDER_FILE: &str = ".order.conf";
/// The order's file an earlier atm wrote.
const JSON_ORDER_FILE: &str = ".order.json";
/// What the user opened, in the state folder.
pub const RECENT_FILE: &str = "recent.conf";
/// What the user opened, as an earlier atm wrote it.
const JSON_RECENT_FILE: &str = "recent.json";

/// The workspaces of a state folder.
#[derive(Debug, Clone)]
pub struct FileWorkspaceStore {
    home: PathBuf,
    /// The folder an older atm may still list projects in, taken into `default` (T-501): the runtime's environment
    /// names it ([`atm_common::home::legacy_folder_of`]); none for any state folder but the platform's
    legacy: Option<PathBuf>,
}

/// Where `file`, which atm can't read, is moved: `<file>.damaged-<time>`.
fn damaged_name(file: &Path) -> PathBuf {
    let stamp: String = Instant::now()
        .to_string()
        .chars()
        .filter(|c| *c != '-' && *c != ':')
        .collect();
    PathBuf::from(format!("{}.damaged-{stamp}", file.shown()))
}

/// The config file `file` holds an earlier atm's JSON file `json` as config, when it isn't there yet: `convert` reads
/// the JSON's text (none: it can't, and the JSON is moved aside). The JSON goes once the config is written. A step that
/// fails leaves both as they were, for the next read to try again; two processes moving at once write the same.
fn move_to_config(json: &Path, file: &Path, convert: impl Fn(&str) -> Option<ConfigValues>) {
    if file.exists() || !json.is_file() {
        return;
    }
    let Ok(text) = std::fs::read_to_string(json) else {
        return;
    };
    match convert(&text) {
        Some(values) => {
            if write_config(file, &values).is_ok() {
                let _ = std::fs::remove_file(json);
            }
        }
        None => {
            let _ = std::fs::rename(json, damaged_name(json));
        }
    }
}

/// A workspace's config from its JSON file's text: none when it isn't one.
fn record_from_json(text: &str) -> Option<ConfigValues> {
    serde_json::from_str::<WorkspaceRecord>(text)
        .ok()
        .map(|record| record.to_config())
}

/// `default`'s file in the state folder `home`: its JSON file an earlier atm wrote (`workspaces/default.json`, else the
/// first `projects.json`) moved to config first.
#[must_use]
pub fn registry_file(home: &Path) -> PathBuf {
    let file = home.join(REGISTRY_FILE);
    let json = file.with_extension(JSON_EXTENSION);
    let legacy = home.join(LEGACY_REGISTRY_FILE);
    move_to_config(&json, &file, record_from_json);
    move_to_config(&legacy, &file, record_from_json);
    file
}

/// A workspace's file in the state folder `home`: `workspaces/<id>.conf` (`default`'s, [`registry_file`]), its JSON
/// file moved to config first.
#[must_use]
pub fn workspace_file(home: &Path, workspace: &WorkspaceId) -> PathBuf {
    if workspace.is_default() {
        return registry_file(home);
    }
    let file = home
        .join(WORKSPACES_DIR)
        .join(format!("{workspace}.{EXTENSION}"));
    move_to_config(
        &file.with_extension(JSON_EXTENSION),
        &file,
        record_from_json,
    );
    file
}

/// The config in `file`: none when there is none; an error saying why when it can't be read.
fn read_config(file: &Path) -> Result<Option<ConfigValues>> {
    match std::fs::read_to_string(file) {
        Ok(text) => ConfigValues::parse(&text).map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::failed(format!("{}: {e}", file.shown()))),
    }
}

/// The config in `file`, read leniently: none when there is none or it can't be read.
fn config_or_default(file: &Path) -> ConfigValues {
    read_config(file).ok().flatten().unwrap_or_default()
}

/// The record in `file`, and, when it couldn't be read, where it was moved (`<file>.damaged-<time>`; an empty record
/// replaces it). Called holding the lock.
pub(crate) fn read_record(file: &Path) -> Result<(WorkspaceRecord, Option<PathBuf>)> {
    match read_config(file) {
        Ok(None) => Ok((WorkspaceRecord::empty(), None)),
        Ok(Some(values)) => Ok((WorkspaceRecord::from_config(&values), None)),
        Err(_) => {
            let damaged = damaged_name(file);
            std::fs::rename(file, &damaged)
                .map_err(|e| Error::failed(format!("{}: {e}", file.shown())))?;
            Ok((WorkspaceRecord::empty(), Some(damaged)))
        }
    }
}

/// The folder `file` is in, made (private) if it isn't there.
fn ensure_folder_of(file: &Path) -> Result<()> {
    file.parent().map_or(Ok(()), |folder| {
        ensure_home(folder).map_err(|e| Error::failed(format!("{}: {e}", folder.shown())))
    })
}

/// Write `values` to `file`, atomically.
fn write_config(file: &Path, values: &ConfigValues) -> Result<()> {
    ensure_folder_of(file)?;
    write_private_atomic(file, &values.to_text())
        .map_err(|e| Error::failed(format!("{}: {e}", file.shown())))
}

/// Write `record` to `file`, atomically.
pub(crate) fn write_record(file: &Path, record: &WorkspaceRecord) -> Result<()> {
    write_config(file, &record.to_config())
}

impl FileWorkspaceStore {
    /// The workspaces of the state folder `home`, taking in an older atm's projects from `legacy` when there is one.
    #[must_use]
    pub fn at(home: &Path, legacy: Option<PathBuf>) -> Self {
        Self {
            home: home.to_path_buf(),
            legacy,
        }
    }

    /// The state folder.
    #[must_use]
    pub fn home(&self) -> &Path {
        &self.home
    }

    fn file(&self, workspace: &WorkspaceId) -> PathBuf {
        workspace_file(&self.home, workspace)
    }

    fn locked(&self) -> Result<Lock> {
        ensure_home(&self.home)
            .map_err(|e| Error::failed(format!("{}: {e}", self.home.shown())))?;
        lock(&self.home, None)
    }

    /// The IDs of the workspaces that have a file (an earlier atm's JSON file moved to config here, and left out when it
    /// can't be), `default` first and always there, the rest sorted.
    fn all(&self) -> Vec<WorkspaceId> {
        let default = WorkspaceId::default_workspace();
        let ids: std::collections::BTreeSet<WorkspaceId> =
            std::fs::read_dir(self.home.join(WORKSPACES_DIR))
                .into_iter()
                .flatten()
                .flatten()
                .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
                .filter_map(|e| {
                    let path = e.path();
                    let extension = path.extension()?.to_str()?;
                    if extension != EXTENSION && extension != JSON_EXTENSION {
                        return None;
                    }
                    WorkspaceId::parse(path.file_stem()?.to_str()?).ok()
                })
                .filter(|id| *id != default && self.file(id).is_file())
                .collect();
        std::iter::once(default).chain(ids).collect()
    }

    fn order_file(&self) -> PathBuf {
        let file = self.home.join(WORKSPACES_DIR).join(ORDER_FILE);
        let json = self.home.join(WORKSPACES_DIR).join(JSON_ORDER_FILE);
        move_to_config(&json, &file, |text| {
            Some(WorkspaceOrder::from_json(text).to_config())
        });
        file
    }

    fn read_order(&self) -> Vec<WorkspaceId> {
        WorkspaceOrder::from_config(&config_or_default(&self.order_file()))
            .workspaces()
            .to_vec()
    }

    fn write_order(&self, order: &[WorkspaceId]) -> Result<()> {
        write_config(&self.order_file(), &WorkspaceOrder::of(order).to_config())
    }

    /// The order with `workspace` renamed to `new` (it keeps its place), or dropped; untouched when it doesn't name it.
    /// Called holding the lock.
    fn reorder_after(&self, workspace: &WorkspaceId, new: Option<&WorkspaceId>) -> Result<()> {
        let order = self.read_order();
        if !order.contains(workspace) {
            return Ok(());
        }
        let next: Vec<WorkspaceId> = order
            .into_iter()
            .filter_map(|w| match (w == *workspace, new) {
                (true, Some(new)) => Some(new.clone()),
                (true, None) => None,
                (false, _) => Some(w),
            })
            .collect();
        self.write_order(&next)
    }

    fn recent_file(&self) -> PathBuf {
        let file = self.home.join(RECENT_FILE);
        move_to_config(&self.home.join(JSON_RECENT_FILE), &file, |text| {
            Some(AccessRecord::from_json(text).to_config())
        });
        file
    }

    fn access(&self) -> AccessRecord {
        AccessRecord::from_config(&config_or_default(&self.recent_file()))
    }

    /// What the workspace's file lists, read leniently: nothing when it can't be read.
    fn listing(&self, workspace: &WorkspaceId) -> WorkspaceListing {
        WorkspaceListing::from_config(&config_or_default(&self.file(workspace)))
    }

    /// Write what the user opened. Called holding the lock.
    fn write_access(&self, access: &AccessRecord) -> Result<()> {
        write_config(&self.recent_file(), &access.to_config())
    }

    /// What was opened, with `workspace` renamed to `new` or gone; untouched when it names nothing of it. Called holding
    /// the lock.
    fn access_after(&self, workspace: &WorkspaceId, new: Option<&WorkspaceId>) -> Result<()> {
        let before = self.access();
        let mut after = before.clone();
        after.moved(workspace, new);
        if after == before {
            return Ok(());
        }
        self.write_access(&after)
    }

    /// The projects an older atm listed in the legacy folder, taken into `default` (T-501); read before `default` is.
    fn adopt_moved_away_projects(&self, workspace: &WorkspaceId) {
        if workspace.is_default() {
            crate::registry::adopt_moved_away_projects(self.legacy.as_deref(), &self.home);
        }
    }

    fn change(
        &self,
        workspace: &WorkspaceId,
        held: Lock,
        change: &mut dyn FnMut(&mut WorkspaceRecord) -> Result<bool>,
    ) -> Result<WorkspaceChangeReport> {
        if !self.exists(workspace) {
            return Err(unknown(workspace));
        }
        let file = self.file(workspace);
        let (mut record, damaged) = read_record(&file)?;
        if change(&mut record)? || damaged.is_some() {
            write_record(&file, &record)?;
        }
        drop(held);
        Ok(WorkspaceChangeReport { damaged })
    }
}

impl WorkspaceStore for FileWorkspaceStore {
    fn workspaces(&self, order: Order) -> Vec<WorkspaceId> {
        let shown = display_order(&self.all(), &self.read_order());
        match order {
            Order::Display => shown,
            Order::LastAccessed => {
                accessed_first(&shown, &self.access().workspaces(), |w| Some(w.clone()))
            }
        }
    }

    fn exists(&self, workspace: &WorkspaceId) -> bool {
        workspace.is_default() || self.file(workspace).is_file()
    }

    fn create(&self, workspace: &WorkspaceId) -> Result<bool> {
        if workspace.is_default() {
            return Ok(false);
        }
        let held = self.locked()?;
        let file = self.file(workspace);
        let made = !file.exists();
        if made {
            write_record(&file, &WorkspaceRecord::empty())?;
        }
        drop(held);
        Ok(made)
    }

    fn delete(&self, workspace: &WorkspaceId) -> Result<()> {
        check_deletable(workspace)?;
        let held = self.locked()?;
        let file = self.file(workspace);
        if !file.is_file() {
            return Err(unknown(workspace));
        }
        std::fs::remove_file(&file).map_err(|e| Error::failed(format!("{}: {e}", file.shown())))?;
        self.reorder_after(workspace, None)?;
        self.access_after(workspace, None)?;
        drop(held);
        Ok(())
    }

    fn rename(&self, workspace: &WorkspaceId, new: &WorkspaceId) -> Result<()> {
        check_renamable(workspace, new)?;
        let held = self.locked()?;
        let file = self.file(workspace);
        if !file.is_file() {
            return Err(unknown(workspace));
        }
        let target = self.file(new);
        if target.exists() {
            return Err(taken(new));
        }
        std::fs::rename(&file, &target)
            .map_err(|e| Error::failed(format!("{}: {e}", file.shown())))?;
        self.reorder_after(workspace, Some(new))?;
        self.access_after(workspace, Some(new))?;
        drop(held);
        Ok(())
    }

    fn move_before(
        &self,
        workspace: &WorkspaceId,
        before: Option<&WorkspaceId>,
    ) -> Result<Vec<WorkspaceId>> {
        let held = self.locked()?;
        let order = moved(
            display_order(&self.all(), &self.read_order()),
            workspace,
            before,
        )?;
        self.write_order(&order)?;
        drop(held);
        Ok(order)
    }

    fn look(&self, workspace: &WorkspaceId) -> WorkspaceLook {
        self.listing(workspace).look()
    }

    fn edit_look(&self, workspace: &WorkspaceId, edit: &LookEdit) -> Result<WorkspaceLook> {
        edit.check()?;
        let held = self.locked()?;
        self.change(workspace, held, &mut |record| {
            edit.apply(record);
            Ok(true)
        })?;
        Ok(self.look(workspace))
    }

    fn projects(&self, workspace: &WorkspaceId, order: Order) -> Vec<ProjectEntry> {
        self.adopt_moved_away_projects(workspace);
        let listed = self.listing(workspace).into_projects();
        match order {
            Order::Display => listed,
            Order::LastAccessed => {
                accessed_first(&listed, &self.access().projects_in(workspace), entry_id)
            }
        }
    }

    fn machine_groups(&self, workspace: &WorkspaceId) -> Vec<MachineGroup> {
        self.listing(workspace).machine_groups().to_vec()
    }

    fn update(
        &self,
        workspace: &WorkspaceId,
        change: &mut dyn FnMut(&mut WorkspaceRecord) -> Result<bool>,
    ) -> Result<WorkspaceChangeReport> {
        self.adopt_moved_away_projects(workspace);
        let held = self.locked()?;
        self.change(workspace, held, change)
    }

    fn try_update(
        &self,
        workspace: &WorkspaceId,
        change: &mut dyn FnMut(&mut WorkspaceRecord) -> Result<bool>,
    ) -> Result<Option<WorkspaceChangeReport>> {
        self.adopt_moved_away_projects(workspace);
        ensure_home(&self.home)
            .map_err(|e| Error::failed(format!("{}: {e}", self.home.shown())))?;
        let Ok(held) = lock(&self.home, Some(0.0)) else {
            return Ok(None);
        };
        self.change(workspace, held, change).map(Some)
    }

    fn accessed(&self, workspace: &WorkspaceId, project: Option<&ProjectId>) -> Result<()> {
        if !self.exists(workspace) {
            return Err(unknown(workspace));
        }
        // Written only when it changes, so a page opened again and again doesn't rewrite it
        let mut after = self.access();
        after.open(workspace, project);
        if after == self.access() {
            return Ok(());
        }
        let held = self.locked()?;
        let mut access = self.access();
        access.open(workspace, project);
        self.write_access(&access)?;
        drop(held);
        Ok(())
    }

    fn revision(&self, workspace: &WorkspaceId) -> Option<Revision> {
        FileStamp::of(&self.file(workspace)).map(Revision::of_file)
    }

    fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        crate::subscription::watch(&[self.home.join(WORKSPACES_DIR)], on_change)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod integration_tests;
