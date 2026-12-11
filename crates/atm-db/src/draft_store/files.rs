//! The drafts in files of the state folder's `drafts/`, one per key, its name the key's hash (no path or name of a
//! person shows in it). A change holds the folder's lock and writes atomically, readable by its owner only.

use std::path::{Path, PathBuf};

use atm_common::home::{keyed_file_name, write_private_atomic};
use atm_common::review_draft::DraftList;
use atm_common::{Error, Result};

use super::{DraftChange, DraftKey, DraftStore};
use crate::jsongit::lock::lock;

/// The drafts' folder in the state folder.
pub const DRAFTS_FOLDER: &str = "drafts";

/// The drafts of a state folder.
#[derive(Debug, Clone)]
pub struct FileDraftStore {
    dir: PathBuf,
}

impl FileDraftStore {
    /// The drafts of the state folder `home`.
    #[must_use]
    pub fn at(home: &Path) -> Self {
        Self {
            dir: home.join(DRAFTS_FOLDER),
        }
    }

    fn file(&self, key: &DraftKey) -> PathBuf {
        self.dir.join(keyed_file_name(&key.text(), ".json"))
    }

    fn read(file: &Path) -> Result<DraftList> {
        let unreadable = |e: &dyn std::fmt::Display| {
            Error::failed(format!(
                "the drafts in {} can't be read: {e}",
                file.display()
            ))
        };
        match std::fs::read_to_string(file) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| unreadable(&e)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(DraftList::default()),
            Err(e) => Err(unreadable(&e)),
        }
    }

    fn write(file: &Path, kept: &DraftList) -> Result<()> {
        let text = serde_json::to_string_pretty(kept)
            .map_err(|e| Error::failed(format!("the drafts can't be written: {e}")))?;
        write_private_atomic(file, &text).map_err(|e| {
            Error::failed(format!(
                "the drafts in {} can't be written: {e}",
                file.display()
            ))
        })
    }
}

impl DraftStore for FileDraftStore {
    fn drafts(&self, key: &DraftKey) -> Result<DraftList> {
        Self::read(&self.file(key))
    }

    fn update(&self, key: &DraftKey, change: DraftChange<'_>) -> Result<()> {
        std::fs::create_dir_all(&self.dir)
            .map_err(|e| Error::failed(format!("{} can't be made: {e}", self.dir.display())))?;
        let _lock = lock(&self.dir, None)?;
        let file = self.file(key);
        let mut kept = Self::read(&file)?;
        change(&mut kept)?;
        Self::write(&file, &kept)
    }
}

#[cfg(test)]
mod tests;
