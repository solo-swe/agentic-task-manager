//! `atm db unarchive`: archived tasks brought back to `tasks.json`.

use std::collections::HashSet;

use atm_common::archive::archivable_by;
use atm_common::{Error, Result, Task, TaskId, Vocabulary};
use atm_db::working::ChangeData;

use super::{drop_duplicates, id_of};
use crate::project::Project;

/// What `atm db unarchive` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnarchiveReport {
    /// The IDs brought back.
    pub restored: Vec<TaskId>,
    /// Those the next archive would move straight back (finished and old, T-357).
    pub moves_back: Vec<TaskId>,
}

/// Why some of the tasks asked for aren't in the archive: already back, or never there at all, two different mistakes
/// (T-357).
fn not_archived(missing: &[&TaskId], live: &[Option<TaskId>]) -> Error {
    let (here, unknown): (Vec<&TaskId>, Vec<&TaskId>) = missing
        .iter()
        .partition(|i| live.iter().any(|id| id.as_ref() == Some(**i)));
    let join = |l: &[&TaskId]| l.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ");
    let mut parts = Vec::new();
    if !here.is_empty() {
        parts.push(format!("{} (already in tasks.json)", join(&here)));
    }
    if !unknown.is_empty() {
        parts.push(format!("{} (no such task)", join(&unknown)));
    }
    Error::failed(format!("not in the archive: {}", parts.join("; ")))
}

/// `atm db unarchive`: bring archived tasks back.
///
/// # Errors
/// A task that isn't in the archive (already back, or never there), a store error.
pub fn unarchive_tasks(project: &mut Project, ids: &[TaskId]) -> Result<UnarchiveReport> {
    super::keeps_an_archive(project)?;
    // A task named twice (its key and an alias, or a repeat) comes back once (ATM-668, audit L3), in the order given
    let mut seen = HashSet::new();
    let ids: Vec<TaskId> = ids.iter().filter(|id| seen.insert(*id)).cloned().collect();
    let now = project.now();
    let moves_back = project.change(|work: &mut ChangeData| {
        let mut archive = work.archive()?.clone();
        drop_duplicates(&work.record, &mut archive);
        let found = |id: &TaskId| {
            archive
                .tasks()
                .iter()
                .rev()
                .find(|t| t.id() == Some(id))
                .cloned()
        };
        let missing: Vec<&TaskId> = ids.iter().filter(|i| found(i).is_none()).collect();
        if !missing.is_empty() {
            let live: Vec<Option<TaskId>> = work.record.tasks().iter().map(id_of).collect();
            return Err(not_archived(&missing, &live));
        }
        let back: Vec<Task> = ids.iter().filter_map(found).collect();
        work.tasks().extend(back);
        // Still finished and old: the next atm db archive would move it straight back (T-357)
        let vocab = Vocabulary::of_record(&work.record)?;
        let again: Vec<TaskId> = archivable_by(&work.record, &vocab, None, None, now)
            .into_iter()
            .filter_map(Task::id)
            .filter(|id| ids.contains(id))
            .cloned()
            .collect();
        archive
            .tasks_mut()
            .retain(|t| !t.id().is_some_and(|id| ids.contains(id)));
        let left = archive.tasks().len() as u64;
        work.record.set_archived_count(left);
        *work.archive()? = archive;
        Ok(again)
    })?;
    Ok(UnarchiveReport {
        restored: ids,
        moves_back,
    })
}

#[cfg(test)]
mod tests;
