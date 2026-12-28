/// Which state of a record a store gave when it was read, for a write to name: the store refuses a write whose record
/// moved since in a way the write would undo. Its text is the store's own, read only by the store that gave it.
///
/// It says when a record was read, not what it holds: two records are the same value whatever versions they were read
/// at, so any two versions are equal, and a record compares by its fields alone.
#[derive(Debug, Clone)]
pub struct RecordVersion(String);

impl RecordVersion {
    /// The version a store writes as `text`.
    #[must_use]
    pub fn of_text(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// The text the store that gave it reads back.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl PartialEq for RecordVersion {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct VersionSlot(Option<RecordVersion>);

impl VersionSlot {
    pub(crate) fn get(&self) -> Option<&RecordVersion> {
        self.0.as_ref()
    }

    pub(crate) fn set(&mut self, version: Option<RecordVersion>) {
        self.0 = version;
    }
}

impl PartialEq for VersionSlot {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{RecordVersion, VersionSlot};

    #[test]
    fn a_version_keeps_its_text_and_never_tells_two_records_apart() {
        let one = RecordVersion::of_text("7:12");
        assert_eq!(one.as_str(), "7:12");
        assert_eq!(one, RecordVersion::of_text("9:1"));
        let mut slot = VersionSlot::default();
        assert_eq!(slot.get(), None);
        slot.set(Some(one));
        assert_eq!(slot.get().map(RecordVersion::as_str), Some("7:12"));
        assert_eq!(
            slot,
            VersionSlot::default(),
            "read at a version or at none, the same"
        );
    }
}
