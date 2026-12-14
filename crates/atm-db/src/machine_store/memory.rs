//! The machines in memory, as their file would have them: a test's, and a runtime's that keeps nothing.

use std::sync::{Mutex, PoisonError};

use atm_common::{MachinesRecord, Result};

use super::{MachineStore, MachinesChange, next_text};

/// The machines kept in memory, as the text their file would have.
#[derive(Debug, Default)]
pub struct MemoryMachineStore {
    text: Mutex<String>,
}

impl MemoryMachineStore {
    /// One keeping `text`, as a file would (a test's record that isn't one, or one a newer atm wrote).
    #[must_use]
    pub fn of_text(text: &str) -> Self {
        Self {
            text: Mutex::new(text.to_string()),
        }
    }

    /// The text it keeps, as its file would have it.
    #[must_use]
    pub fn text(&self) -> String {
        self.text
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl MachineStore for MemoryMachineStore {
    fn machines(&self) -> MachinesRecord {
        MachinesRecord::of_text(&self.text())
    }

    fn update(&self, change: MachinesChange<'_>) -> Result<()> {
        let mut current = self.text.lock().unwrap_or_else(PoisonError::into_inner);
        *current = next_text(&current, change)?;
        Ok(())
    }
}
