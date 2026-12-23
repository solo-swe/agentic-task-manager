//! How much room data takes where it is kept: a store's task data, a task as one line of JSON.

use serde::Serialize;

/// Served as a plain number of bytes. Made where a size is measured (a file's length, a text's), and compared, added
/// and shown as itself, so a size never mixes with a count of tasks or a number of kilobytes.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, specta::Type,
)]
#[serde(transparent)]
pub struct ByteCount(u64);

impl ByteCount {
    #[must_use]
    pub const fn new(bytes: u64) -> Self {
        Self(bytes)
    }

    /// The size of `text` as stored: its UTF-8 bytes.
    #[must_use]
    pub fn of_text(text: &str) -> Self {
        Self(u64::try_from(text.len()).unwrap_or(u64::MAX))
    }

    /// The size of the file at `path`; none for no file there, or a folder.
    #[must_use]
    pub fn of_file(path: &std::path::Path) -> Self {
        Self(
            std::fs::metadata(path)
                .ok()
                .filter(std::fs::Metadata::is_file)
                .map_or(0, |m| m.len()),
        )
    }

    #[must_use]
    pub const fn bytes(self) -> u64 {
        self.0
    }

    /// Whole kilobytes, rounded down: the unit atm's reports show a size in.
    #[must_use]
    pub const fn kilobytes(self) -> u64 {
        self.0 / 1024
    }

    /// Whole megabytes (10^6 bytes), rounded down: the unit a limit is said in.
    #[must_use]
    pub const fn megabytes(self) -> u64 {
        self.0 / 1_000_000
    }

    /// One byte more, for a size just past a limit; the largest stays the largest.
    #[must_use]
    pub const fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }
}

/// As atm says a size: `1.2 MB` (of 2^20 bytes), or `512 KB` below that.
impl std::fmt::Display for ByteCount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.0 >= 1_048_576 {
            #[allow(clippy::cast_precision_loss)] // reason: one decimal of megabytes
            let mb = self.0 as f64 / 1_048_576.0;
            write!(f, "{mb:.1} MB")
        } else {
            write!(f, "{} KB", self.kilobytes())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ByteCount;
    use crate::test_dir::TestDir;

    #[test]
    fn a_size_is_shown_in_kilobytes_below_a_megabyte_and_in_megabytes_from_one() {
        let cases = [
            (0, "0 KB"),
            (2047, "1 KB"),
            (1_048_575, "1023 KB"),
            (1_048_576, "1.0 MB"),
            (3 * 1_048_576 / 2, "1.5 MB"),
        ];
        for (bytes, shown) in cases {
            assert_eq!(ByteCount::new(bytes).to_string(), shown, "{bytes}");
        }
        assert_eq!(ByteCount::new(2047).kilobytes(), 1);
        assert_eq!(ByteCount::new(100_999_999).megabytes(), 100);
    }

    #[test]
    fn a_size_is_measured_from_text_or_a_file_and_served_as_a_number() {
        assert_eq!(ByteCount::of_text("é"), ByteCount::new(2));
        let dir = TestDir::new();
        let file = dir.path().join("a.json");
        assert_eq!(ByteCount::of_file(&file), ByteCount::new(0), "no file");
        std::fs::write(&file, "{}\n").unwrap();
        assert_eq!(ByteCount::of_file(&file), ByteCount::new(3));
        assert_eq!(
            ByteCount::of_file(dir.path()),
            ByteCount::new(0),
            "a folder"
        );
        assert_eq!(serde_json::to_string(&ByteCount::new(3)).unwrap(), "3");
        assert!(ByteCount::new(3) < ByteCount::new(3).next());
        assert_eq!(ByteCount::new(u64::MAX).next(), ByteCount::new(u64::MAX));
    }
}
