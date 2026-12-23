//! A workspace's look and place (ATM-839, ATM-840, ATM-841): made with its name, icon and color, changed, and moved
//! among the others; and the request bodies that ask for them.

use atm_common::{Error, Result, WorkspaceId, WorkspaceLook};
use atm_db::LookEdit;
use serde::{Deserialize, Serialize};

use super::Workspaces;

/// A new workspace (the server's POST body; the app's `create_workspace`): its ID and, when given, its look.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewWorkspace {
    pub id: WorkspaceId,
    /// The name it shows.
    #[serde(default)]
    pub name: Option<String>,
    /// One of the workspace icons, a Lucide name (ATM-885).
    #[serde(default)]
    pub icon: Option<String>,
    /// One of the project colors.
    #[serde(default)]
    pub color: Option<String>,
}

/// A workspace's change (the server's PATCH body; the app's `edit_workspace`): each of its look given is set, an
/// empty one cleared; `order` moves it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(default, deny_unknown_fields)]
pub struct WorkspaceChange {
    /// The name it shows.
    pub name: Option<String>,
    /// One of the workspace icons, a Lucide name (ATM-885).
    pub icon: Option<String>,
    /// One of the project colors.
    pub color: Option<String>,
    /// Where it moves to.
    pub order: Option<WorkspaceOrder>,
}

/// Where a workspace moves to: just before `before`, or to the end without one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(default, deny_unknown_fields)]
pub struct WorkspaceOrder {
    /// The workspace it goes before.
    pub before: Option<WorkspaceId>,
}

/// A workspace in the list of them: how many projects it lists, and how it looks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct WorkspaceOverview {
    pub id: WorkspaceId,
    /// How many projects it lists.
    pub projects: usize,
    #[serde(flatten)]
    pub look: WorkspaceLook,
}

/// The workspaces, in the user's order (ATM-839), and the one opened last.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct WorkspaceList {
    pub workspaces: Vec<WorkspaceOverview>,
    pub recent: WorkspaceId,
}

/// A workspace deleted: which, and that it is; its projects stay.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct WorkspaceDeletion {
    pub workspace: WorkspaceId,
    pub deleted: bool,
}

/// A workspace made or changed: its look afterwards and, when it was moved, the order afterwards.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct WorkspaceEdit {
    pub workspace: WorkspaceId,
    /// Whether it was made here (served only then).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[specta(optional)]
    pub created: bool,
    /// Its look afterwards; none when the change didn't touch it.
    #[serde(flatten)]
    pub look: WorkspaceLook,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Vec<WorkspaceId>)]
    pub order: Option<Vec<WorkspaceId>>,
}

impl WorkspaceEdit {
    fn of(id: &WorkspaceId) -> Self {
        Self {
            workspace: id.clone(),
            created: false,
            look: WorkspaceLook::default(),
            order: None,
        }
    }
}

impl Workspaces {
    /// Change how workspace `id` looks (ATM-839): each of `name`, `icon` (a Lucide name, ATM-885) and `color` (one of
    /// [`atm_db::workspace_store::WORKSPACE_COLORS`]) given is set, or cleared when empty. Its look afterwards.
    ///
    /// # Errors
    /// No such workspace, a value that isn't one, the store.
    pub fn edit(
        &self,
        id: &WorkspaceId,
        name: Option<&str>,
        icon: Option<&str>,
        color: Option<&str>,
    ) -> Result<WorkspaceEdit> {
        let edit = LookEdit {
            name: name.map(String::from),
            icon: icon.map(String::from),
            color: color.map(String::from),
        };
        // A value that isn't one is refused before whether the workspace is there is asked
        edit.check()?;
        let look = self.store().edit_look(id, &edit)?;
        Ok(WorkspaceEdit {
            look,
            ..WorkspaceEdit::of(id)
        })
    }

    /// Move workspace `id` just before `before`, or to the end without one (ATM-839): the order afterwards.
    ///
    /// # Errors
    /// No such workspace, `before` the workspace itself, the store.
    pub fn move_before(
        &self,
        id: &WorkspaceId,
        before: Option<&WorkspaceId>,
    ) -> Result<Vec<WorkspaceId>> {
        self.store().move_before(id, before)
    }

    /// Make a workspace with its look (the app's `create_workspace`, the server's POST; ATM-840, ATM-841). A look atm
    /// refuses leaves no workspace behind.
    ///
    /// # Errors
    /// An ID that isn't one, one taken (`Conflict`), a look that isn't one, the state folder's lock or the file.
    pub fn create_with(&self, new: &NewWorkspace) -> Result<WorkspaceEdit> {
        let id = &new.id;
        if !self.create(id)? {
            return Err(Error::Conflict(format!(
                "there is a workspace {id} already"
            )));
        }
        let mut answer = WorkspaceEdit {
            created: true,
            ..WorkspaceEdit::of(id)
        };
        if new.name.is_some() || new.icon.is_some() || new.color.is_some() {
            match self.edit(
                id,
                new.name.as_deref(),
                new.icon.as_deref(),
                new.color.as_deref(),
            ) {
                Ok(set) => answer.look = set.look,
                Err(error) => {
                    let _ = self.delete(id);
                    return Err(error);
                }
            }
        }
        Ok(answer)
    }

    /// Change workspace `id`'s look, its place, or both (the app's `edit_workspace`, the server's PATCH).
    ///
    /// # Errors
    /// No such workspace, nothing to change, a look that isn't one, `before` the workspace itself or none, the state
    /// folder's lock or the files.
    pub fn change(&self, id: &WorkspaceId, change: &WorkspaceChange) -> Result<WorkspaceEdit> {
        self.workspace(id)?;
        let looks = change.name.is_some() || change.icon.is_some() || change.color.is_some();
        if !looks && change.order.is_none() {
            return Err(Error::Invalid(
                "say what to change: its name, icon, color or order".into(),
            ));
        }
        let mut answer = WorkspaceEdit::of(id);
        if looks {
            answer.look = self
                .edit(
                    id,
                    change.name.as_deref(),
                    change.icon.as_deref(),
                    change.color.as_deref(),
                )?
                .look;
        }
        if let Some(order) = &change.order {
            answer.order = Some(self.move_before(id, order.before.as_ref())?);
        }
        Ok(answer)
    }
}

#[cfg(test)]
mod tests;
