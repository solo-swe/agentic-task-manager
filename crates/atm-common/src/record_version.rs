/// Which state of a record a store gave when it was read, for a write to name: the store refuses a write whose record
/// moved since in a way the write would undo. Its text is the store's own, read only by the store that gave it.
///
/// It says when a record was read, not what it holds: two records are the same value whatever versions they were read
/// at, so any two versions are equal, and a record compares by its fields alone.
#[derive(Debug, Clone)]
pub struct RecordVersion(String);

impl RecordVersion {
    /// The field a store's read puts the version in, beside the record's fields, for the record to read with them. A
    /// record never writes it: a version arrives only with what was read.
    pub const READ_FIELD: &'static str = "read_version";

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
}

impl<'de> serde::Deserialize<'de> for VersionSlot {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Self(
            crate::json_record::lenient::<D, String>(deserializer)?.map(RecordVersion),
        ))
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
        let one = RecordVersion("7:12".into());
        assert_eq!(one.as_str(), "7:12");
        assert_eq!(one, RecordVersion("9:1".into()));
        assert_eq!(VersionSlot::default().get(), None);
        let slot: VersionSlot = serde_json::from_value(serde_json::json!("7:12")).unwrap();
        assert_eq!(slot.get().map(RecordVersion::as_str), Some("7:12"));
        assert_eq!(
            slot,
            VersionSlot::default(),
            "read at a version or at none, the same"
        );
    }

    #[test]
    fn a_version_that_is_not_a_text_reads_as_none() {
        for value in [
            serde_json::json!(7),
            serde_json::json!(null),
            serde_json::json!({}),
        ] {
            let slot: VersionSlot = serde_json::from_value(value.clone()).unwrap();
            assert_eq!(slot.get().map(RecordVersion::as_str), None, "{value}");
        }
    }

    #[test]
    fn each_record_reads_its_version_from_the_read_field_and_never_writes_it() {
        let read =
            serde_json::json!({ "id": "s1", "name": "One", RecordVersion::READ_FIELD: "7:12" });
        let task: crate::Task = serde_json::from_value(read.clone()).unwrap();
        let project: crate::Project = serde_json::from_value(read.clone()).unwrap();
        let sprint: crate::Sprint = serde_json::from_value(read.clone()).unwrap();
        let release: crate::Release = serde_json::from_value(read).unwrap();
        let versions = [
            task.version(),
            project.version(),
            sprint.version(),
            release.version(),
        ];
        assert_eq!(
            versions.map(|v| v.map(RecordVersion::as_str)),
            [Some("7:12"); 4]
        );
        for written in [
            serde_json::to_value(&task).unwrap(),
            serde_json::to_value(&project).unwrap(),
            serde_json::to_value(&sprint).unwrap(),
            serde_json::to_value(&release).unwrap(),
        ] {
            assert_eq!(written.get(RecordVersion::READ_FIELD), None, "{written}");
        }
    }
}
