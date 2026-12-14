//! Workspaces in files, in atm's state folder (ADR-003 §1): `workspaces/<id>.json` each (`default`'s was
//! `projects.json`, renamed into place the first time it is used), their order in `workspaces/.order.json` (ATM-839),
//! what the user opened in `recent.json`. Every change holds the state folder's lock (never taken while holding a
//! project's) and writes atomically; reads take no lock (the server reads on every request).

use std::path::{Path, PathBuf};

use atm_common::home::{ensure_home, write_private_atomic};
use atm_common::json_text::to_json;
use atm_common::{
    AccessRecord, Error, FileStamp, Instant, MachineGroup, Order, PathText, ProjectEntry,
    ProjectId, Result, Revision, WorkspaceId, WorkspaceListing, WorkspaceLook, WorkspaceRecord,
};
use serde_json::{Value, json};

use super::{
    LookEdit, WorkspaceChangeReport, WorkspaceStore, accessed_first, check_deletable,
    check_renamable, display_order, entry_id, moved, taken, unknown,
};
use crate::jsongit::files::read_json;
use crate::jsongit::lock::{Lock, lock};
use crate::subscription::{OnChange, Subscription};

/// The `default` workspace's file in the state folder.
pub const REGISTRY_FILE: &str = "workspaces/default.json";
/// Its name before ADR-003, renamed to [`REGISTRY_FILE`] when found.
pub const LEGACY_REGISTRY_FILE: &str = "projects.json";
/// The folder of the workspaces' files in the state folder.
pub const WORKSPACES_DIR: &str = "workspaces";
/// The workspaces' order, a file in their folder (ATM-839): its name starts with `.`, so it is never a workspace, and
/// the folder's watchers see it change.
pub const ORDER_FILE: &str = ".order.json";
/// What the user opened, in the state folder.
pub const RECENT_FILE: &str = "recent.json";

/// The workspaces of a state folder.
#[derive(Debug, Clone)]
pub struct FileWorkspaceStore {
    home: PathBuf,
    /// The folder an older atm may still list projects in, taken into `default` (T-501): the runtime's environment
    /// names it ([`atm_common::home::legacy_folder_of`]); none for any state folder but the platform's
    legacy: Option<PathBuf>,
}

/// `default`'s file in the state folder `home`: an old `projects.json` there is renamed into place first (one atomic
/// step; if two processes race, one renames and the other finds it done).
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

/// A workspace's file in the state folder `home`: `workspaces/<id>.json` (`default`'s, [`registry_file`]).
#[must_use]
pub fn workspace_file(home: &Path, workspace: &WorkspaceId) -> PathBuf {
    if workspace.is_default() {
        return registry_file(home);
    }
    home.join(WORKSPACES_DIR).join(format!("{workspace}.json"))
}

/// The record in `file`, and, when it couldn't be read, where it was moved (`<file>.damaged-<time>`; an empty record
/// replaces it). Called holding the lock.
pub(crate) fn read_record(file: &Path) -> Result<(WorkspaceRecord, Option<PathBuf>)> {
    if !file.exists() {
        return Ok((WorkspaceRecord::empty(), None));
    }
    if let Some(record) = read_json(file).and_then(|record| serde_json::from_value(record).ok()) {
        return Ok((record, None));
    }
    let stamp: String = Instant::now()
        .to_string()
        .chars()
        .filter(|c| *c != '-' && *c != ':')
        .collect();
    let damaged = PathBuf::from(format!("{}.damaged-{stamp}", file.shown()));
    std::fs::rename(file, &damaged).map_err(|e| Error::failed(format!("{}: {e}", file.shown())))?;
    Ok((WorkspaceRecord::empty(), Some(damaged)))
}

/// The folder `file` is in, made (private) if it isn't there.
fn ensure_folder_of(file: &Path) -> Result<()> {
    file.parent().map_or(Ok(()), |folder| {
        ensure_home(folder).map_err(|e| Error::failed(format!("{}: {e}", folder.shown())))
    })
}

/// Write `record` to `file`, atomically.
pub(crate) fn write_record(file: &Path, record: &WorkspaceRecord) -> Result<()> {
    ensure_folder_of(file)?;
    write_private_atomic(file, &(to_json(record) + "\n"))
        .map_err(|e| Error::failed(format!("{}: {e}", file.shown())))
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

    /// The IDs of the workspaces that have a file, `default` first and always there, the rest sorted.
    fn all(&self) -> Vec<WorkspaceId> {
        let default = WorkspaceId::default_workspace();
        let mut ids: Vec<WorkspaceId> = std::fs::read_dir(self.home.join(WORKSPACES_DIR))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                name.strip_suffix(".json")
                    .and_then(|id| WorkspaceId::parse(id).ok())
            })
            .filter(|id| *id != default)
            .collect();
        ids.sort();
        ids.insert(0, default);
        ids
    }

    fn order_file(&self) -> PathBuf {
        self.home.join(WORKSPACES_DIR).join(ORDER_FILE)
    }

    fn read_order(&self) -> Vec<WorkspaceId> {
        read_json(&self.order_file())
            .and_then(|v| v.get("order").cloned())
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(Value::as_str)
            .filter_map(|id| WorkspaceId::parse(id).ok())
            .collect()
    }

    fn write_order(&self, order: &[WorkspaceId]) -> Result<()> {
        let file = self.order_file();
        ensure_folder_of(&file)?;
        write_private_atomic(
            &file,
            &(to_json(&json!({"version": 1, "order": order})) + "\n"),
        )
        .map_err(|e| Error::failed(format!("{}: {e}", file.shown())))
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

    fn access(&self) -> AccessRecord {
        read_json(&self.home.join(RECENT_FILE))
            .and_then(|access| serde_json::from_value(access).ok())
            .unwrap_or_default()
    }

    /// What the workspace's file lists, read leniently: nothing when it can't be read.
    fn listing(&self, workspace: &WorkspaceId) -> WorkspaceListing {
        read_json(&self.file(workspace))
            .and_then(|listing| serde_json::from_value(listing).ok())
            .unwrap_or_default()
    }

    /// Write what the user opened. Called holding the lock.
    fn write_access(&self, access: &AccessRecord) -> Result<()> {
        let file = self.home.join(RECENT_FILE);
        write_private_atomic(&file, &(to_json(&json!(access)) + "\n"))
            .map_err(|e| Error::failed(format!("{}: {e}", file.shown())))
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
