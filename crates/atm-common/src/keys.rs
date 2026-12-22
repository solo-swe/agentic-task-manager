//! Task keys (ADR-007): in a format-2 file a task is stored by its UUID (`id`) and shown by its key, the project's
//! short name and the task's number (`ATM-527`). This module reads them: a task's key, the next number, the order by
//! number, and [`resolve`], the one way a reference people or agents type (a key, a key with an earlier prefix, an
//! alias, a UUID) becomes a task. A file from before task keys (format 1) has only IDs, matched exactly, as before.

use std::borrow::Borrow;
use std::cmp::Ordering;

use crate::ids::{ProjectKey, TaskId, TaskKey, valid_task_uuid};
use crate::quote::quoted;
use crate::rules::natural_cmp;
use crate::{Error, ProjectRecord, Result, Task};

/// Whether the record is in the keys format (tasks stored by UUID, shown by key).
#[must_use]
pub fn keys_format(record: &ProjectRecord) -> bool {
    record.keys_format()
}

/// A task's number in its project (`number`), if it has one.
#[must_use]
pub fn number_of(task: &Task) -> Option<u64> {
    task.number()
}

/// A task's key (`ATM-527`, `ATM-IN-56` in the inbox) in a keys-format record; None in a legacy one, or for a task
/// without a number.
#[must_use]
pub fn key_of(record: &ProjectRecord, task: &Task) -> Option<TaskKey> {
    if !keys_format(record) {
        return None;
    }
    Some(TaskKey::in_collection(
        record.key()?,
        record.collection(),
        number_of(task)?,
    ))
}

/// Whether `prefix` is what a key of `record`'s collection has before its number, with the project's key `key`:
/// `ATM` in the tasks, `ATM-IN` in the inbox, or there the infix alone (`IN-56`, as an older atm named an inbox item).
fn is_prefix(record: &ProjectRecord, prefix: &str, key: &str) -> bool {
    match record.collection().key_infix() {
        None => prefix.eq_ignore_ascii_case(key),
        Some(infix) => {
            prefix.eq_ignore_ascii_case(infix)
                || prefix.rsplit_once('-').is_some_and(|(project, own)| {
                    project.eq_ignore_ascii_case(key) && own.eq_ignore_ascii_case(infix)
                })
        }
    }
}

/// A copy of a task to show (ADR-007 §1): in a keys-format record, its `key` right after its `id` (worked out, never
/// stored); before task keys, the task as it is.
#[must_use]
pub fn with_key(record: &ProjectRecord, task: &Task) -> Task {
    let Some(key) = key_of(record, task) else {
        return task.clone();
    };
    let mut out = task.clone();
    out.set_key(key);
    out
}

/// How a task reads to people: its key, plain from the start (ADR-009: no provisional keys, no `~`), or its `id` when
/// it has no key (a task as [`with_key`] gives it, or as stored before task keys), `None` with neither.
#[must_use]
pub fn label_of(task: &Task) -> String {
    match (task.key(), task.id()) {
        (Some(key), _) => key.to_string(),
        (None, Some(id)) => id.to_string(),
        (None, None) => "None".to_string(),
    }
}

/// A reference as people or agents typed it, without the `~` atm once printed before a provisional key (ADR-007,
/// gone with ADR-009): old notes, commits and review files still have it, and still find their task.
#[must_use]
pub fn without_draft_mark(reference: &str) -> &str {
    let trimmed = reference.trim();
    match trimmed.strip_prefix('~') {
        Some(rest) if !rest.is_empty() => rest,
        _ => trimmed,
    }
}

/// The order tasks are listed and taken in: by number when both have one (`ATM-2` before `ATM-10`), else by ID as
/// before task keys (`T-2` before `T-10`).
#[must_use]
pub fn task_order(a: &Task, b: &Task) -> Ordering {
    match (number_of(a), number_of(b)) {
        (Some(x), Some(y)) => x.cmp(&y),
        _ => natural_cmp(
            a.id().map(TaskId::as_str).unwrap_or_default(),
            b.id().map(TaskId::as_str).unwrap_or_default(),
        ),
    }
}

/// The number the next new task gets: `meta.next_number`, but never at or below a number a task (working or archived)
/// already has, so no number is ever given twice (ADR-007 §1).
///
/// # Errors
/// `Invalid` when a task already has the largest number there is: the next would wrap round to one given already
/// (ATM-666, audit C16).
pub fn next_task_number(record: &ProjectRecord, archive: &[Task]) -> Result<u64> {
    let highest = record
        .tasks()
        .iter()
        .chain(archive.iter())
        .filter_map(number_of)
        .max()
        .unwrap_or(0);
    let stored = record.next_number().unwrap_or(1);
    let after = highest.checked_add(1).ok_or_else(|| {
        Error::Invalid(format!(
            "a task has the number {highest}, the largest there is: no number is left for a new task"
        ))
    })?;
    Ok(stored.max(after))
}

/// How a reference found its task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchKind {
    /// A legacy file's ID, matched exactly.
    Id,
    /// The task's UUID.
    Uuid,
    /// Its current key.
    Key,
    /// A key with one of the project's earlier prefixes (`meta.key_history`).
    EarlierPrefix,
    /// One of the task's own aliases (a number that moved, an ID from before task keys).
    Alias,
}

/// A task a reference found.
#[derive(Debug, Clone, Copy)]
pub struct TaskMatch<'a> {
    /// The task, as stored.
    pub task: &'a Task,
    /// Whether it is in the archive.
    pub archived: bool,
    /// How the reference found it.
    pub via: MatchKind,
}

/// `PREFIX-NUMBER` (`ATM-527`): the prefix and the number, or None when the text isn't one.
fn split_key(reference: &str) -> Option<(&str, u64)> {
    let (prefix, digits) = reference.rsplit_once('-')?;
    if prefix.is_empty() || digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((prefix, digits.parse().ok()?))
}

fn tasks_of(record: &ProjectRecord) -> impl Iterator<Item = &Task> {
    record.tasks().iter()
}

/// The tasks matching `test`: the working ones, then the archived ones not also working (a task is in one or the
/// other; a later archive entry wins, as a dict of them by ID has it).
fn matching<'a, A: Borrow<Task>>(
    record: &'a ProjectRecord,
    archive: &'a [A],
    test: &dyn Fn(&Task) -> bool,
) -> Vec<(&'a Task, bool)> {
    let mut found: Vec<(&Task, bool)> = tasks_of(record)
        .filter(|t| test(t))
        .map(|t| (t, false))
        .collect();
    if found.is_empty()
        && let Some(t) = archive.iter().map(Borrow::borrow).rev().find(|t| test(t))
    {
        found.push((t, true));
    }
    found
}

fn one<'a>(
    found: &[(&'a Task, bool)],
    reference: &str,
    via: MatchKind,
) -> Result<Option<TaskMatch<'a>>> {
    match found {
        [] => Ok(None),
        [(task, archived)] => Ok(Some(TaskMatch {
            task,
            archived: *archived,
            via,
        })),
        many => Err(Error::failed(format!(
            "{} names {} tasks ({}): use one's UUID, and run atm doctor",
            quoted(reference),
            many.len(),
            many.iter()
                .filter_map(|(t, _)| t.id().map(TaskId::as_str))
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}

/// The tasks that have `reference` among their aliases (any case, a leading `~` ignored), working and archived: the
/// tasks a merge moved off a number (ADR-009) that another task may hold now (ATM-630).
#[must_use]
pub fn alias_holders<'a, A: Borrow<Task>>(
    record: &'a ProjectRecord,
    archive: &'a [A],
    reference: &str,
) -> Vec<&'a Task> {
    let reference = without_draft_mark(reference);
    let has = |t: &&Task| t.aliases().any(|x| x.is_named(reference));
    tasks_of(record)
        .filter(has)
        .chain(archive.iter().map(Borrow::borrow).filter(has))
        .collect()
}

/// The task a reference names (ADR-007 §5). In a keys-format record, in this order: the UUID; the current key
/// (`ATM-527`, any case); a key with an earlier prefix (`T-527`, from `meta.key_history`); a task's own alias (a key
/// that moved, an ID from before task keys). A current key wins over an alias: when a provisional number moved, the
/// task that holds the number now is the one its key names, and the alias finds the other only once no task holds
/// it. In a legacy record, the ID exactly. The archive too, after the working tasks.
///
/// # Errors
/// [`Error::NotFound`] when nothing matches, saying why (another project's key, no such number); a failure when the
/// reference names more than one task (a file to repair).
///
/// The archive as the store lists it (`&[&Task]`) or owned: never copied to be read (ATM-708: a copy a call, on
/// every key of every review, made a review watch's look take seconds).
pub fn resolve<'a, A: Borrow<Task>>(
    record: &'a ProjectRecord,
    archive: &'a [A],
    reference: &str,
) -> Result<TaskMatch<'a>> {
    // `~ATM-5`, as atm printed a provisional key before ADR-009, is `ATM-5`
    let reference = without_draft_mark(reference);
    let id_is = |t: &Task| t.id().is_some_and(|id| id.as_str() == reference);
    if !keys_format(record) {
        return one(&matching(record, archive, &id_is), reference, MatchKind::Id)?
            .ok_or_else(|| Error::NotFound(format!("no task {}", quoted(reference))));
    }
    if valid_task_uuid(reference) {
        return one(
            &matching(record, archive, &id_is),
            reference,
            MatchKind::Uuid,
        )?
        .ok_or_else(|| Error::NotFound(format!("no task with the UUID {reference}")));
    }
    let is_key = |prefix: &str| {
        record
            .key()
            .is_some_and(|key| is_prefix(record, prefix, key.as_str()))
    };
    let history: Vec<&str> = record.key_history().collect();
    let was_key = |prefix: &str| history.iter().any(|h| is_prefix(record, prefix, h));
    let parsed = split_key(reference);
    if let Some((prefix, number)) = parsed {
        let has_number = |t: &Task| number_of(t) == Some(number);
        if is_key(prefix)
            && let Some(found) = one(
                &matching(record, archive, &has_number),
                reference,
                MatchKind::Key,
            )?
        {
            return Ok(found);
        }
        if was_key(prefix)
            && let Some(found) = one(
                &matching(record, archive, &has_number),
                reference,
                MatchKind::EarlierPrefix,
            )?
        {
            return Ok(found);
        }
    }
    let alias_is = |t: &Task| t.aliases().any(|x| x.is_named(reference));
    if let Some(found) = one(
        &matching(record, archive, &alias_is),
        reference,
        MatchKind::Alias,
    )? {
        return Ok(found);
    }
    let key = record.key().map(ProjectKey::as_str).unwrap_or_default();
    let key = match record.collection().key_infix() {
        Some(infix) => format!("{key}-{infix}"),
        None => key.to_string(),
    };
    Err(Error::NotFound(match parsed {
        Some((prefix, _)) if !is_key(prefix) && !was_key(prefix) => {
            format!(
                "no task {}: {prefix} isn't this project's key ({key}) nor one it had",
                quoted(reference)
            )
        }
        Some(_) => format!("no task {} in this project", quoted(reference)),
        None => format!(
            "no task {}: give its key ({key}-527), or its UUID",
            quoted(reference)
        ),
    }))
}

#[cfg(test)]
mod tests;
