//! The customization in memory, as its file would have it: a test's, and a runtime's that keeps nothing.

use std::sync::{Mutex, PoisonError};

use atm_common::{CustomizationRecord, Result, Revision};

use super::{CustomizationChange, CustomizationStore, changed, record_of};

/// The customization kept in memory, as the text its file would have.
#[derive(Debug, Default)]
pub struct MemoryCustomizationStore {
    text: Mutex<String>,
}

impl MemoryCustomizationStore {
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

impl CustomizationStore for MemoryCustomizationStore {
    fn customization(&self) -> (CustomizationRecord, Revision) {
        let text = self.text();
        (record_of(&text), Revision::of_text(&text))
    }

    fn update(
        &self,
        expected: Option<&Revision>,
        change: CustomizationChange<'_>,
    ) -> Result<Revision> {
        let mut kept = self.text.lock().unwrap_or_else(PoisonError::into_inner);
        let text = changed(&kept, expected, change)?;
        let revision = Revision::of_text(&text);
        *kept = text;
        Ok(revision)
    }
}
