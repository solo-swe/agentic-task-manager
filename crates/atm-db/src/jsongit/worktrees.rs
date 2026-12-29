use std::path::Path;

use atm_common::PathText;

use crate::working::WorkingCopy;

/// The git worktrees of the project whose main worktree is `root`, main first, as the store serves them. Linked
/// worktrees whose folder is gone are left out; outside git (or a bare repository) the list is empty.
#[must_use]
pub fn worktrees(root: &Path) -> Vec<WorkingCopy> {
    atm_fs::git::worktrees(root)
        .into_iter()
        .map(|tree| WorkingCopy {
            path: tree.folder.shown(),
            branch: tree.branch,
            main: tree.main,
        })
        .collect()
}

#[cfg(test)]
mod tests;
