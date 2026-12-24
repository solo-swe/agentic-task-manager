use std::path::Path;

use atm_common::inbox::Inbox;
use atm_common::sha256::sha256;
use atm_common::{Collection, Result, TaskId};
use serde_json::{Value, json};

use super::super::files::{read_json, stored_inbox};
use super::super::paths::Paths;

/// The UUID the task of item `item` (`IN-3`) gets in the project `project`: the same in every clone.
#[must_use]
pub fn item_uuid(project: &str, item: &str) -> String {
    let digest = sha256(format!("atm inbox migration\0{project}\0{item}").as_bytes());
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    uuid::Builder::from_custom_bytes(bytes)
        .into_uuid()
        .hyphenated()
        .to_string()
}

fn in_own_shape(path: &Path) -> bool {
    read_json(path)
        .is_some_and(|d| d.get("tasks").is_none() && d.get("items").is_some_and(Value::is_array))
}

fn tasks_of(inbox: &Inbox, project: &str) -> Result<Vec<Value>> {
    inbox
        .items()
        .iter()
        .map(|item| {
            let name = item.id().map(ToString::to_string).unwrap_or_default();
            let id = TaskId::parse(&item_uuid(project, &name))?;
            Ok(json!(item.to_task(&id)))
        })
        .collect()
}

/// The inbox's files rewritten as task files of the `inbox` collection, under the task folder's lock (the caller's):
/// the files it rewrote (to stage) and how many items they held. Nothing when neither is in the inbox's own shape.
///
/// # Errors
/// When a file can't be read as an inbox, or written.
pub fn rewrite_inbox(paths: &Paths) -> Result<Option<(Vec<std::path::PathBuf>, usize)>> {
    let inbox = paths.of_collection(Collection::Inbox);
    let (working, archive) = (inbox.tasks.clone(), inbox.archive());
    let rewriting: Vec<bool> = [&working, &archive]
        .iter()
        .map(|p| in_own_shape(p))
        .collect();
    if !rewriting.contains(&true) {
        return Ok(None);
    }
    let meta = read_json(&paths.tasks)
        .and_then(|d| d.get("meta").cloned())
        .unwrap_or_default();
    let setting = |name: &str| meta.get(name).and_then(Value::as_str).map(String::from);
    let project = setting("id").or_else(|| setting("key")).unwrap_or_default();
    let own = |path: &Path, rewrite: bool| {
        if rewrite {
            stored_inbox(path)
        } else {
            Ok(Inbox::empty())
        }
    };
    let (items, archived) = (own(&working, rewriting[0])?, own(&archive, rewriting[1])?);
    let next = items.next_number().max(archived.next_number());
    let mut collection = json!({ "collection": Collection::Inbox, "next_number": next });
    if let Some(format) = meta.get("format") {
        collection["format"] = format.clone();
    }
    if let Some(key) = setting("key") {
        collection["key"] = json!(key);
    }
    let mut written = Vec::new();
    let mut count = 0;
    for ((path, inbox), rewrite) in [(&working, &items), (&archive, &archived)]
        .into_iter()
        .zip(rewriting)
    {
        if !rewrite {
            continue;
        }
        let meta = if *path == working {
            collection.clone()
        } else {
            json!({ "collection": Collection::Inbox })
        };
        let document = json!({ "meta": meta, "tasks": tasks_of(inbox, &project)? });
        super::write_json(path, &document)?;
        count += inbox.items().len();
        written.push(path.clone());
    }
    Ok(Some((written, count)))
}

#[cfg(test)]
mod tests;
