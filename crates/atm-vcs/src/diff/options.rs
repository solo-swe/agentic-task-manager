//! The options that change a diff's output (ADR-018 §3): what a review's view asks version control for, the project's
//! defaults changed by the reader. A part of a recipe's key, so each one is spelled out.

use atm_common::{Error, Result};

/// How alike two files must be for a diff to call one a rename (or a copy) of the other, in percent: 0 to 100. Read
/// back (from the review cache) only through [`Similarity::percent`]'s check.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(try_from = "u8", into = "u8")]
pub struct Similarity(u8);

impl TryFrom<u8> for Similarity {
    type Error = Error;

    fn try_from(percent: u8) -> Result<Self> {
        Self::percent(percent)
    }
}

impl From<Similarity> for u8 {
    fn from(similarity: Similarity) -> Self {
        similarity.0
    }
}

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

    /// The percent it is.
    #[must_use]
    pub fn as_percent(self) -> u8 {
        self.0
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
    /// Its name, as git's `--diff-algorithm` takes it.
    #[must_use]
    pub fn name(self) -> &'static str {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_similarity_is_a_percent_from_0_to_100() {
        for percent in [0, 1, 50, 100] {
            assert_eq!(Similarity::percent(percent).unwrap().as_percent(), percent);
        }
        assert_eq!(
            Similarity::percent(101).unwrap_err().to_string(),
            "a similarity is 0 to 100 percent, not 101"
        );
    }

    /// Written as its percent, read back only through the same check
    #[test]
    fn a_similarity_is_written_as_its_percent_and_read_back_through_the_check() {
        let half = Similarity::percent(50).unwrap();
        assert_eq!(serde_json::to_string(&half).unwrap(), "50");
        assert_eq!(serde_json::from_str::<Similarity>("50").unwrap(), half);
        let refused = serde_json::from_str::<Similarity>("101").unwrap_err();
        assert!(refused.to_string().contains("not 101"), "{refused}");
    }

    #[test]
    fn each_algorithm_has_gits_name() {
        let names = [
            DiffAlgorithm::Myers,
            DiffAlgorithm::Minimal,
            DiffAlgorithm::Patience,
            DiffAlgorithm::Histogram,
        ]
        .map(DiffAlgorithm::name);
        assert_eq!(names, ["myers", "minimal", "patience", "histogram"]);
    }
}
