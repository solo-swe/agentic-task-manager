//! Where a user's undo list is kept (ATM-1244): one per user, in their state folder, never in a project, so it is the
//! same for every store. The store keeps its text only; what the list holds and how it reads is atm-lib's (undo is a
//! UX construct of atm's, not a database operation).
//!
//! Its backends: a file in the state folder ([`FileUndoStore`]) and memory ([`MemoryUndoStore`], for tests).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use atm_common::home::{ensure_home, write_private_atomic};
use atm_common::{Error, PathText, Result};

use crate::jsongit::lock::lock;

/// A change of the undo list's text: it gets the text kept (empty with none), and gives the text to keep or refuses.
pub type UndoChange<'a> = &'a mut dyn FnMut(&str) -> Result<String>;

/// A user's undo list, kept somewhere, as text.
pub trait UndoStore: Send + Sync {
    /// The text kept: empty with none.
    fn text(&self) -> String;

    /// Change the text in one step no other change interleaves with.
    ///
    /// # Errors
    /// What `change` refuses, nothing kept then; the store can't be written.
    fn update(&self, change: UndoChange<'_>) -> Result<()>;
}

/// The undo list's file in the state folder.
pub const UNDO_FILE: &str = "undo.json";

/// The undo list of a state folder, in its file: a change holds the state folder's lock and writes atomically, readable
/// by its owner only; a read takes no lock.
#[derive(Debug, Clone)]
pub struct FileUndoStore {
    home: PathBuf,
}

impl FileUndoStore {
    /// The undo list of the state folder `home`.
    #[must_use]
    pub fn at(home: &Path) -> Self {
        Self {
            home: home.to_path_buf(),
        }
    }
}

impl UndoStore for FileUndoStore {
    fn text(&self) -> String {
        std::fs::read_to_string(self.home.join(UNDO_FILE)).unwrap_or_default()
    }

    fn update(&self, change: UndoChange<'_>) -> Result<()> {
        ensure_home(&self.home)
            .map_err(|e| Error::failed(format!("{}: {e}", self.home.shown())))?;
        let guard = lock(&self.home, None)?;
        let text = change(&self.text())?;
        let file = self.home.join(UNDO_FILE);
        write_private_atomic(&file, &text)
            .map_err(|e| Error::failed(format!("{}: {e}", file.shown())))?;
        drop(guard);
        Ok(())
    }
}

/// The undo list kept in memory, as the text its file would have: a test's, and a runtime's that keeps nothing.
#[derive(Debug, Default)]
pub struct MemoryUndoStore {
    text: Mutex<String>,
}

impl UndoStore for MemoryUndoStore {
    fn text(&self) -> String {
        self.text
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn update(&self, change: UndoChange<'_>) -> Result<()> {
        let mut current = self.text.lock().unwrap_or_else(PoisonError::into_inner);
        *current = change(&current)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
