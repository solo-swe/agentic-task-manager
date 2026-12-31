use atm_common::revision_history::{RevisionField, RevisionName, TaskRevision};
use atm_common::{Actor, Instant};
use sidedb::ItemRevision;

use super::stamp::field_shown;

/// sidedb's revision of a task's item as atm's: its author by name (what atm writes as, its actor), its time to the
/// second, the fields it changed each once, a stamp or pushed entries as their field's.
#[must_use]
pub fn task_revision(revision: &ItemRevision) -> TaskRevision {
    TaskRevision {
        name: RevisionName::of(revision.id.to_string()),
        author: revision
            .author
            .as_ref()
            .map(|a| Actor::from(a.name.clone())),
        at: revision.time.map(Instant::from_unix_millis),
        changed: revision.changed.as_ref().map(|fields| {
            let mut shown: Vec<&str> = Vec::with_capacity(fields.len());
            for field in fields.iter().map(|f| field_shown(f)) {
                if !shown.contains(&field) {
                    shown.push(field);
                }
            }
            shown.into_iter().map(RevisionField::of).collect()
        }),
    }
}
