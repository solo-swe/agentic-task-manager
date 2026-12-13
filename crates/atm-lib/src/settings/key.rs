//! The project's short name, its tasks' key prefix (ADR-007 §6): changed, the old one kept to find its tasks.

use atm_common::{Error, ProjectKey, Result};
use atm_db::working::ChangeData;

use crate::project::Project;

/// What [`set_project_key`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeySet {
    /// The key before (none for a project without one).
    pub from: Option<ProjectKey>,
    /// The key now.
    pub to: ProjectKey,
    /// The earlier keys, oldest first, that still find tasks (`meta.key_history`): text, as a legacy prefix (`T`) is
    /// no key.
    pub history: Vec<String>,
}

/// `atm project key set` (ADR-007 §6): the project's short name, its tasks' key prefix, becomes `key`. In a
/// keys-format file the old key moves onto `meta.key_history`, so its keys still find their tasks; numbers and
/// references don't change, only how keys read. A key going back to one in the history leaves it. A legacy file just
/// records it, for its migration to use.
///
/// # Errors
/// The same key it has.
pub fn set_project_key(project: &mut Project, key: &ProjectKey) -> Result<KeySet> {
    project.change(|work: &mut ChangeData| {
        let keyed = atm_common::keys::keys_format(&work.record);
        let from = work.record.key().cloned();
        if from.as_ref() == Some(key) {
            return Err(Error::Invalid(format!(
                "the project's key is {key} already"
            )));
        }
        let mut history: Vec<String> = work
            .record
            .key_history()
            .filter(|h| !h.eq_ignore_ascii_case(key.as_str()))
            .map(String::from)
            .collect();
        if keyed
            && let Some(old) = &from
            && !old.is_named(key.as_str())
            && !history.iter().any(|h| old.is_named(h))
        {
            history.push(old.to_string());
        }
        work.record.set_key(key.clone(), &history);
        Ok(KeySet {
            from: from.clone(),
            to: key.clone(),
            history: history.clone(),
        })
    })
}

#[cfg(test)]
mod tests;
