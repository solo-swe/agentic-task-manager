//! `atm db unarchive`: archived tasks brought back to `tasks.json`.

use std::collections::HashSet;

use atm_common::archive::archivable_by;
use atm_common::{Error, Result, Vocabulary};
use atm_db::working::ChangeData;
use serde_json::{Value, json};

use super::{drop_duplicates, id_of};
use crate::project::Project;

/// What `atm db unarchive` did.
#[derive(Debug, Clone, PartialEq)]
pub struct UnarchiveReport {
    /// The IDs brought back.
    pub restored: Vec<String>,
    /// Those the next archive would move straight back (finished and old, T-357).
    pub moves_back: Vec<Value>,
}

/// Why some of the tasks asked for aren't in the archive: already back, or never there at all, two different mistakes
/// (T-357).
fn not_archived(missing: &[&String], live: &[Value]) -> Error {
    let (here, unknown): (Vec<&String>, Vec<&String>) =
        missing.iter().partition(|i| live.contains(&json!(i)));
    let join = |l: &[&String]| l.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ");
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
pub fn unarchive_tasks(project: &mut Project, ids: &[String]) -> Result<UnarchiveReport> {
    // A task named twice (its key and an alias, or a repeat) comes back once (ATM-668, audit L3), in the order given
    let mut seen = HashSet::new();
    let ids: Vec<String> = ids
        .iter()
        .filter(|id| seen.insert(id.as_str()))
        .cloned()
        .collect();
    let now = project.now();
    let moves_back = project.change(|work: &mut ChangeData| {
        let mut archive = work.archive()?.clone();
        drop_duplicates(&work.document, &mut archive);
        let found = |id: &str| {
            archive["tasks"]
                .as_array()
                .into_iter()
                .flatten()
                .rev()
                .find(|t| t.get("id").and_then(Value::as_str) == Some(id))
                .cloned()
        };
        let missing: Vec<&String> = ids.iter().filter(|i| found(i).is_none()).collect();
        if !missing.is_empty() {
            let live: Vec<Value> = work.document["tasks"]
                .as_array()
                .into_iter()
                .flatten()
                .map(id_of)
                .collect();
            return Err(not_archived(&missing, &live));
        }
        let back: Vec<Value> = ids.iter().filter_map(|i| found(i)).collect();
        work.tasks().extend(back);
        // Still finished and old: the next atm db archive would move it straight back (T-357)
        let vocab = Vocabulary::of_document(&work.document)?;
        let again: Vec<Value> = archivable_by(&work.document, &vocab, None, None, now)
            .into_iter()
            .filter_map(|t| t.get("id").and_then(Value::as_str))
            .filter(|id| ids.iter().any(|i| i == id))
            .map(|id| json!(id))
            .collect();
        if let Some(list) = archive["tasks"].as_array_mut() {
            list.retain(|t| {
                !t.get("id")
                    .and_then(Value::as_str)
                    .is_some_and(|id| ids.iter().any(|i| i == id))
            });
        }
        let left = archive["tasks"].as_array().map_or(0, Vec::len);
        if !work.document.get("meta").is_some_and(Value::is_object) {
            work.document["meta"] = json!({});
        }
        // The dashboard shows the count without loading the archive (dashboard D-5.4)
        work.document["meta"]["archived"] = json!(left);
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
