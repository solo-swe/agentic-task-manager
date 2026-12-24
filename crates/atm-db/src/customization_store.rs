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

    /// Change the record in one step no other change interleaves with, if it is still at `base`, the revision the
    /// change was made from (whatever it is at without one): the revision it is at afterwards.
    ///
    /// # Errors
    /// `Conflict` when it is no longer at `base`; what `change` refuses; nothing kept then. The store can't be
    /// written.
    fn update(&self, base: Option<&Revision>, change: CustomizationChange<'_>) -> Result<Revision>;
}

pub(crate) fn record_of(text: &str) -> CustomizationRecord {
    CustomizationRecord::of_text(text)
}

pub(crate) fn next_text(
    text: &str,
    base: Option<&Revision>,
    change: CustomizationChange<'_>,
) -> Result<String> {
    if base.is_some_and(|base| *base != Revision::of_text(text)) {
        return Err(Error::Conflict(
            "the customization changed since it was read (in another window?): read it again, then change it".into(),
        ));
    }
    let mut record = record_of(text);
    change(&mut record)?;
    Ok(record.to_text())
}

#[cfg(test)]
mod tests;
