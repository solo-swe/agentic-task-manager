//! The project's settings in `meta` (the Python atm's `lib/settings.py` and `lib/code.py`'s workflow): set up with
//! `atm db init` ([`init`]), the workflow (direct or pull-request, docs/v4/skills-and-workflows.md §1, [`workflow`]),
//! the logo ([`logo`]), the project's short name ([`key`]) and its vocabularies' entries renamed ([`vocab`]). Each
//! change is one change of the store.

mod init;
mod key;
mod logo;
mod vocab;
mod workflow;

pub use init::{ProjectSetup, ensure_project_id, init_meta, set_up_project};
pub use key::{KeySet, set_project_key};
pub use logo::{get_logo, set_logo, unset_logo};
pub use vocab::{RenamedTerm, VocabList, rename_term};
pub use workflow::{WorkflowChange, get_workflow, set_workflow};

use serde_json::{Map, Value, json};

fn meta_of(document: &Value) -> Map<String, Value> {
    document
        .get("meta")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// The document's `meta`, made an object first when it isn't one.
fn meta_mut(document: &mut Value) -> &mut Map<String, Value> {
    if !document.get("meta").is_some_and(Value::is_object) {
        document["meta"] = json!({});
    }
    document["meta"]
        .as_object_mut()
        .expect("made an object just above")
}

#[cfg(test)]
mod test_support;
