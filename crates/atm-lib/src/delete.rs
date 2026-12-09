//! `atm task delete` (ATM-862): tasks removed from the task file, or from the archive, for good: a task made by
//! mistake, a duplicate, one moved to another project's task list. Refused for a task at work, one another task waits
//! for (here or in a registered project), and, without `force`, one with history worth keeping. Each deletion leaves a
//! tombstone in `meta.deleted` (its UUID, its key, when and by whom), which the merge driver applies on both sides, so
//! a branch that still has the task doesn't bring it back; its number stays used (`meta.next_number` never goes down).

use std::collections::HashSet;

use atm_common::ids::task_key;
use atm_common::time::format_iso;
use atm_common::{Error, Kind, Result, Vocabulary};
use atm_db::working::ChangeData;
use serde_json::{Value, json};

use crate::Project;

/// One task deleted: `{id, key, name, archived}`.
fn deleted_view(task: &Value, key: &str, archived: bool) -> Value {
    json!({
        "id": task.get("id").cloned().unwrap_or(Value::Null),
        "key": key,
        "name": task.get("name").cloned().unwrap_or_else(|| json!("")),
        "archived": archived,
    })
}

/// What a task has that is worth keeping, in words, for the refusal: its commits, code reviews, pull request and
/// notes. None when it has none of them.
fn history_of(task: &Value) -> Vec<&'static str> {
    let has = |field: &str| {
        task.get(field).is_some_and(|v| match v {
            Value::Null => false,
            Value::Array(a) => !a.is_empty(),
            Value::Object(o) => !o.is_empty(),
            Value::String(s) => !s.is_empty(),
            _ => true,
        })
    };
    [
        ("commit", "a commit"),
        ("commits", "commits"),
        ("code_reviews", "code reviews"),
        ("pr", "a pull request"),
        ("notes", "notes"),
    ]
    .into_iter()
    .filter(|(field, _)| has(field))
    .map(|(_, words)| words)
    .collect()
}

/// Whether `task` waits for `id`: its dependencies name it.
fn waits_for(task: &Value, id: &str) -> bool {
    task.get("dependencies")
        .and_then(Value::as_array)
        .is_some_and(|deps| deps.iter().any(|d| d.as_str() == Some(id)))
}

/// A task's key, from the document's `meta.key` and its number; its ID without them.
fn key_of(document: &Value, task: &Value) -> String {
    let prefix = document
        .get("meta")
        .and_then(|m| m.get("key"))
        .and_then(Value::as_str);
    match (prefix, task.get("number").and_then(Value::as_u64)) {
        (Some(prefix), Some(n)) => task_key(prefix, n),
        _ => task
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
    }
}

/// Delete the tasks `ids` (their IDs as stored: the CLI resolves keys first), each from the working tasks or the
/// archive: `{deleted: [{id, key, name, archived}]}`. Nothing is deleted when any is refused, and every reason is given.
///
/// # Errors
/// No such task; refused (`Error::Refused`): a task in progress or claimed, one another task waits for (named), or,
/// without `force`, one with history worth keeping (said which); task data that can't be read or written.
pub fn delete_tasks(project: &mut Project, ids: &[String], force: bool) -> Result<Value> {
    let mut seen = HashSet::new();
    let ids: Vec<String> = ids
        .iter()
        .filter(|id| seen.insert(id.as_str()))
        .cloned()
        .collect();
    if ids.is_empty() {
        return Err(Error::Invalid("say which tasks to delete".into()));
    }
    let foreign = foreign_dependents(project, &ids)?;
    let by = project.actor().unwrap_or("someone").to_string();
    let now = project.now();
    project.change(|work: &mut ChangeData| {
        let archive = work.archive()?.clone();
        let live: Vec<Value> = work.tasks().clone();
        let archived: Vec<Value> = archive["tasks"].as_array().cloned().unwrap_or_default();
        let found = ProjectTasks {
            live: &live,
            archived: &archived,
        };
        let gone = refused_or_gone(work, &found, &ids, &foreign, force, now)?;
        bury(work, &gone, &by, now)?;
        Ok(json!({
            "deleted": gone
                .iter()
                .map(|(t, key, archived)| deleted_view(t, key, *archived))
                .collect::<Vec<_>>(),
        }))
    })
}

/// The project's working and archived tasks, as read for one deletion.
struct ProjectTasks<'a> {
    live: &'a [Value],
    archived: &'a [Value],
}

impl ProjectTasks<'_> {
    /// Task `id`, and whether it is archived.
    fn get(&self, id: &str) -> Option<(Value, bool)> {
        let is = |t: &&Value| t.get("id").and_then(Value::as_str) == Some(id);
        self.live
            .iter()
            .find(is)
            .map(|t| (t.clone(), false))
            .or_else(|| self.archived.iter().find(is).map(|t| (t.clone(), true)))
    }
}

/// Each registered project's task waiting for one of `ids` (`<project id>:<UUID>`): `(id, its key)`. Read before the
/// change, as it reads other projects.
fn foreign_dependents(project: &Project, ids: &[String]) -> Result<Vec<(String, String)>> {
    let own_id = project
        .store()
        .document()?
        .get("meta")
        .and_then(|m| m.get("id"))
        .and_then(Value::as_str)
        .map(String::from);
    let Some(own_id) = own_id else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    for other in crate::foreign::other_projects(project.root()) {
        let Ok(document) = other.store().document() else {
            continue;
        };
        let tasks = other
            .store()
            .list_tasks()
            .unwrap_or_default()
            .into_iter()
            .chain(other.store().list_archived().unwrap_or_default());
        for task in tasks {
            let task = Value::Object(task.clone());
            for id in ids {
                if waits_for(&task, &format!("{own_id}:{id}")) {
                    found.push((id.clone(), key_of(document, &task)));
                }
            }
        }
    }
    Ok(found)
}

/// The tasks to delete, each with its key and whether it is archived; or why none is: an unknown task, or every
/// refusal (in progress, claimed, waited for here or in `foreign`, history without `force`).
fn refused_or_gone(
    work: &ChangeData,
    found: &ProjectTasks,
    ids: &[String],
    foreign: &[(String, String)],
    force: bool,
    now: i64,
) -> Result<Vec<(Value, String, bool)>> {
    let unknown: Vec<&str> = ids
        .iter()
        .filter(|id| found.get(id).is_none())
        .map(String::as_str)
        .collect();
    if !unknown.is_empty() {
        return Err(Error::NotFound(format!("no task {}", unknown.join(", "))));
    }
    let vocabulary = Vocabulary::of_document(&work.document)?;
    let claims = work
        .claims_store
        .get("claims")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let at = now;
    let mut refusals = Vec::new();
    let mut gone = Vec::new();
    for (id, (task, in_archive)) in ids.iter().filter_map(|id| Some((id, found.get(id)?))) {
        let key = key_of(&work.document, &task);
        if !in_archive && vocabulary.kind_of(task.get("status")) == Some(Kind::Active) {
            refusals.push(format!("{key} is in progress"));
        }
        if let Some(agent) = claims
            .get(id.as_str())
            .and_then(|c| crate::leases::holder(c, at))
        {
            refusals.push(format!("{key} is claimed by {agent}"));
        }
        let dependents: Vec<String> = found
            .live
            .iter()
            .chain(found.archived)
            .filter(|t| {
                let other = t.get("id").and_then(Value::as_str).unwrap_or_default();
                !ids.iter().any(|i| i == other) && waits_for(t, id)
            })
            .map(|t| key_of(&work.document, t))
            .chain(
                foreign
                    .iter()
                    .filter(|(of, _)| of == id)
                    .map(|(_, key)| key.clone()),
            )
            .collect();
        if !dependents.is_empty() {
            refusals.push(format!("{key} is waited for by {}", dependents.join(", ")));
        }
        let history = history_of(&task);
        if !force && !history.is_empty() {
            refusals.push(format!(
                "{key} has {} (--force deletes it anyway)",
                history.join(", ")
            ));
        }
        gone.push((task, key, in_archive));
    }
    if refusals.is_empty() {
        Ok(gone)
    } else {
        Err(Error::Refused(format!(
            "nothing deleted: {}",
            refusals.join("; ")
        )))
    }
}

/// Remove the `gone` tasks from the working tasks and the archive, and leave their tombstones (`meta.deleted`, at
/// `now`), their numbers kept used (`meta.next_number` past the highest).
fn bury(work: &mut ChangeData, gone: &[(Value, String, bool)], by: &str, now: i64) -> Result<()> {
    let gone_ids: Vec<Value> = gone
        .iter()
        .map(|(t, _, _)| t.get("id").cloned().unwrap_or(Value::Null))
        .collect();
    let without = |t: &Value| !gone_ids.contains(&t.get("id").cloned().unwrap_or(Value::Null));
    work.tasks().retain(without);
    if gone.iter().any(|(_, _, archived)| *archived) {
        let archive = work.archive()?;
        if let Some(list) = archive["tasks"].as_array_mut() {
            list.retain(without);
        }
    }
    let mut meta = work.document["meta"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    let highest = gone
        .iter()
        .filter_map(|(t, _, _)| t.get("number").and_then(Value::as_u64))
        .max();
    if let Some(highest) = highest {
        let next = meta.get("next_number").and_then(Value::as_u64).unwrap_or(0);
        if next <= highest {
            meta.insert("next_number".into(), json!(highest + 1));
        }
    }
    let stamp = format_iso(now);
    let mut deleted = meta
        .get("deleted")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    deleted.extend(gone.iter().map(|(task, key, _)| {
        json!({
            "id": task.get("id").cloned().unwrap_or(Value::Null),
            "key": key,
            "at": stamp,
            "by": by,
        })
    }));
    meta.insert("deleted".into(), Value::Array(deleted));
    work.document["meta"] = Value::Object(meta);
    Ok(())
}

#[cfg(test)]
mod tests;
