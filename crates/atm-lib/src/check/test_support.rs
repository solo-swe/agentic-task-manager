use atm_common::{ProjectRecord, Task, Vocabulary};
use serde_json::{Value, json};

pub(super) fn task(id: &str, fields: &Value) -> Value {
    let mut out = json!({"id": id, "name": "n", "type": "feature", "status": "todo"});
    for (key, value) in fields.as_object().into_iter().flatten() {
        out[key] = value.clone();
    }
    out
}

pub(super) fn typed_task(id: &str, fields: &Value) -> Task {
    serde_json::from_value(task(id, fields)).unwrap()
}

pub(super) fn record(meta: &Value, tasks: &Value) -> ProjectRecord {
    serde_json::from_value(json!({"meta": meta, "tasks": tasks})).unwrap()
}

pub(super) fn vocabulary(meta: &Value) -> Vocabulary {
    Vocabulary::of_record(&record(meta, &json!([]))).unwrap()
}
