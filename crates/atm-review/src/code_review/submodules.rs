//! Submodule pointers between a recipe's two ends (ADR-018 §4.2): the net change of each submodule, as for any file.
//! A pointer moved and moved back shows nothing; one moved twice shows one move, from where it was at `from` to where
//! it is at `to`.

use std::collections::BTreeMap;

use atm_common::{ProjectPath, Result};
use atm_vcs::VersionControl;

use super::{CommitId, DiffRecipe, VersionTree};

/// A submodule at a commit: the commit its path points to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubmoduleState {
    pub path: ProjectPath,
    pub commit: CommitId,
}

/// One submodule across a recipe's ends: where it pointed at `from` (none: not there yet) and at `to` (none: gone).
/// At least one end has it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SubmodulePointer {
    pub path: ProjectPath,
    pub before: Option<CommitId>,
    pub after: Option<CommitId>,
}

/// How a submodule's pointer changed between the ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerChange {
    /// Only at `to`.
    Added,
    /// Only at `from`.
    Removed,
    /// At both, pointing elsewhere.
    Moved,
    /// At both, pointing to the same commit.
    Unchanged,
}

impl SubmodulePointer {
    /// How it changed.
    #[must_use]
    pub fn change(&self) -> PointerChange {
        match (&self.before, &self.after) {
            (None, _) => PointerChange::Added,
            (_, None) => PointerChange::Removed,
            (Some(before), Some(after)) if before == after => PointerChange::Unchanged,
            _ => PointerChange::Moved,
        }
    }
}

/// Every submodule at either end of a recipe, by path. A submodule is known by its path: one whose folder was renamed
/// is removed at the old path and added at the new one, as git's own tree diff without rename detection lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubmodulePointers(Vec<SubmodulePointer>);

impl SubmodulePointers {
    /// The submodules of `from` and `to`, paired by path, in path order. A path listed twice at one end (which a
    /// tree can't hold) counts once, its last state.
    #[must_use]
    pub fn between(from: Vec<SubmoduleState>, to: Vec<SubmoduleState>) -> Self {
        let mut by_path: BTreeMap<ProjectPath, (Option<CommitId>, Option<CommitId>)> =
            BTreeMap::new();
        for state in from {
            by_path.entry(state.path).or_default().0 = Some(state.commit);
        }
        for state in to {
            by_path.entry(state.path).or_default().1 = Some(state.commit);
        }
        Self(
            by_path
                .into_iter()
                .map(|(path, (before, after))| SubmodulePointer {
                    path,
                    before,
                    after,
                })
                .collect(),
        )
    }

    /// The submodules at `recipe`'s two ends, as version control lists each commit's.
    ///
    /// # Errors
    /// Version control's, when it can't list either end (a commit the clone hasn't).
    pub fn of(recipe: &DiffRecipe, vcs: &dyn VersionControl) -> Result<Self> {
        let at = |end: &VersionTree| -> Result<Vec<SubmoduleState>> {
            Ok(vcs
                .submodules_at(&end.rev())?
                .into_iter()
                .map(|link| SubmoduleState {
                    path: link.path,
                    commit: CommitId::new(link.commit),
                })
                .collect())
        };
        Ok(Self::between(at(&recipe.from)?, at(&recipe.to)?))
    }

    /// Every submodule, unchanged ones too, in path order.
    #[must_use]
    pub fn all(&self) -> &[SubmodulePointer] {
        &self.0
    }

    /// The submodules added, removed or moved, in path order: the ones a round lists.
    pub fn changed(&self) -> impl Iterator<Item = &SubmodulePointer> {
        self.0
            .iter()
            .filter(|pointer| pointer.change() != PointerChange::Unchanged)
    }
}

#[cfg(test)]
mod tests;
