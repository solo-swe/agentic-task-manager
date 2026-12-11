//! The customization in a file of the state folder, `customization.json` (ADR-003 §1's folder, beside the workspaces).
//! A change holds the state folder's lock and writes atomically, readable by its owner only; a read takes no lock.

use std::path::{Path, PathBuf};

use atm_common::home::{ensure_home, write_private_atomic};
use atm_common::{CustomizationRecord, Error, PathText, Result, Revision};

use super::{CustomizationChange, CustomizationStore, changed, record_of};
use crate::jsongit::lock::lock;

/// The customization's file in the state folder.
pub const CUSTOMIZATION_FILE: &str = "customization.json";

/// The customization of a state folder.
#[derive(Debug, Clone)]
pub struct FileCustomizationStore {
    home: PathBuf,
}

impl FileCustomizationStore {
    /// The customization of the state folder `home`.
    #[must_use]
    pub fn at(home: &Path) -> Self {
        Self {
            home: home.to_path_buf(),
        }
    }

    fn file(&self) -> PathBuf {
        self.home.join(CUSTOMIZATION_FILE)
    }

    /// The file's text: none when there is no file, or it can't be read.
    fn text(&self) -> String {
        std::fs::read_to_string(self.file()).unwrap_or_default()
    }
}

impl CustomizationStore for FileCustomizationStore {
    fn customization(&self) -> (CustomizationRecord, Revision) {
        let text = self.text();
        (record_of(&text), Revision::of_text(&text))
    }

    fn update(
        &self,
        expected: Option<&Revision>,
        change: CustomizationChange<'_>,
    ) -> Result<Revision> {
        let failed = |e: std::io::Error| Error::failed(format!("{}: {e}", self.home.shown()));
        ensure_home(&self.home).map_err(failed)?;
        let held = lock(&self.home, None)?;
        let text = changed(&self.text(), expected, change)?;
        let file = self.file();
        write_private_atomic(&file, &text)
            .map_err(|e| Error::failed(format!("{}: {e}", file.shown())))?;
        drop(held);
        Ok(Revision::of_text(&text))
    }
}

#[cfg(test)]
mod tests;
