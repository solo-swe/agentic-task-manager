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
pub use vocab::{RenamedTerm, TermId, VocabList, rename_term};
pub use workflow::{WorkflowChange, get_workflow, set_workflow};

#[cfg(test)]
mod test_support;
