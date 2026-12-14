//! The machines in a file of the state folder, `machines.json` (ADR-003 §1's folder, beside the workspaces). A change
//! holds the state folder's lock and writes atomically, readable by its owner only; a read takes no lock.

use std::path::{Path, PathBuf};

use atm_common::home::{ensure_home, write_private_atomic};
use atm_common::{Error, MachinesRecord, PathText, Result};

use super::{MachineStore, MachinesChange, next_text};
use crate::jsongit::lock::lock;

/// The machines' file in the state folder.
pub const MACHINES_FILE: &str = "machines.json";

/// The machines of a state folder.
#[derive(Debug, Clone)]
pub struct FileMachineStore {
    home: PathBuf,
}

impl FileMachineStore {
    /// The machines of the state folder `home`.
    #[must_use]
    pub fn at(home: &Path) -> Self {
        Self {
            home: home.to_path_buf(),
        }
    }

    fn file(&self) -> PathBuf {
        self.home.join(MACHINES_FILE)
    }

    /// The file's text: none when there is no file, or it can't be read.
    fn text(&self) -> String {
        std::fs::read_to_string(self.file()).unwrap_or_default()
    }
}

impl MachineStore for FileMachineStore {
    fn machines(&self) -> MachinesRecord {
        MachinesRecord::of_text(&self.text())
    }

    fn update(&self, change: MachinesChange<'_>) -> Result<()> {
        ensure_home(&self.home)
            .map_err(|e| Error::failed(format!("{}: {e}", self.home.shown())))?;
        let guard = lock(&self.home, None)?;
        let text = next_text(&self.text(), change)?;
        let file = self.file();
        write_private_atomic(&file, &text)
            .map_err(|e| Error::failed(format!("{}: {e}", file.shown())))?;
        drop(guard);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
