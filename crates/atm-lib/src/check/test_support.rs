//! What the checks' tests share: a well-formed task to vary, a record of tasks, and the project's vocabularies from a
//! `meta`.

use atm_common::{ProjectRecord, Task, Vocabulary};
use serde_json::{Value, json};

/// A well-formed task, with `fields` over it
pub(super) fn task(id: &str, fields: &Value) -> Value {
    let mut out = json!({"id": id, "name": "n", "type": "feature", "status": "todo"});
    for (key, value) in fields.as_object().into_iter().flatten() {
        out[key] = value.clone();
    }
    out
}

/// [`task`] read typed, as the checks take it
pub(super) fn typed_task(id: &str, fields: &Value) -> Task {
    serde_json::from_value(task(id, fields)).unwrap()
}

/// The record of a task file with this `meta` and these tasks
pub(super) fn record(meta: &Value, tasks: &Value) -> ProjectRecord {
    serde_json::from_value(json!({"meta": meta, "tasks": tasks})).unwrap()
}

/// The vocabularies of a project with this `meta`
pub(super) fn vocabulary(meta: &Value) -> Vocabulary {
    Vocabulary::of_record(&record(meta, &json!([]))).unwrap()
}
