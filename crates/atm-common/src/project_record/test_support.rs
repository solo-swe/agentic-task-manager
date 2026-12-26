use serde_json::Value;

use super::ProjectRecord;

pub(super) fn with_meta(meta: Value) -> ProjectRecord {
    assert!(meta.is_object(), "not an object: {meta}");
    let document = serde_json::Map::from_iter([
        ("meta".to_owned(), meta),
        ("tasks".to_owned(), Value::Array(Vec::new())),
    ]);
    serde_json::from_value(Value::Object(document)).expect("settings")
}

pub(super) fn record(stored: Value) -> ProjectRecord {
    serde_json::from_value(stored).expect("a record")
}

pub(super) fn meta_of(record: &ProjectRecord) -> Value {
    serde_json::to_value(record).expect("a record is JSON")["meta"].clone()
}
