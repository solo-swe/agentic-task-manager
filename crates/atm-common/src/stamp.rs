use std::path::Path;

use serde::{Serialize, Serializer};

use crate::Instant;

/// A file's size and modification time, in nanoseconds since 1970: it changes when the file is written.
///
/// Served as `[size, "nanoseconds"]`, the time as a string, which a JSON number can't hold exactly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileStamp {
    pub size: u64,
    pub modified: u128,
}

impl FileStamp {
    /// The stamp of the file at `path`, none when there is none. A file system that gives no modification time
    /// stamps it at 0: then its size alone tells a change.
    #[must_use]
    pub fn of(path: &Path) -> Option<Self> {
        let meta = std::fs::metadata(path).ok()?;
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_nanos());
        Some(Self {
            size: meta.len(),
            modified,
        })
    }

    /// When the file was last written, to the second (1970 on a file system that gives no modification time).
    #[must_use]
    pub fn modified_at(&self) -> Instant {
        Instant::from_unix_nanos(self.modified)
    }
}

impl Serialize for FileStamp {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        (self.size, self.modified.to_string()).serialize(serializer)
    }
}

/// What stored data is at, whatever keeps it (ADR-013 §1): it changes when the data does, and says nothing else. A
/// file's is made from its [`FileStamp`]; a store in memory or a database counts its writes.
///
/// Served as its text.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, specta::Type)]
#[specta(transparent)]
pub struct Revision(String);

impl Revision {
    /// A file's revision: its size and modification time.
    #[must_use]
    pub fn of_file(stamp: FileStamp) -> Self {
        Self(format!("{}-{}", stamp.size, stamp.modified))
    }

    /// A folder's revision by its files: how many there are and the latest modification time among them, in
    /// nanoseconds since 1970. It changes when one is added, removed or written (a review folder's, ATM-606).
    #[must_use]
    pub fn of_folder(files: u64, latest: u128) -> Self {
        Self(format!("{files}-{latest}"))
    }

    /// The revision of what `text` is: it changes whenever the text does, even two writes of the same size within one
    /// tick of a file's clock, as a check that nothing changed since needs.
    #[must_use]
    pub fn of_text(text: &str) -> Self {
        Self(crate::sha1::sha1_hex(text.as_bytes())[..16].to_string())
    }

    /// The revision a client gave back, as it was served (an `If-Match`, an app command's argument): one no store is
    /// at is no store's, so a change naming it is refused.
    #[must_use]
    pub fn from_client(text: &str) -> Self {
        Self(text.to_string())
    }

    /// The revision a store that counts its writes is at.
    #[must_use]
    pub fn counted(writes: u64) -> Self {
        Self(writes.to_string())
    }
}

/// Where a store's data stands, as only the store that gave it reads it: what changed since is asked for after it.
///
/// Served as its text.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, serde::Deserialize, specta::Type)]
#[serde(transparent)]
#[specta(transparent)]
pub struct ChangeCursor(String);

impl ChangeCursor {
    /// The cursor `text` writes, as its store wrote it or a client gave it back.
    #[must_use]
    pub fn of_text(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests;
