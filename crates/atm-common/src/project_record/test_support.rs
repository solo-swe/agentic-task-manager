//! Records for the tests of a project's settings.

use serde_json::Value;

use super::ProjectRecord;

/// A record with these settings and no tasks.
pub(super) fn with_meta(meta: Value) -> ProjectRecord {
    assert!(meta.is_object(), "not an object: {meta}");
    ProjectRecord::of(serde_json::from_value(meta).expect("settings"), Vec::new())
}

/// A record as the task file `stored` has it.
pub(super) fn record(stored: Value) -> ProjectRecord {
    serde_json::from_value(stored).expect("a record")
}

/// The record's settings as the task file would store them.
pub(super) fn meta_of(record: &ProjectRecord) -> Value {
    serde_json::to_value(record.info()).expect("settings are JSON")
}
