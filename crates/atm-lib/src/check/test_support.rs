//! What the checks' tests share: a well-formed task to vary, and the project's vocabularies from a `meta`.

use atm_common::{Task, Vocabulary};
use serde_json::{Value, json};

/// A well-formed task, with `fields` over it
pub(super) fn task(id: &str, fields: &Value) -> Value {
    let mut out = json!({"id": id, "name": "n", "type": "feature", "status": "todo"});
    for (key, value) in fields.as_object().into_iter().flatten() {
        out[key] = value.clone();
    }
    out
}

/// [`task`] as the object the checks take
pub(super) fn task_object(id: &str, fields: &Value) -> Task {
    task(id, fields).as_object().unwrap().clone()
}

/// The vocabularies of a project with this `meta`
pub(super) fn vocabulary(meta: &Value) -> Vocabulary {
    Vocabulary::of_document(&json!({"meta": meta, "tasks": []})).unwrap()
}
