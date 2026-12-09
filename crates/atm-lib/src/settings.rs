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

use atm_common::ProjectRecord;
use serde_json::{Map, Value};

fn meta_of(document: &ProjectRecord) -> Map<String, Value> {
    document.meta().cloned().unwrap_or_default()
}

/// The project's settings, made an object first when they aren't one.
fn meta_mut(document: &mut ProjectRecord) -> &mut Map<String, Value> {
    document.meta_mut()
}

#[cfg(test)]
mod test_support;
