use serde_json::Value;

use super::ProjectRecord;

pub(super) fn with_meta(meta: Value) -> ProjectRecord {
    assert!(meta.is_object(), "not an object: {meta}");
    ProjectRecord::of(serde_json::from_value(meta).expect("settings"), Vec::new())
}

pub(super) fn record(stored: Value) -> ProjectRecord {
    serde_json::from_value(stored).expect("a record")
}

pub(super) fn meta_of(record: &ProjectRecord) -> Value {
    serde_json::to_value(record.info()).expect("settings are JSON")
}
