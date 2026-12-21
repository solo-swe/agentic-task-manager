//! A diff a view asks for, as ADR-018 §3 describes it: two commits, the options that change the output, and a version.
//! Derived, never stored: a round stores its commit, the view its options. Its [`RecipeKey`] is the cache's key, so
//! two recipes alike in every part are the same diff, and a change of any part (or of how atm computes diffs, the
//! version) is another.

use std::fmt;
use std::num::NonZeroU32;

use atm_common::ObjectId;
use atm_vcs::{BinaryFiles, DiffOptions, RenameDetection, Rev};

use super::CommitId;

/// How atm computes a diff from a recipe: when that changes, every recipe is another, and nothing cached before it is
/// read again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RecipeVersion(NonZeroU32);

impl RecipeVersion {
    /// The version atm computes diffs by now.
    pub const CURRENT: Self = Self(NonZeroU32::MIN);

    /// Version `n`; none for 0.
    #[must_use]
    pub fn new(n: u32) -> Option<Self> {
        NonZeroU32::new(n).map(Self)
    }
}

/// A version's files as git holds them: a commit, or, for a round that named no commit (a review from before rounds
/// were commits, CR-520), the tree its stored change makes on its base. Both are content-addressed, so the same files
/// are the same tree whenever it is made.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum VersionTree {
    Commit(CommitId),
    Tree(ObjectId),
}

impl VersionTree {
    /// The revision version control reads its files by.
    #[must_use]
    pub fn rev(&self) -> Rev {
        match self {
            Self::Commit(commit) => commit.rev(),
            Self::Tree(tree) => Rev::of(tree),
        }
    }

    /// Its commit: none for a tree, which has no history to blame.
    #[must_use]
    pub fn commit(&self) -> Option<&CommitId> {
        match self {
            Self::Commit(commit) => Some(commit),
            Self::Tree(_) => None,
        }
    }
}

impl fmt::Display for VersionTree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Commit(commit) => commit.fmt(f),
            Self::Tree(tree) => tree.fmt(f),
        }
    }
}

/// A diff from `from` to `to`, as `options` say, computed by atm's `version`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DiffRecipe {
    pub from: VersionTree,
    pub to: VersionTree,
    pub options: DiffOptions,
    pub version: RecipeVersion,
}

impl DiffRecipe {
    /// The diff from `from` to `to`, as `options` say, by the version atm computes diffs by now.
    #[must_use]
    pub fn new(from: &VersionTree, to: &VersionTree, options: &DiffOptions) -> Self {
        Self {
            from: from.clone(),
            to: to.clone(),
            options: *options,
            version: RecipeVersion::CURRENT,
        }
    }

    /// Its key in a cache: every part of it, written out.
    #[must_use]
    pub fn key(&self) -> RecipeKey {
        let DiffOptions {
            renames,
            algorithm,
            context,
            binary,
        } = self.options;
        let renames = match renames {
            RenameDetection::Off => "off".to_string(),
            RenameDetection::Similar(similarity) => similarity.as_percent().to_string(),
        };
        let binary = match binary {
            BinaryFiles::Listed => "listed",
            BinaryFiles::Patched => "patched",
        };
        RecipeKey(format!(
            "v{}-{}-{}-renames{renames}-{}-context{}-binary{binary}",
            self.version.0,
            self.from,
            self.to,
            algorithm.name(),
            context.0,
        ))
    }
}

/// A recipe's key in a cache: the same for two recipes alike in every part, different otherwise; only letters, digits
/// and `-`, so it names a file on every system.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RecipeKey(String);

impl fmt::Display for RecipeKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
