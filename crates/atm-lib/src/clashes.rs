//! A project's clashes for a person to settle (ATM-1219): the fields of its tasks two replicas wrote apart that no rule
//! settled, as its store lists them (none on a store that doesn't sync), and one settled with the person's value.

use atm_common::clash::{ClashId, ClashValue, FieldClash};
use atm_common::{Collection, Error, Result};
use serde::{Deserialize, Serialize};

use crate::project::Project;

/// The clashes on the project's tasks, of both collections.
#[derive(Debug, Clone, Default, PartialEq, Serialize, specta::Type)]
pub struct ProjectClashes {
    pub clashes: Vec<FieldClash>,
}

/// A person's settlement of a clash: the clash, and the value the field takes (none: it is unset).
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(deny_unknown_fields)]
pub struct ClashSettlement {
    pub clash: ClashId,
    #[serde(default)]
    pub value: Option<ClashValue>,
}

/// The clashes on `project`'s tasks and its inbox's items.
///
/// # Errors
/// The store can't be read.
pub fn project_clashes(project: &Project) -> Result<ProjectClashes> {
    let mut clashes = Vec::new();
    for collection in [Collection::Tasks, Collection::Inbox] {
        // A copy of the project on another working copy's tasks has its own collection alone
        if let Ok(store) = project.collection_store(collection) {
            clashes.extend(store.clashes()?);
        }
    }
    Ok(ProjectClashes { clashes })
}

/// Settle `settlement.clash` with its value, as `project`'s actor, who must be a person: settling is a person's
/// choice, never an agent's.
///
/// # Errors
/// `Refused` for an agent; the store's own: `Conflict` when the clash changed or was settled since (nothing written),
/// `NotFound` on a store that keeps none, `Invalid` for a name that is no clash's.
pub fn settle(project: &mut Project, settlement: &ClashSettlement) -> Result<()> {
    if project.by_agent() {
        return Err(Error::Refused(
            "a clash is settled by a person, not by an agent".into(),
        ));
    }
    project.settle(&settlement.clash, settlement.value.as_ref())
}

#[cfg(test)]
mod tests;
