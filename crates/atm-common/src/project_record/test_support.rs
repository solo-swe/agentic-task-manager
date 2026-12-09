//! Records for the tests of a project's settings.

use serde_json::Value;

use super::ProjectRecord;

/// A record with these settings and no tasks.
pub(super) fn with_meta(meta: Value) -> ProjectRecord {
    match meta {
        Value::Object(settings) => ProjectRecord::of(settings, Vec::new()),
        other => panic!("not an object: {other}"),
    }
}
