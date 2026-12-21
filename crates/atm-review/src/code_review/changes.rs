//! A recipe's changes (ADR-018 §4.2): the files it changes, each submodule's own changes listed under its path, as the
//! net change from `from` to `to`, as for any file. A submodule added lists every file in it as added, one removed every
//! file as removed; one this clone can't walk (not checked out, or without either commit) lists its pointer's change
//! only, which the view says.

use atm_common::{ProjectPath, Result};
use atm_vcs::{DiffOptions, FileChange, Rev, VersionControl};

use super::{
    CommitId, DiffRecipe, SubmodulePointer, SubmodulePointers, SubmoduleState, VersionTree,
};

/// One entry of a recipe's changes.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundChange {
    /// A file of the project's, or of a submodule walked, its paths from the project's root.
    File(FileChange),
    /// A submodule this clone can't walk: its pointer's change only, its path from the project's root.
    Pointer(SubmodulePointer),
}

/// The changes `recipe` makes: the project's files first, then each submodule added, removed or moved, in path order,
/// its own changes walked the same way (a submodule in a submodule too).
///
/// # Errors
/// Version control's, when it can't read either end of the project's own diff (a commit the clone hasn't).
pub fn changes(recipe: &DiffRecipe, vcs: &dyn VersionControl) -> Result<Vec<RoundChange>> {
    let mut out = Vec::new();
    walk(
        vcs,
        (Some(&recipe.from), Some(&recipe.to)),
        recipe.options,
        &mut |_, change| {
            out.push(change);
            Ok(())
        },
    )?;
    Ok(out)
}

/// The two ends a change was found between, in the version control it was found in: the recipe's own, or a walked
/// submodule's commits (an end it hasn't: none, the empty tree).
pub(super) struct ChangeSource<'a> {
    pub(super) vcs: &'a dyn VersionControl,
    pub(super) before: Option<&'a VersionTree>,
    pub(super) after: Option<&'a VersionTree>,
}

/// Each change between `ends` in `vcs` (an end it lacks: the empty tree) told to `found`, with where it was found.
/// Version control shows a submodule's files from the project's root; its submodules' paths are its own, put under its
/// folder here.
pub(super) fn walk(
    vcs: &dyn VersionControl,
    (before, after): (Option<&VersionTree>, Option<&VersionTree>),
    options: DiffOptions,
    found: &mut dyn FnMut(&ChangeSource, RoundChange) -> Result<()>,
) -> Result<()> {
    let source = ChangeSource { vcs, before, after };
    let end = |tree: Option<&VersionTree>| -> Result<Rev> {
        match tree {
            Some(tree) => Ok(tree.rev()),
            None => Ok(Rev::of(&vcs.empty_tree()?)),
        }
    };
    for file in vcs.file_changes(&end(before)?, &end(after)?, &options)? {
        found(&source, RoundChange::File(file))?;
    }
    let folder = vcs
        .shown_folder()
        .map(|f| ProjectPath::parse(&f))
        .transpose()?;
    let pointers = SubmodulePointers::between(states(vcs, before)?, states(vcs, after)?);
    for pointer in pointers.changed() {
        // A submodule's ends are always its commits
        let before = pointer.before.clone().map(VersionTree::Commit);
        let after = pointer.after.clone().map(VersionTree::Commit);
        let ends = (before.as_ref(), after.as_ref());
        if let Some(sub) = vcs.submodule_at(pointer.path.as_str())
            && holds(&*sub, ends)
        {
            walk(&*sub, ends, options, found)?;
            continue;
        }
        let moved = SubmodulePointer {
            path: folder
                .as_ref()
                .map_or_else(|| pointer.path.clone(), |f| f.join(&pointer.path)),
            before: pointer.before.clone(),
            after: pointer.after.clone(),
        };
        found(&source, RoundChange::Pointer(moved))?;
    }
    Ok(())
}

/// The submodules at `tree`; none for an end that isn't there (the empty tree holds none).
fn states(vcs: &dyn VersionControl, tree: Option<&VersionTree>) -> Result<Vec<SubmoduleState>> {
    let Some(tree) = tree else {
        return Ok(Vec::new());
    };
    Ok(vcs
        .submodules_at(&tree.rev())?
        .into_iter()
        .map(|link| SubmoduleState {
            path: link.path,
            commit: CommitId::new(link.commit),
        })
        .collect())
}

/// Whether `vcs` holds each end that is there: a submodule fetched without them can't be walked.
fn holds(
    vcs: &dyn VersionControl,
    (before, after): (Option<&VersionTree>, Option<&VersionTree>),
) -> bool {
    [before, after]
        .into_iter()
        .flatten()
        .all(|tree| vcs.resolve(&tree.rev()).is_some())
}

#[cfg(test)]
mod tests;
