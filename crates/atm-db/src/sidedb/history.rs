//! sidedb's item history as a task's (ATM-1245): each revision by who wrote it, when, and the fields it changed.

use atm_common::revision_history::{RevisionField, RevisionName, TaskRevision};
use atm_common::{Actor, Instant};
use sidedb::ItemRevision;

/// sidedb's revision of a task's item as atm's: its author by name (what atm writes as, its actor), its time to the
/// second.
#[must_use]
pub fn task_revision(revision: &ItemRevision) -> TaskRevision {
    TaskRevision {
        name: RevisionName::of(revision.id.to_string()),
        author: revision
            .author
            .as_ref()
            .map(|a| Actor::from(a.name.clone())),
        at: revision.time.map(Instant::from_unix_millis),
        changed: revision
            .changed
            .as_ref()
            .map(|fields| fields.iter().map(RevisionField::of).collect()),
    }
}
