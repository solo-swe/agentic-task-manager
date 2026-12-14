//! Where the user's workspaces are kept (ADR-013 §1): each a named list of projects with its look, their order, and
//! what the user opened. A [`WorkspaceStore`] holds that data only: it doesn't open projects or look into their
//! folders (adding a folder's project, or telling a missing one, is [`crate::registry`]'s, above it).
//!
//! Its backends: files in the state folder ([`FileWorkspaceStore`], today's layout) and memory
//! ([`MemoryWorkspaceStore`], for tests). The rules every backend keeps are here, so they can't drift apart: `default`
//! is always there and is neither deleted nor renamed, a look is checked before it is kept, an order moves as asked.

use std::path::PathBuf;

use atm_common::{
    Error, MachineGroup, Order, ProjectEntry, ProjectId, Result, Revision, WorkspaceId,
    WorkspaceLook, WorkspaceRecord,
};

use crate::subscription::{OnChange, Subscription};

pub mod files;
mod memory;

pub use files::FileWorkspaceStore;
pub use memory::MemoryWorkspaceStore;

/// The colors a workspace can have (ATM-839): the projects' palette (ATM-795), by name, in its order.
pub const WORKSPACE_COLORS: [&str; 8] = [
    "green", "blue", "purple", "orange", "pink", "cyan", "yellow", "red",
];

/// A change of a workspace's look: each part given is set, or cleared when empty; one not given stays.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LookEdit {
    pub name: Option<String>,
    /// One of the workspace icons, a Lucide name (ATM-885).
    pub icon: Option<String>,
    /// One of [`WORKSPACE_COLORS`].
    pub color: Option<String>,
}

impl LookEdit {
    /// Whether it changes nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.name.is_none() && self.icon.is_none() && self.color.is_none()
    }

    /// Whether each part it sets may be used: a name of 1 to 64 characters without a control character, one of the
    /// workspace icons, one of [`WORKSPACE_COLORS`]. Clearing one always may.
    ///
    /// # Errors
    /// `Invalid`, naming the part and what it may be.
    pub fn check(&self) -> Result<()> {
        if let Some(name) = self.name.as_deref().filter(|n| !n.is_empty())
            && (name.trim().is_empty()
                || name.chars().count() > 64
                || name.chars().any(char::is_control))
        {
            return Err(Error::Invalid(format!(
                "{name:?} isn't a workspace name: 1 to 64 characters, no control characters"
            )));
        }
        if let Some(icon) = self.icon.as_deref().filter(|i| !i.is_empty())
            && !atm_common::workspace_icons::is_workspace_icon(icon)
        {
            return Err(Error::Invalid(format!(
                "{icon:?} isn't a workspace icon: one of the Lucide names the Workspaces screen offers, such as \
                 briefcase, house or rocket"
            )));
        }
        if let Some(color) = self.color.as_deref().filter(|c| !c.is_empty())
            && !WORKSPACE_COLORS.contains(&color)
        {
            return Err(Error::Invalid(format!(
                "{color:?} isn't a workspace color: one of {}",
                WORKSPACE_COLORS.join(", ")
            )));
        }
        Ok(())
    }

    /// `record`'s look, changed as it says.
    pub fn apply(&self, record: &mut WorkspaceRecord) {
        use atm_common::workspace_record::LookField;
        for (field, value) in [
            (LookField::Name, &self.name),
            (LookField::Icon, &self.icon),
            (LookField::Color, &self.color),
        ] {
            match value.as_deref() {
                Some("") => record.unset_look(field),
                Some(v) => record.set_look(field, v),
                None => {}
            }
        }
    }
}

/// What changing a workspace's projects found: where its record was moved when it couldn't be read (an empty one
/// replaced it), for the user to look at.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkspaceChangeReport {
    pub damaged: Option<PathBuf>,
}

/// The user's workspaces, kept somewhere (ADR-013 §1). `default` is always there.
pub trait WorkspaceStore: Send + Sync {
    /// The workspaces, in `order`.
    fn workspaces(&self, order: Order) -> Vec<WorkspaceId>;

    /// Whether `workspace` is there (`default` always is).
    fn exists(&self, workspace: &WorkspaceId) -> bool;

    /// Make `workspace`, with no projects; whether it was made (false: it was there already).
    ///
    /// # Errors
    /// The store can't be written.
    fn create(&self, workspace: &WorkspaceId) -> Result<bool>;

    /// Delete `workspace`; the projects it listed stay where they are, and in the other workspaces.
    ///
    /// # Errors
    /// `Refused` for `default`, `NotFound` for one that isn't there, the store.
    fn delete(&self, workspace: &WorkspaceId) -> Result<()>;

    /// Rename `workspace` to `new`; its projects, its place and what was opened in it follow it.
    ///
    /// # Errors
    /// `Refused` for `default` on either side, `Invalid` for a `new` that is taken, `NotFound`, the store.
    fn rename(&self, workspace: &WorkspaceId, new: &WorkspaceId) -> Result<()>;

    /// Move `workspace` just before `before`, or to the end without one: the [`Order::Display`] order afterwards.
    ///
    /// # Errors
    /// `Invalid` for `before` the workspace itself, `NotFound` for either not there, the store.
    fn move_before(
        &self,
        workspace: &WorkspaceId,
        before: Option<&WorkspaceId>,
    ) -> Result<Vec<WorkspaceId>>;

    /// How `workspace` looks; nothing set for one that isn't there.
    fn look(&self, workspace: &WorkspaceId) -> WorkspaceLook;

    /// Change how `workspace` looks: its look afterwards.
    ///
    /// # Errors
    /// What [`LookEdit::check`] refuses, `NotFound`, the store.
    fn edit_look(&self, workspace: &WorkspaceId, edit: &LookEdit) -> Result<WorkspaceLook>;

    /// `workspace`'s projects in `order`, read cheaply (on every request); none for one that isn't there.
    fn projects(&self, workspace: &WorkspaceId, order: Order) -> Vec<ProjectEntry>;

    /// `workspace`'s remote projects, a group per machine, in its file's order, read as cheaply; none for one that isn't
    /// there.
    fn machine_groups(&self, workspace: &WorkspaceId) -> Vec<MachineGroup>;

    /// Change `workspace`'s projects in one step no other change interleaves with: `change` gets its record and says
    /// whether it changed it, and it is kept only then (or when it couldn't be read and was replaced).
    ///
    /// # Errors
    /// `NotFound` for a workspace that isn't there; what `change` returns, nothing kept then; the store.
    fn update(
        &self,
        workspace: &WorkspaceId,
        change: &mut dyn FnMut(&mut WorkspaceRecord) -> Result<bool>,
    ) -> Result<WorkspaceChangeReport>;

    /// [`WorkspaceStore::update`] only if no other change is under way: none, without waiting, when one is (a
    /// command's cheap path never waits on another process).
    ///
    /// # Errors
    /// As [`WorkspaceStore::update`].
    fn try_update(
        &self,
        workspace: &WorkspaceId,
        change: &mut dyn FnMut(&mut WorkspaceRecord) -> Result<bool>,
    ) -> Result<Option<WorkspaceChangeReport>> {
        self.update(workspace, change).map(Some)
    }

    /// The user opened `workspace`, and in it `project` when given: what [`Order::LastAccessed`] lists first. Only a
    /// person opening something is an access; reading a workspace (a poll, the badge) never is.
    ///
    /// # Errors
    /// `NotFound` for a workspace that isn't there, nothing kept; the store can't be written.
    fn accessed(&self, workspace: &WorkspaceId, project: Option<&ProjectId>) -> Result<()>;

    /// What `workspace`'s record is at: it changes when its projects or look do. None while it has none kept.
    fn revision(&self, workspace: &WorkspaceId) -> Option<Revision>;

    /// Be told when a workspace changes (its projects or look, or one made, renamed, moved or deleted), until the
    /// subscription is dropped. `on_change` runs on the store's thread.
    ///
    /// # Errors
    /// The store can't be watched.
    fn subscribe(&self, on_change: OnChange) -> Result<Subscription>;
}

/// The refusal of a workspace that isn't there.
pub(crate) fn unknown(workspace: &WorkspaceId) -> Error {
    Error::NotFound(format!(
        "no workspace {workspace} (see `atm workspace list`)"
    ))
}

/// `default` can't be deleted.
pub(crate) fn check_deletable(workspace: &WorkspaceId) -> Result<()> {
    if workspace.is_default() {
        return Err(Error::Refused(
            "the default workspace is always there: it can't be deleted".into(),
        ));
    }
    Ok(())
}

/// `default` keeps its name, and no other takes it.
pub(crate) fn check_renamable(workspace: &WorkspaceId, new: &WorkspaceId) -> Result<()> {
    if workspace.is_default() || new.is_default() {
        return Err(Error::Refused(
            "the default workspace keeps its name, and no other can take it".into(),
        ));
    }
    Ok(())
}

/// The refusal of a new ID that is taken.
pub(crate) fn taken(new: &WorkspaceId) -> Error {
    Error::Invalid(format!("there is a workspace {new} already"))
}

/// The workspaces in the user's order: those `order` lists, as it lists them, then the others of `all` (`default`
/// first, the rest sorted). One the order names but that is gone is left out.
pub(crate) fn display_order(all: &[WorkspaceId], order: &[WorkspaceId]) -> Vec<WorkspaceId> {
    let mut ordered: Vec<WorkspaceId> = Vec::new();
    for id in order.iter().chain(all) {
        if all.contains(id) && !ordered.contains(id) {
            ordered.push(id.clone());
        }
    }
    ordered
}

/// `listed` with those `accessed` names first, in its order, then the rest in theirs.
pub(crate) fn accessed_first<T: Clone, K: PartialEq>(
    listed: &[T],
    accessed: &[K],
    key: impl Fn(&T) -> Option<K>,
) -> Vec<T> {
    let mut first: Vec<T> = accessed
        .iter()
        .filter_map(|a| listed.iter().find(|t| key(t).as_ref() == Some(a)))
        .cloned()
        .collect();
    let rest = listed
        .iter()
        .filter(|t| key(t).is_none_or(|k| !accessed.contains(&k)));
    first.extend(rest.cloned());
    first
}

/// `order` with `workspace` moved just before `before`, or to the end.
///
/// # Errors
/// `Invalid` for `before` the workspace itself, `NotFound` for either not in `order`.
pub(crate) fn moved(
    mut order: Vec<WorkspaceId>,
    workspace: &WorkspaceId,
    before: Option<&WorkspaceId>,
) -> Result<Vec<WorkspaceId>> {
    if before == Some(workspace) {
        return Err(Error::Invalid(format!(
            "{workspace} can't move before itself"
        )));
    }
    let at = order
        .iter()
        .position(|w| w == workspace)
        .ok_or_else(|| unknown(workspace))?;
    if let Some(before) = before
        && !order.contains(before)
    {
        return Err(unknown(before));
    }
    let id = order.remove(at);
    let to = before
        .and_then(|b| order.iter().position(|w| w == b))
        .unwrap_or(order.len());
    order.insert(to, id);
    Ok(order)
}

/// The project ID an entry gives, when it gives a valid one.
pub(crate) fn entry_id(entry: &ProjectEntry) -> Option<ProjectId> {
    entry.id().cloned()
}

#[cfg(test)]
mod tests;
