//! A round's version of the code (CR-520 c13): a commit, as every round atm makes now is, or, for a round from before
//! rounds were commits, the change it stored on the commit it was taken against. The round holds what all rounds have
//! (its number, note and time); the version is the one thing that differs, so whatever reads a round's files, diffs it
//! or attributes its lines asks the version.

use std::any::Any;
use std::fmt;

use atm_common::Result;
use atm_common::review::Patch;
use atm_vcs::VersionControl;

use super::{CommitId, VersionTree};

/// What a round's code was.
pub trait CodeVersion: fmt::Debug + Send + Sync {
    /// Its files as git holds them.
    ///
    /// # Errors
    /// Version control's, when it can't make them (a stored change that doesn't apply to its base).
    fn tree(&self, vcs: &dyn VersionControl) -> Result<VersionTree>;

    /// The commit its history is at: its own, or the one its change was taken against. A later round must come after
    /// it.
    fn history_point(&self) -> &CommitId;

    /// Its commit, whose lines can be blamed and attributed: none for a version that named no commit.
    fn commit(&self) -> Option<&CommitId>;

    /// A copy of it.
    fn boxed(&self) -> Box<dyn CodeVersion>;

    /// Whether `other` is the same version.
    fn same_as(&self, other: &dyn CodeVersion) -> bool;

    /// It, to be told apart from another kind of version.
    fn as_any(&self) -> &dyn Any;
}

impl Clone for Box<dyn CodeVersion> {
    fn clone(&self) -> Self {
        self.boxed()
    }
}

/// A commit: every round atm makes now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitCodeVersion {
    pub commit: CommitId,
}

impl CodeVersion for CommitCodeVersion {
    fn tree(&self, _: &dyn VersionControl) -> Result<VersionTree> {
        Ok(VersionTree::Commit(self.commit.clone()))
    }

    fn history_point(&self) -> &CommitId {
        &self.commit
    }

    fn commit(&self) -> Option<&CommitId> {
        Some(&self.commit)
    }

    fn boxed(&self) -> Box<dyn CodeVersion> {
        Box::new(self.clone())
    }

    fn same_as(&self, other: &dyn CodeVersion) -> bool {
        other.as_any().downcast_ref::<Self>() == Some(self)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A round from before rounds were commits: the change it stored (working-copy changes, picked commits or a
/// document), on the commit it was taken against. Its files are that commit's with the change applied; it has no
/// history of its own, so nothing in it is attributed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffCodeVersion {
    pub base: CommitId,
    pub patch: Patch,
}

impl CodeVersion for DiffCodeVersion {
    fn tree(&self, vcs: &dyn VersionControl) -> Result<VersionTree> {
        let tree = vcs.tree_after(Some(&self.base.rev()), &self.patch.0, &[])?;
        Ok(VersionTree::Tree(tree))
    }

    fn history_point(&self) -> &CommitId {
        &self.base
    }

    fn commit(&self) -> Option<&CommitId> {
        None
    }

    fn boxed(&self) -> Box<dyn CodeVersion> {
        Box::new(self.clone())
    }

    fn same_as(&self, other: &dyn CodeVersion) -> bool {
        other.as_any().downcast_ref::<Self>() == Some(self)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[cfg(test)]
mod tests;
