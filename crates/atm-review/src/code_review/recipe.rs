//! A diff a view asks for, as ADR-018 §3 describes it: two commits, the options that change the output, and a version.
//! Derived, never stored: a round stores its commit, the view its options. Its [`RecipeKey`] is the cache's key, so
//! two recipes alike in every part are the same diff, and a change of any part (or of how atm computes diffs, the
//! version) is another.

use std::fmt;
use std::num::NonZeroU32;

use atm_common::{Error, Result};

use super::CommitId;

/// How alike two files must be for a diff to call one a rename (or a copy) of the other, in percent: 0 to 100.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Similarity(u8);

impl Similarity {
    /// git's default: half the file the same.
    pub const DEFAULT: Self = Self(50);

    /// `percent` alike.
    ///
    /// # Errors
    /// `Invalid` over 100.
    pub fn percent(percent: u8) -> Result<Self> {
        if percent > 100 {
            return Err(Error::Invalid(format!(
                "a similarity is 0 to 100 percent, not {percent}"
            )));
        }
        Ok(Self(percent))
    }
}

/// Whether a diff finds renames, and at what similarity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RenameDetection {
    /// A file moved is one deleted and one added.
    Off,
    /// A file moved is a rename when at least this alike.
    Similar(Similarity),
}

/// How a diff matches lines: the same two files can give different hunks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DiffAlgorithm {
    Myers,
    Minimal,
    Patience,
    Histogram,
}

impl DiffAlgorithm {
    fn name(self) -> &'static str {
        match self {
            Self::Myers => "myers",
            Self::Minimal => "minimal",
            Self::Patience => "patience",
            Self::Histogram => "histogram",
        }
    }
}

/// How many unchanged lines a hunk shows around its change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ContextLines(pub u32);

/// What a diff says of a binary file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BinaryFiles {
    /// That it changed, nothing more.
    Listed,
    /// Its change as a binary patch.
    Patched,
}

/// The options that change a diff's output: the view's (the project's defaults, changed by the reader), never a
/// round's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DiffOptions {
    pub renames: RenameDetection,
    pub algorithm: DiffAlgorithm,
    pub context: ContextLines,
    pub binary: BinaryFiles,
}

impl Default for DiffOptions {
    /// Renames at git's default similarity, the histogram algorithm, three lines of context, binary files listed.
    fn default() -> Self {
        Self {
            renames: RenameDetection::Similar(Similarity::DEFAULT),
            algorithm: DiffAlgorithm::Histogram,
            context: ContextLines(3),
            binary: BinaryFiles::Listed,
        }
    }
}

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

/// A diff from `from` to `to`, as `options` say, computed by atm's `version`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DiffRecipe {
    pub from: CommitId,
    pub to: CommitId,
    pub options: DiffOptions,
    pub version: RecipeVersion,
}

impl DiffRecipe {
    /// The diff from `from` to `to`, as `options` say, by the version atm computes diffs by now.
    #[must_use]
    pub fn new(from: &CommitId, to: &CommitId, options: &DiffOptions) -> Self {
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
            RenameDetection::Similar(Similarity(percent)) => format!("{percent}%"),
        };
        let binary = match binary {
            BinaryFiles::Listed => "listed",
            BinaryFiles::Patched => "patched",
        };
        RecipeKey(format!(
            "v{} {}..{} renames={renames} algorithm={} context={} binary={binary}",
            self.version.0,
            self.from,
            self.to,
            algorithm.name(),
            context.0,
        ))
    }
}

/// A recipe's key in a cache: the same for two recipes alike in every part, different otherwise.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RecipeKey(String);

impl fmt::Display for RecipeKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
