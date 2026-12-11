//! The user's customization (docs/ui-simplification-design.md §5, §6; ATM-903), as the front ends read and change it:
//! the service for the web app (`api/v1/customization`), the app through its command. Each view is served whole,
//! resolved against this atm's tabs, with the revision it is at; a change names the revision it was made from, so one
//! from a copy another window has changed since is refused, not written over it.

use atm_common::{Customization, Result, Revision};
use serde::Serialize;

use crate::AtmRuntime;

/// The customization, and the revision it is at: what a change names to be kept only over it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CustomizationSnapshot {
    pub customization: Customization,
    pub revision: Revision,
}

impl AtmRuntime {
    /// The user's customization: the defaults while they have none.
    #[must_use]
    pub fn customization(&self) -> CustomizationSnapshot {
        let (record, revision) = self.customization_store().customization();
        CustomizationSnapshot {
            customization: record.customization(),
            revision,
        }
    }

    /// Keep `customization` as the user's, if what is kept is still at `expected` (whatever it is at without one); what
    /// a newer atm kept beside it stays.
    ///
    /// # Errors
    /// `Invalid` for a view that can't be kept (a tab this atm hasn't, one twice, none shown), `Conflict` when it has
    /// changed since `expected`; nothing kept then. The store's.
    pub fn customize(
        &self,
        customization: &Customization,
        expected: Option<&Revision>,
    ) -> Result<CustomizationSnapshot> {
        // Served as it reads back, resolved, from the record written: another change may follow it at once
        let mut kept = customization.clone();
        let revision = self.customization_store().update(expected, &mut |record| {
            record.set(customization)?;
            kept = record.customization();
            Ok(())
        })?;
        Ok(CustomizationSnapshot {
            customization: kept,
            revision,
        })
    }
}

#[cfg(test)]
mod tests;
