//! The archive (the Python atm's `lib/archive.py`; docs/v4/data-model.md §5): finished tasks moved out of the working
//! tasks into the archive, so the working file stays small, and brought back ([`unarchive`]). Why a finished task
//! stays is [`kept`]'s.
//!
//! A move is one store change that tells the store it moves tasks into the archive (`moving_into_archive`): the
//! JSON-in-git store writes the archive first, then `tasks.json`; a restore the other way round. A task found in both
//! keeps its working copy and loses the archive's: an archive that crashed halfway simply hasn't happened, an
//! unarchive that crashed halfway is complete, and no task is ever lost.

mod kept;
mod unarchive;

pub use unarchive::{UnarchiveReport, unarchive_tasks};

use std::collections::HashSet;

use atm_common::archive::archivable_by;
use atm_common::keys::{keys_format, next_task_number};
use atm_common::py::py_str;
use atm_common::time::{format_iso, parse_iso};
use atm_common::{Error, Result, Task, Vocabulary};
use atm_db::working::ChangeData;
use serde_json::{Value, json};

use crate::edit::next_free_number;
use crate::project::Project;
use kept::kept_finished;

/// What `atm db archive` did, or would do.
#[derive(Debug, Clone, PartialEq)]
pub struct ArchiveReport {
    /// The IDs of the tasks moved (or that would move).
    pub moved: Vec<Value>,
    /// The tasks found in both files, whose archive copy was dropped.
    pub duplicates_dropped: Vec<Value>,
    /// The finished tasks that stay, and why: `{id, reason}`.
    pub kept: Vec<Value>,
    /// The files' sizes afterwards, in bytes: (`tasks.json`, the archive).
    pub sizes: (u64, u64),
}

/// What `atm db archive` is asked for.
#[derive(Debug, Clone, Default)]
pub struct ArchiveRequest {
    /// Only the finished tasks of these sprints (`--sprint`).
    pub sprints: Vec<String>,
    /// Only those finished before this date or time (`--before`).
    pub before: Option<String>,
    /// Keep those finished in the last this many days (`--keep-days`), instead of `meta.archive.keep_days`.
    pub keep_days: Option<f64>,
    /// Only say what would move (`--dry-run`).
    pub dry_run: bool,
}

fn tasks_of(document: &Value) -> impl Iterator<Item = &Task> {
    document["tasks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
}

fn id_of(task: &Value) -> Value {
    task.get("id").cloned().unwrap_or(Value::Null)
}

/// Tasks in both files keep their `tasks.json` copy (see the module's documentation). The dropped IDs.
fn drop_duplicates(document: &Value, archive: &mut Value) -> Vec<Value> {
    let ids: Vec<Value> = document["tasks"]
        .as_array()
        .into_iter()
        .flatten()
        .map(id_of)
        .collect();
    let Some(archived) = archive["tasks"].as_array_mut() else {
        return Vec::new();
    };
    let dropped: Vec<Value> = archived
        .iter()
        .map(id_of)
        .filter(|id| ids.contains(id))
        .collect();
    archived.retain(|t| !ids.contains(&id_of(t)));
    dropped
}

/// `--before` as a time: a date (`2026-05-01`) or a full ISO time; none without one.
fn parse_before(before: Option<&str>) -> Result<Option<i64>> {
    let Some(before) = before.filter(|b| !b.is_empty()) else {
        return Ok(None);
    };
    let text = if before.contains('T') {
        before.to_string()
    } else {
        format!("{before}T00:00:00Z")
    };
    parse_iso(&text)
        .map(Some)
        .ok_or_else(|| Error::Invalid(format!("--before {before}: use a date like 2026-05-01")))
}

/// What an archive at `now` would do: (moving, dropped, kept). Drops the archive's duplicates.
fn plan_archive(
    document: &Value,
    archive: &mut Value,
    request: &ArchiveRequest,
    before: Option<i64>,
    now: i64,
) -> Result<(Vec<Value>, Vec<Value>, Vec<Value>)> {
    let vocab = Vocabulary::of_document(document)?;
    let dropped = drop_duplicates(document, archive);
    let mut moving: Vec<Value> = archivable_by(document, &vocab, before, request.keep_days, now)
        .into_iter()
        .map(|t| Value::Object(t.clone()))
        .collect();
    let mut names = None;
    if !request.sprints.is_empty() {
        let mut chosen = HashSet::new();
        for name in &request.sprints {
            let Some(sprint) = vocab.find_sprint(Some(&json!(name))) else {
                return Err(Error::Invalid(format!(
                    "no sprint {}",
                    atm_common::py::repr_str(name)
                )));
            };
            chosen.insert(sprint.get("id").map(py_str).unwrap_or_default());
        }
        moving.retain(|t| {
            vocab
                .find_sprint(t.get("sprint"))
                .and_then(|s| s.get("id"))
                .is_some_and(|id| chosen.contains(&py_str(id)))
        });
        names = Some(chosen);
    }
    let kept = kept_finished(
        document,
        &vocab,
        &moving,
        before,
        request.keep_days,
        names.as_ref(),
        now,
    );
    Ok((moving, dropped, kept))
}

/// The tasks moved and the archive's duplicates dropped, at `now`: the archive gets them, and `tasks.json` the next
/// ID or number past every archived one (DM-2.3; with task keys, numbers, ADR-007 §1) and the archive's count.
fn write_archive(
    work: &mut ChangeData,
    mut archive: Value,
    moving: Vec<Value>,
    now: i64,
) -> Result<()> {
    let ids: Vec<Value> = moving.iter().map(id_of).collect();
    work.moving_into_archive();
    if !work.document.get("meta").is_some_and(Value::is_object) {
        work.document["meta"] = json!({});
    }
    if keys_format(&work.document) {
        let archived: Vec<Task> = tasks_of(&archive).cloned().collect();
        let next = next_task_number(&work.document, &archived)?;
        work.document["meta"]["next_number"] = json!(next);
    } else {
        let next = next_free_number(&work.document);
        work.document["meta"]["next_id"] = json!(next);
    }
    if !archive.get("meta").is_some_and(Value::is_object) {
        archive["meta"] = json!({});
    }
    archive["meta"]["archived_at"] = json!(format_iso(now));
    let list = archive["tasks"]
        .as_array_mut()
        .ok_or_else(|| Error::failed("the archive's tasks aren't a list"))?;
    list.extend(moving);
    let count = list.len();
    work.tasks().retain(|t| !ids.contains(&id_of(t)));
    // The dashboard shows the count without loading the archive (dashboard D-5.4)
    work.document["meta"]["archived"] = json!(count);
    *work.archive()? = archive;
    Ok(())
}

/// `atm db archive`: move the finished tasks (DM-5.1) to the archive, those of the sprints asked for only and
/// finished before `before` if given, keeping those finished in the last keep days. With `dry_run`, only what it
/// would do.
///
/// # Errors
/// A `--before` that isn't a date, an unknown sprint, a store error.
pub fn archive_finished(project: &mut Project, request: &ArchiveRequest) -> Result<ArchiveReport> {
    let before = parse_before(request.before.as_deref())?;
    let now = project.now();
    if request.dry_run {
        // Nothing changes: worked out on copies of what the store reads
        let store = project.store();
        let tasks: Vec<Value> = store
            .list_tasks()?
            .into_iter()
            .map(|t| Value::Object(t.clone()))
            .collect();
        let document = json!({"meta": store.document()?.get("meta"), "tasks": tasks});
        let archived: Vec<Value> = store
            .list_archived()?
            .into_iter()
            .map(|t| Value::Object(t.clone()))
            .collect();
        let mut archive = json!({"meta": {}, "tasks": archived});
        let (moving, dropped, kept) = plan_archive(&document, &mut archive, request, before, now)?;
        return Ok(ArchiveReport {
            moved: moving.iter().map(id_of).collect(),
            duplicates_dropped: dropped,
            kept,
            sizes: store.sizes(),
        });
    }
    let (moved, duplicates_dropped, kept) = project.change(|work: &mut ChangeData| {
        let document = work.document.clone();
        let mut archive = work.archive()?.clone();
        let (moving, dropped, kept) = plan_archive(&document, &mut archive, request, before, now)?;
        let ids: Vec<Value> = moving.iter().map(id_of).collect();
        if !moving.is_empty() || !dropped.is_empty() {
            write_archive(work, archive, moving, now)?;
        }
        Ok((ids, dropped, kept))
    })?;
    Ok(ArchiveReport {
        moved,
        duplicates_dropped,
        kept,
        sizes: project.store().sizes(),
    })
}

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
