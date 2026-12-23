//! The user's customization (docs/ui-simplification-design.md §5, §6; ATM-903), as the front ends read and change it:
//! the service for the web app (`api/v1/customization`), the app through its command. Each view is served whole,
//! resolved against this atm's tabs, with the revision it is at; a change names the revision it was made from, so one
//! from a copy another window has changed since is refused, not written over it.

use atm_common::{Customization, Result, Revision};
use serde::Serialize;

use crate::AtmRuntime;

/// The customization, and the revision it is at: what a change names to be kept only over it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct CustomizationSnapshot {
    pub customization: Customization,
    pub revision: Revision,
    /// Whether the user has kept one (ATM-961): without, `customization` is the defaults, and a page that has the
    /// user's preferences from before customization starts them with everything shown (docs/ui-simplification-design.md
    /// §7)
    pub kept: bool,
}

/// `api/v1/customization`'s body: the customization and whether the user has kept one, its revision the `ETag`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct CustomizationAnswer {
    pub customization: Customization,
    pub kept: bool,
}

impl From<CustomizationSnapshot> for CustomizationAnswer {
    fn from(snapshot: CustomizationSnapshot) -> Self {
        Self {
            customization: snapshot.customization,
            kept: snapshot.kept,
        }
    }
}

impl AtmRuntime {
    /// The user's customization: the defaults while they have none.
    #[must_use]
    pub fn customization(&self) -> CustomizationSnapshot {
        let (record, revision) = self.customization_store().customization();
        CustomizationSnapshot {
            customization: record.customization(),
            revision,
            kept: record.keeps_any(),
        }
    }

    /// Keep `customization` as the user's, if what is kept is still at `base`, the revision it was made from (whatever
    /// it is at without one); what a newer atm kept beside it stays.
    ///
    /// # Errors
    /// `Invalid` for a view that can't be kept (a tab this atm hasn't, one twice, none shown), `Conflict` when it has
    /// changed since `base`; nothing kept then. The store's.
    pub fn customize(
        &self,
        customization: &Customization,
        base: Option<&Revision>,
    ) -> Result<CustomizationSnapshot> {
        // Served as the record written reads back: another change may follow it at once
        let mut answer = customization.clone();
        let revision = self.customization_store().update(base, &mut |record| {
            record.set(customization)?;
            answer = record.customization();
            Ok(())
        })?;
        Ok(CustomizationSnapshot {
            customization: answer,
            revision,
            kept: true,
        })
    }
}

#[cfg(test)]
mod tests;
