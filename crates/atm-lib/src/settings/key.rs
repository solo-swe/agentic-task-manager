//! The project's short name, its tasks' key prefix (ADR-007 §6): changed, the old one kept to find its tasks.

use atm_common::{Error, Result};
use atm_db::working::ChangeData;

use crate::project::Project;

/// What [`set_project_key`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeySet {
    /// The key before (none for a project without one).
    pub from: Option<String>,
    /// The key now.
    pub to: String,
    /// The earlier keys, oldest first, that still find tasks (`meta.key_history`).
    pub history: Vec<String>,
}

/// `atm project key set` (ADR-007 §6): the project's short name, its tasks' key prefix, becomes `key` (3 to 6
/// letters and digits). In a keys-format file the old key moves onto `meta.key_history`, so its keys still find their
/// tasks; numbers and references don't change, only how keys read. A key going back to one in the history leaves it.
/// A legacy file just records it, for its migration to use.
///
/// # Errors
/// A key that isn't 3 to 6 letters and digits; the same key it has.
pub fn set_project_key(project: &mut Project, key: &str) -> Result<KeySet> {
    let key = atm_common::py::strip(key).to_string();
    if !atm_common::ids::valid_project_key(&key) {
        return Err(Error::Invalid(format!(
            "{} isn't a project key: 3 to 6 letters and digits (ATM)",
            atm_common::py::repr_str(&key)
        )));
    }
    project.change(|work: &mut ChangeData| {
        let keyed = atm_common::keys::keys_format(&work.document);
        let from = work.document.key().map(String::from);
        if from.as_deref() == Some(key.as_str()) {
            return Err(Error::Invalid(format!(
                "the project's key is {key} already"
            )));
        }
        let mut history: Vec<String> = work
            .document
            .key_history()
            .filter(|h| !h.eq_ignore_ascii_case(&key))
            .map(String::from)
            .collect();
        if keyed
            && let Some(old) = &from
            && !old.eq_ignore_ascii_case(&key)
            && !history.iter().any(|h| h.eq_ignore_ascii_case(old))
        {
            history.push(old.clone());
        }
        work.document.set_key(&key, &history);
        Ok(KeySet {
            from: from.clone(),
            to: key.clone(),
            history: history.clone(),
        })
    })
}

#[cfg(test)]
mod tests;
