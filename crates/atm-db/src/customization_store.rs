//! Where a user's customization is kept (docs/ui-simplification-design.md §6, ATM-903): one per user, beside their
//! workspaces, never in a project. A [`CustomizationStore`] holds that record only; what it may be and how it reads is
//! atm-common's [`CustomizationRecord`], and which part a front end changes is atm-lib's.
//!
//! Its backends: a file in the state folder ([`FileCustomizationStore`]) and memory ([`MemoryCustomizationStore`], for
//! tests). Both are at the revision of the text they keep, so a change made from a copy that is no longer the kept one
//! (two windows, each changing what it read) is refused, never written over the other.

use atm_common::json_text::to_json;
use atm_common::{CustomizationRecord, Error, Result, Revision};

mod files;
mod memory;

pub use files::FileCustomizationStore;
pub use memory::MemoryCustomizationStore;

/// A change of the customization: it gets the record kept, and changes it or refuses.
pub type CustomizationChange<'a> = &'a mut dyn FnMut(&mut CustomizationRecord) -> Result<()>;

/// A user's customization, kept somewhere (docs/ui-simplification-design.md §6).
pub trait CustomizationStore: Send + Sync {
    /// The record kept, and its revision: with nothing kept, the empty record, at the revision of no text.
    fn customization(&self) -> (CustomizationRecord, Revision);

    /// Change the record in one step no other change interleaves with, if it is still at `expected` (whatever it is at
    /// without one): the revision it is at afterwards.
    ///
    /// # Errors
    /// `Conflict` when it is no longer at `expected`; what `change` refuses; nothing kept then. The store can't be
    /// written.
    fn update(
        &self,
        expected: Option<&Revision>,
        change: CustomizationChange<'_>,
    ) -> Result<Revision>;
}

/// The record `text` keeps: the empty one when there is none, or it isn't one (read as missing, replaced by the next
/// change).
pub(crate) fn record_of(text: &str) -> CustomizationRecord {
    serde_json::from_str(text).unwrap_or_default()
}

/// `text` changed by `change` if it is still at `expected`: the new text.
///
/// # Errors
/// As [`CustomizationStore::update`], but the store's.
pub(crate) fn changed(
    text: &str,
    expected: Option<&Revision>,
    change: CustomizationChange<'_>,
) -> Result<String> {
    if expected.is_some_and(|expected| *expected != Revision::of_text(text)) {
        return Err(Error::Conflict(
            "the customization changed since it was read (in another window?): read it again, then change it".into(),
        ));
    }
    let mut record = record_of(text);
    change(&mut record)?;
    Ok(to_json(&record) + "\n")
}

#[cfg(test)]
mod tests;
