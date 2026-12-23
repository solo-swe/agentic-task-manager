//! The JSON-in-git store's files (docs/v4/data-model.md §1):
//! `tasks.json` strictly (every command stops on a file it can't trust) and the archive, `tasks-archive.json`.

use std::path::Path;

use atm_common::PathText;

use atm_common::ids::{KEYS_FORMAT, valid_project_key, valid_task_id, valid_task_uuid};
use atm_common::inbox::Inbox;
use atm_common::quote::quoted;
use atm_common::timings::phase;
use atm_common::{Collection, Error, ProjectRecord, Result, Task, Vocabulary};
use serde_json::Value;

use super::paths::Paths;
use super::stored::file_format;
use crate::interface::Problems;

/// The file's JSON, or None when it can't be read or parsed (atm treats both as "not valid").
#[must_use]
pub fn read_json(path: &Path) -> Option<Value> {
    let bytes = std::fs::read(path).ok()?;
    let text = std::str::from_utf8(&bytes).ok()?;
    serde_json::from_str(text).ok()
}

/// A task file read and checked: the project's record and vocabularies.
#[derive(Debug, Clone)]
pub struct TaskFile {
    /// The whole file, as stored.
    pub record: ProjectRecord,
    /// Its vocabularies, checked.
    pub vocabulary: Vocabulary,
}

impl TaskFile {
    /// The tasks, in the file's order.
    pub fn tasks(&self) -> impl Iterator<Item = &Task> {
        self.record.tasks().iter()
    }
}

/// The record a checked document is (every task an object: the checks before saw to it).
fn record_of(document: Value, file: &str) -> Result<ProjectRecord> {
    serde_json::from_value(document).map_err(|_| {
        Error::failed(format!(
            "{file} is not a valid task file (expected an object with a 'tasks' list)"
        ))
    })
}

fn read_task_file(paths: &Paths) -> Result<Value> {
    let text = read_task_text(paths)?;
    task_document(parsed(text.as_deref()), &paths.tasks.shown())
}

/// `tasks.json`'s text as stored, or none when it can't be read or isn't UTF-8 (which its parse then refuses): what a
/// change compares with the text its command's snapshot was parsed from, to know whether it must parse the file again
/// (ATM-986).
///
/// # Errors
/// When there is no task file.
pub fn read_task_text(paths: &Paths) -> Result<Option<String>> {
    if paths.collection != Collection::Tasks && (!paths.tasks.is_file() || in_inbox_shape(paths)) {
        return Ok(Some(empty_collection(paths)));
    }
    if !paths.tasks.is_file() {
        return Err(Error::failed(format!(
            "no tasks.json in {}. Run /atm-create-tasks first.",
            paths.dir.shown()
        )));
    }
    Ok(std::fs::read(&paths.tasks)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok()))
}

/// Whether the collection's file is still in the inbox's own shape (ATM-759: `items`, no `tasks` list), which the
/// inbox's own code reads until `atm db migrate` rewrites it as a task file (ADR-019). Read as an empty collection
/// meanwhile, and never written over.
#[must_use]
pub fn in_inbox_shape(paths: &Paths) -> bool {
    paths.collection != Collection::Tasks
        && read_json(&paths.tasks).is_some_and(|d| {
            d.get("tasks").is_none() && d.get("items").is_some_and(Value::is_array)
        })
}

/// The task file of a collection with none yet: no tasks, in the project's format with its key (its task file's
/// `meta.format` and `meta.key`, as far as it has them).
fn empty_collection(paths: &Paths) -> String {
    let mut meta = serde_json::json!({ "collection": paths.collection });
    let tasks = read_json(&paths.of_collection(Collection::Tasks).tasks);
    for setting in ["format", "key"] {
        if let Some(value) = tasks
            .as_ref()
            .and_then(|d| d.get("meta")?.get(setting).cloned())
        {
            meta[setting] = value;
        }
    }
    serde_json::json!({ "meta": meta, "tasks": [] }).to_string()
}

/// A file's text parsed as JSON; none for no text or text that isn't JSON.
fn parsed(text: Option<&str>) -> Option<Value> {
    serde_json::from_str(text?).ok()
}

/// `tasks.json`'s text, read as [`load_tasks`] reads the file.
///
/// # Errors
/// As [`load_tasks`].
pub fn tasks_of_text(text: Option<&str>, paths: &Paths) -> Result<TaskFile> {
    let file = paths.tasks.shown();
    let reading = phase("load: parse tasks.json");
    let document = task_document(parsed(text), &file)?;
    drop(reading);
    let _checking = phase("load: check it and make the record");
    let checked = checked_tasks(document, &file)?;
    holds_its_collection(&checked.record, paths)?;
    Ok(checked)
}

/// A collection's file holds that collection (`meta.collection`): `tasks.json` the tasks, `inbox.json` the inbox, so
/// one is never read with the other's statuses and policy.
fn holds_its_collection(record: &ProjectRecord, paths: &Paths) -> Result<()> {
    let held = record.collection();
    if held == paths.collection {
        return Ok(());
    }
    Err(Error::failed(format!(
        "{} holds the collection {} where {} belongs (its meta.collection); run atm doctor",
        paths.tasks.shown(),
        quoted(held.name()),
        quoted(paths.collection.name())
    )))
}

/// What was read of the task file `file` (none: not JSON), if it is a task file: an object with a `tasks` list.
fn task_document(read: Option<Value>, file: &str) -> Result<Value> {
    read.filter(|d| d.get("tasks").is_some_and(Value::is_array) && d.is_object())
        .ok_or_else(|| {
            Error::failed(format!(
                "{file} is not a valid task file (expected an object with a 'tasks' list)"
            ))
        })
}

/// The file's format (ADR-007 §6), checked: one this atm reads, or an error saying what to do. A file written by a
/// newer atm is never read, so this one can't half-understand and rewrite it.
///
/// # Errors
/// When `meta.format` isn't a whole number of at least 1, or is newer than [`KEYS_FORMAT`].
pub fn checked_format(document: &Value, file: &str) -> Result<u64> {
    let Some(format) = file_format(document) else {
        return Err(Error::failed(format!(
            "{file}: meta.format must be a whole number (1 or {KEYS_FORMAT}); run atm doctor"
        )));
    };
    if format > KEYS_FORMAT {
        return Err(Error::failed(format!(
            "{file} is format {format}, written by a newer atm (this one reads formats up to {KEYS_FORMAT}): upgrade \
             atm to work on this project"
        )));
    }
    Ok(format)
}

/// What a task of a keys-format file (ADR-007 §1) must hold beyond a legacy one's: a UUID `id`, a `number` of at least
/// 1, and, when present, `aliases` that are a list of keys. None when it holds them. (An old `key_final` is ignored,
/// whatever it holds: ADR-009, and `atm db migrate` drops it.)
fn keys_problem(task: &Value) -> Option<&'static str> {
    let id = task.get("id").and_then(Value::as_str).unwrap_or_default();
    if !valid_task_uuid(id) {
        return Some("its id isn't a UUID (a format-2 file stores tasks by UUID)");
    }
    if task
        .get("number")
        .and_then(Value::as_u64)
        .is_none_or(|n| n < 1)
    {
        return Some("it has no number (a whole number of at least 1)");
    }
    if task
        .get("aliases")
        .is_some_and(|a| !a.as_array().is_some_and(|a| a.iter().all(Value::is_string)))
    {
        return Some("its aliases aren't a list of keys");
    }
    None
}

/// `meta.key` of a keys-format file: the project's short name (3 to 6 letters and digits), which its keys need.
fn meta_key_problem(document: &Value) -> Option<String> {
    let key = document.get("meta").and_then(|m| m.get("key"));
    match key.and_then(Value::as_str) {
        Some(k) if valid_project_key(k) => None,
        Some(k) => Some(format!(
            "meta.key {} isn't a short name (3 to 6 letters and digits)",
            quoted(k)
        )),
        None => {
            Some("meta.key, the project's short name its tasks' keys start with, is missing".into())
        }
    }
}

/// `tasks.json`, read strictly: an unusable vocabulary, a task that isn't an object with an ID, an ID with characters
/// atm doesn't allow or dependencies that aren't a list of IDs stop every command, before anything is written. A file
/// of a newer format than this atm's is refused (ADR-007 §6); in a keys-format file every task needs a UUID and a
/// number, and `meta` the project's short name.
///
/// # Errors
/// When there is no task file, it isn't one, or one of the checks above fails; the message says which.
pub fn load_tasks(paths: &Paths) -> Result<TaskFile> {
    tasks_of_text(read_task_text(paths)?.as_deref(), paths)
}

/// A task file read and checked, as the JSON it stores: what the migrations rewrite, whatever format it is in.
#[derive(Debug, Clone)]
pub struct StoredTaskFile {
    /// The whole file, as stored.
    pub document: Value,
    /// Its vocabularies, checked.
    pub vocabulary: Vocabulary,
}

/// `tasks.json` read as strictly as [`load_tasks`] reads it, as the JSON it stores.
///
/// # Errors
/// As [`load_tasks`].
pub fn load_stored(paths: &Paths) -> Result<StoredTaskFile> {
    checked_document(read_task_file(paths)?, &paths.tasks.shown())
}

/// [`load_tasks`]'s checks of the task file `file`'s document, as read.
fn checked_tasks(document: Value, file: &str) -> Result<TaskFile> {
    let checked = checked_document(document, file)?;
    Ok(TaskFile {
        record: record_of(checked.document, file)?,
        vocabulary: checked.vocabulary,
    })
}

fn checked_document(document: Value, file: &str) -> Result<StoredTaskFile> {
    let format = checked_format(&document, file)?;
    let vocabulary = super::stored::vocabulary_of(&document)?;
    if format == KEYS_FORMAT
        && let Some(problem) = meta_key_problem(&document)
    {
        return Err(Error::failed(format!("{file}: {problem}; run atm doctor")));
    }
    for (i, task) in document["tasks"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let Some(id) = task
            .as_object()
            .and_then(|t| t.get("id"))
            .and_then(Value::as_str)
        else {
            return Err(Error::failed(format!(
                "{file}: task #{} isn't a task (an object with an \"id\"); run atm doctor",
                i + 1
            )));
        };
        if !valid_task_id(id) {
            return Err(Error::failed(format!(
                "{file}: the task ID {} has characters atm doesn't allow (letters, digits, '.', '_' and '-' only): fix \
                 it in the file, then run atm doctor",
                quoted(id)
            )));
        }
        let deps_ok = task
            .get("dependencies")
            .is_none_or(|d| d.as_array().is_some_and(|d| d.iter().all(Value::is_string)));
        if !deps_ok {
            return Err(Error::failed(format!(
                "{file}: {id}'s dependencies aren't a list of IDs; run atm doctor"
            )));
        }
        if format == KEYS_FORMAT
            && let Some(problem) = keys_problem(task)
        {
            return Err(Error::failed(format!(
                "{file}: task {id}: {problem}; run atm doctor"
            )));
        }
    }
    Ok(StoredTaskFile {
        document,
        vocabulary,
    })
}

/// `tasks.json` read as far as it can be, for showing it (the dashboard, T-377): what [`load_tasks`] refuses is kept
/// where it can be, and said. Entries that aren't tasks (no string `id`) are left out; a task with an ID atm doesn't
/// allow is kept as it is, one whose dependencies aren't a list of IDs with the IDs that can be read (so every task
/// read fits the task schema); the vocabularies that don't work are left out of `meta`. The data is for reading only.
///
/// # Errors
/// When there is no task file, or it isn't one at all.
pub fn load_tasks_tolerant(paths: &Paths) -> Result<(TaskFile, Problems)> {
    let (file, problems) = tolerant_tasks(read_task_file(paths)?, &paths.tasks.shown())?;
    holds_its_collection(&file.record, paths)?;
    Ok((file, problems))
}

/// [`load_tasks_tolerant`]'s reading of the task file `file`'s document, as read.
fn tolerant_tasks(mut document: Value, file: &str) -> Result<(TaskFile, Problems)> {
    // A newer format can't be shown as if it were this one's
    let format = checked_format(&document, file)?;
    let mut problems = Problems::default();
    let mut kept = Vec::new();
    let tasks = document["tasks"].as_array().cloned().unwrap_or_default();
    for (i, mut task) in tasks.into_iter().enumerate() {
        let Some(id) = task.get("id").and_then(Value::as_str).map(String::from) else {
            problems.file.push(format!(
                "task #{} isn't a task (an object with an \"id\"): left out",
                i + 1
            ));
            continue;
        };
        let mut own: Vec<String> = Vec::new();
        if !valid_task_id(&id) {
            own.push(format!(
                "the ID {} has characters atm doesn't allow (letters, digits, '.', '_' and '-')",
                quoted(&id)
            ));
        }
        let deps = task.get("dependencies").cloned();
        let deps_ok = deps
            .as_ref()
            .is_none_or(|d| d.as_array().is_some_and(|d| d.iter().all(Value::is_string)));
        if !deps_ok {
            // Shown with the IDs that can be read, so what reads it gets a task of the schema's shape
            let readable: Vec<Value> = deps
                .as_ref()
                .and_then(Value::as_array)
                .map(|d| d.iter().filter(|x| x.is_string()).cloned().collect())
                .unwrap_or_default();
            task["dependencies"] = Value::Array(readable);
            own.push(
                "its dependencies aren't a list of task IDs (shown with the IDs that can be read)"
                    .into(),
            );
        }
        if format == KEYS_FORMAT
            && let Some(problem) = keys_problem(&task)
        {
            own.push(problem.into());
        }
        if !own.is_empty() {
            problems.tasks.insert(id, own);
        }
        kept.push(task);
    }
    document["tasks"] = Value::Array(kept);
    if format == KEYS_FORMAT
        && let Some(problem) = meta_key_problem(&document)
    {
        problems.file.push(problem);
    }
    // The rules read the vocabularies from meta: what doesn't work is left out of it (the problems say what)
    let mut record = record_of(document, file)?;
    let (vocabulary, vocabulary_problems, usable) = Vocabulary::tolerant(record.info());
    problems.file.extend(vocabulary_problems);
    record.set_info(usable);
    Ok((TaskFile { record, vocabulary }, problems))
}

/// The archived tasks, in the archive's order (its entries that are objects); empty without an archive. Looking one
/// up by ID takes the last with that ID.
///
/// # Errors
/// When the archive exists but isn't an object with a `tasks` list.
pub fn load_archive(paths: &Paths) -> Result<Vec<Task>> {
    let data = archive_document(paths)?;
    Ok(data["tasks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry.is_object())
        .filter_map(|entry| serde_json::from_value(entry.clone()).ok())
        .collect())
}

/// The archive document as stored (`{meta, tasks}`), or an empty one when there is no archive (DM-1.2).
///
/// # Errors
/// When the archive exists but isn't an object with a `tasks` list.
pub fn archive_document(paths: &Paths) -> Result<Value> {
    let path = paths.archive();
    if !path.is_file() {
        return Ok(serde_json::json!({"meta": {}, "tasks": []}));
    }
    read_json(&path)
        .filter(|d| d.is_object() && d.get("tasks").is_some_and(Value::is_array))
        .ok_or_else(|| {
            Error::failed(format!(
                "{} is not a valid archive (expected an object with a 'tasks' list)",
                path.shown()
            ))
        })
}

/// The inbox a file holds (`inbox.json` or its archive, ATM-759), or an empty one when there is none. Read through
/// no symlink (the task folder's check refuses one, `folder::check_task_folder`), and checked
/// ([`Inbox::read`]), so a change never writes back a file it couldn't read.
///
/// # Errors
/// When the file exists but isn't JSON or isn't an inbox.
pub fn stored_inbox(path: &std::path::Path) -> Result<Inbox> {
    if !path.is_file() {
        return Ok(Inbox::empty());
    }
    let stored = read_json(path)
        .ok_or_else(|| Error::failed(format!("{} is not valid JSON", path.shown())))?;
    Inbox::read(stored).map_err(|e| Error::failed(format!("{}: {e}", path.shown())))
}

/// The last task with this ID in a list of tasks (a later entry wins, as a dict of them by ID has it).
#[must_use]
pub fn last_with_id<'a>(tasks: &'a [Task], id: &atm_common::TaskId) -> Option<&'a Task> {
    tasks.iter().rev().find(|t| t.id() == Some(id))
}

#[cfg(test)]
mod tests;
