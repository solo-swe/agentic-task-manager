//! What the user opened: the workspace opened last, which the dashboard and the app open on.

use atm_common::{Order, Result, WorkspaceId};

use super::{Workspaces, known};

impl Workspaces {
    /// The workspace opened last, if it is still there; else the first in the user's order (`default` until moved).
    #[must_use]
    pub fn recent(&self) -> String {
        self.store()
            .workspaces(Order::LastAccessed)
            .first()
            .map_or_else(|| WorkspaceId::DEFAULT.to_string(), ToString::to_string)
    }

    /// Workspace `id` was opened (in the dashboard or the app): it goes first in what was opened. The store writes
    /// only when that changes, so a poll doesn't rewrite it.
    ///
    /// # Errors
    /// No such workspace, the store.
    pub fn opened(&self, id: &str) -> Result<()> {
        self.store().accessed(&known(id)?, None)
    }
}

#[cfg(test)]
mod tests;
