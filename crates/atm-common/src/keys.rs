use std::borrow::Borrow;
use std::cmp::Ordering;

use crate::ids::{ProjectKey, TaskId, TaskKey, valid_task_uuid};
use crate::quote::quoted;
use crate::rules::natural_cmp;
use crate::{Error, Project, ProjectRecord, Result, Task};

/// Whether the project is in the keys format (tasks stored by UUID, shown by key).
#[must_use]
pub fn keys_format(project: &Project) -> bool {
    project.keys_format()
}

/// A task's number in its project (`number`), if it has one.
#[must_use]
pub fn number_of(task: &Task) -> Option<u64> {
    task.number()
}

/// A task's key (`ATM-527`, `ATM-IN-56` in the inbox) in a keys-format project; None in a legacy one, or for a task
/// without a number.
#[must_use]
pub fn key_of(project: &Project, task: &Task) -> Option<TaskKey> {
    if !keys_format(project) {
        return None;
    }
    Some(TaskKey::in_collection(
        project.key()?,
        project.collection(),
        number_of(task)?,
    ))
}

fn is_prefix(project: &Project, prefix: &str, key: &str) -> bool {
    match project.collection().key_infix() {
        None => prefix.eq_ignore_ascii_case(key),
        Some(infix) => {
            prefix.eq_ignore_ascii_case(infix)
                || prefix.rsplit_once('-').is_some_and(|(project, own)| {
                    project.eq_ignore_ascii_case(key) && own.eq_ignore_ascii_case(infix)
                })
        }
    }
}

/// A copy of a task to show (ADR-007 §1): in a keys-format project, its `key` right after its `id` (worked out, never
/// stored); before task keys, the task as it is.
#[must_use]
pub fn with_key(project: &Project, task: &Task) -> Task {
    let Some(key) = key_of(project, task) else {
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

fn split_key(reference: &str) -> Option<(&str, u64)> {
    let (prefix, digits) = reference.rsplit_once('-')?;
    if prefix.is_empty() || digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((prefix, digits.parse().ok()?))
}

/// The number a reference names when it is written as a key (`ATM-527`, `T-527`, `ATM-IN-5`: 527, 527, 5), whatever its
/// prefix; None for a UUID or anything else.
#[must_use]
pub fn key_number(reference: &str) -> Option<u64> {
    let reference = without_draft_mark(reference);
    if valid_task_uuid(reference) {
        return None;
    }
    split_key(reference).map(|(_, number)| number)
}

fn matching<'a, W: Borrow<Task>, A: Borrow<Task>>(
    tasks: &'a [W],
    archive: &'a [A],
    test: &dyn Fn(&Task) -> bool,
) -> Vec<(&'a Task, bool)> {
    let mut found: Vec<(&Task, bool)> = tasks
        .iter()
        .map(Borrow::borrow)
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
pub fn alias_holders<'a, W: Borrow<Task>, A: Borrow<Task>>(
    tasks: &'a [W],
    archive: &'a [A],
    reference: &str,
) -> Vec<&'a Task> {
    let reference = without_draft_mark(reference);
    let has = |t: &&Task| t.aliases().any(|x| x.is_named(reference));
    tasks
        .iter()
        .map(Borrow::borrow)
        .filter(has)
        .chain(archive.iter().map(Borrow::borrow).filter(has))
        .collect()
}

/// The task a reference names (ADR-007 §5), of `tasks`, then of `archive`, in a project of `settings`. In the keys
/// format, in this order: the UUID; the current key (`ATM-527`, any case); a key with an earlier prefix (`T-527`, from
/// `meta.key_history`); a task's own alias (a key that moved, an ID from before task keys). A current key wins over an
/// alias: when a provisional number moved, the task that holds the number now is the one its key names, and the alias
/// finds the other only once no task holds it. Before task keys, the ID exactly.
///
/// # Errors
/// [`Error::NotFound`] when nothing matches, saying why (another project's key, no such number); a failure when the
/// reference names more than one task (a file to repair).
///
/// The tasks as the store lists them (`&[&Task]`) or owned: never copied to be read (ATM-708: a copy a call, on every
/// key of every review, made a review watch's look take seconds).
pub fn resolve<'a, W: Borrow<Task>, A: Borrow<Task>>(
    settings: &Project,
    tasks: &'a [W],
    archive: &'a [A],
    reference: &str,
) -> Result<TaskMatch<'a>> {
    let reference = without_draft_mark(reference);
    let id_is = |t: &Task| t.id().is_some_and(|id| id.as_str() == reference);
    if !keys_format(settings) {
        return one(&matching(tasks, archive, &id_is), reference, MatchKind::Id)?
            .ok_or_else(|| Error::NotFound(format!("no task {}", quoted(reference))));
    }
    if valid_task_uuid(reference) {
        return one(
            &matching(tasks, archive, &id_is),
            reference,
            MatchKind::Uuid,
        )?
        .ok_or_else(|| Error::NotFound(format!("no task with the UUID {reference}")));
    }
    let is_key = |prefix: &str| {
        settings
            .key()
            .is_some_and(|key| is_prefix(settings, prefix, key.as_str()))
    };
    let history: Vec<&str> = settings.key_history().collect();
    let was_key = |prefix: &str| history.iter().any(|h| is_prefix(settings, prefix, h));
    let parsed = split_key(reference);
    if let Some((prefix, number)) = parsed {
        let has_number = |t: &Task| number_of(t) == Some(number);
        if is_key(prefix)
            && let Some(found) = one(
                &matching(tasks, archive, &has_number),
                reference,
                MatchKind::Key,
            )?
        {
            return Ok(found);
        }
        if was_key(prefix)
            && let Some(found) = one(
                &matching(tasks, archive, &has_number),
                reference,
                MatchKind::EarlierPrefix,
            )?
        {
            return Ok(found);
        }
    }
    let alias_is = |t: &Task| t.aliases().any(|x| x.is_named(reference));
    if let Some(found) = one(
        &matching(tasks, archive, &alias_is),
        reference,
        MatchKind::Alias,
    )? {
        return Ok(found);
    }
    let key = settings.key().map(ProjectKey::as_str).unwrap_or_default();
    let key = match settings.collection().key_infix() {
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
