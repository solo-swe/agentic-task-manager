//! A task's pull request (`atm vcs pr`), its merge (`atm vcs pushed`), and the releases a merge completes (DM-4.3,
//! SR-3.7): tasks are In PR, then Merged, and a planned release is released once all its tasks are merged.

use atm_common::edits::touch;
use atm_common::py::{py_str, repr_str};
use atm_common::repository::web_address;
use atm_common::time::parse_iso;
use atm_common::{Error, Kind, Result, Task, Vocabulary};
use atm_db::working::ChangeData;
use serde_json::{Map, Value, json};

use crate::lookup::task_at;
use crate::project::Project;

/// `atm vcs pr`: the PR that contains the tasks (DM-4.3: they are then In PR), a merge recorded before forgotten.
/// Returns the task IDs.
///
/// # Errors
/// A number that isn't positive, an address that isn't http(s) (the dashboard links to it: never `javascript:` or
/// `data:`, docs/security-review.md F9), an unknown task (then none is recorded).
pub fn record_pr(
    project: &mut Project,
    ids: &[String],
    number: i64,
    url: &str,
) -> Result<Vec<String>> {
    if number <= 0 {
        return Err(Error::Invalid(
            "--number must be a positive whole number".into(),
        ));
    }
    if !web_address(url) {
        return Err(Error::Invalid(format!(
            "--url must be an http:// or https:// address, not {}",
            repr_str(url)
        )));
    }
    let actor = project.actor().map(String::from);
    let stamp = project.now_iso();
    project.change(|work: &mut ChangeData| {
        let found = ids
            .iter()
            .map(|id| task_at(work, id))
            .collect::<Result<Vec<usize>>>()?;
        let mut recorded = Vec::new();
        for at in found {
            if let Some(task) = work.tasks()[at].as_object_mut() {
                task.insert("pr".into(), json!({"number": number, "url": url}));
                task.shift_remove("merged_at");
                touch(task, actor.as_deref(), &stamp);
                recorded.push(task.get("id").map(py_str).unwrap_or_default());
            }
        }
        Ok(recorded)
    })
}

fn pr_number(task: &Value) -> Option<i64> {
    task.get("pr")
        .filter(|p| p.is_object())
        .and_then(|p| p.get("number"))
        .and_then(Value::as_i64)
}

/// Release the planned releases the merged PR completes (SR-3.7): every task of the release in tasks.json (its own
/// release, or its sprint's) is merged, in this PR or another (T-486); archived and skipped tasks don't hold it back.
/// Returns the released IDs and, for the others, the tasks still keeping them planned.
fn release_with_merge(
    document: &mut Value,
    merged: &[usize],
    pr: i64,
    at: &str,
) -> Result<(Vec<String>, Map<String, Value>)> {
    let vocab = Vocabulary::of_document(document)?;
    let tasks: Vec<Task> = document["tasks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .cloned()
        .collect();
    let all = document["tasks"].as_array().cloned().unwrap_or_default();
    let touched: Vec<Value> = merged
        .iter()
        .filter_map(|i| all[*i].as_object())
        .filter_map(|t| vocab.effective_release(t))
        .collect();
    let url = merged.iter().find_map(|i| {
        all[*i]
            .get("pr")
            .and_then(|p| p.get("url"))
            .filter(|u| u.is_string())
            .cloned()
    });
    let (mut released, mut pending) = (Vec::new(), Map::new());
    // Not `document["meta"]`: indexing a missing key for change would add a null meta
    let Some(entries) = document
        .get_mut("meta")
        .and_then(|m| m.get_mut("releases"))
        .and_then(Value::as_array_mut)
    else {
        return Ok((released, pending));
    };
    for release in entries.iter_mut().filter_map(Value::as_object_mut) {
        let Some(id) = release.get("id").cloned().filter(|id| touched.contains(id)) else {
            continue;
        };
        if release
            .get("state")
            .and_then(Value::as_str)
            .unwrap_or("planned")
            != "planned"
        {
            continue;
        }
        let mine: Vec<&Task> = tasks
            .iter()
            .filter(|t| vocab.effective_release(t).as_ref() == Some(&id))
            .filter(|t| vocab.kind_of(t.get("status")) != Some(Kind::Skipped))
            .collect();
        let waiting: Vec<Value> = mine
            .iter()
            .filter(|t| !t.get("merged_at").is_some_and(atm_common::py::truthy))
            .map(|t| t.get("id").cloned().unwrap_or(Value::Null))
            .collect();
        if !waiting.is_empty() {
            pending.insert(py_str(&id), Value::Array(waiting));
            continue;
        }
        // Released when its last task was merged: this merge, or a later one recorded before it
        let last = mine
            .iter()
            .filter_map(|t| t.get("merged_at").and_then(Value::as_str))
            .filter_map(|m| parse_iso(m).map(|when| (when, m)))
            .max_by_key(|(when, _)| *when)
            .map_or(at, |(_, m)| m);
        release.insert("state".into(), json!("released"));
        let mut record = Map::new();
        record.insert("number".into(), json!(pr));
        if let Some(url) = &url {
            record.insert("url".into(), url.clone());
        }
        release.insert("pr".into(), Value::Object(record));
        release.insert("released_at".into(), json!(last));
        released.push(py_str(&id));
    }
    Ok((released, pending))
}

/// `atm vcs pushed`: PR `pr` was merged (at `at`, default now), on every task that records it (DM-4.3: they are then
/// Merged); the releases it completes are released. Returns `{pr, tasks, already, released, pending}`.
///
/// # Errors
/// A time that isn't one, no task in that PR.
pub fn record_merge(project: &mut Project, pr: i64, at: Option<&str>) -> Result<Value> {
    if let Some(at) = at
        && parse_iso(at).is_none()
    {
        return Err(Error::Invalid(format!(
            "--at needs a time like 2026-10-24T18:00:00Z, not {}",
            repr_str(at)
        )));
    }
    let actor = project.actor().map(String::from);
    let stamp = project.now_iso();
    project.change(|work: &mut ChangeData| {
        let in_pr: Vec<usize> = work.document["tasks"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .filter(|(_, t)| t.is_object() && pr_number(t) == Some(pr))
            .map(|(i, _)| i)
            .collect();
        if in_pr.is_empty() {
            return Err(Error::failed(format!("no task records PR #{pr} (atm vcs pr records it)")));
        }
        let when = at.map_or_else(|| stamp.clone(), String::from);
        let (mut changed, mut already) = (Vec::new(), Vec::new());
        for i in &in_pr {
            let Some(task) = work.tasks()[*i].as_object_mut() else {
                continue;
            };
            let id = task.get("id").cloned().unwrap_or(Value::Null);
            if task.get("merged_at").is_some_and(atm_common::py::truthy) {
                already.push(id);
            } else {
                task.insert("merged_at".into(), json!(when));
                touch(task, actor.as_deref(), &stamp);
                changed.push(id);
            }
        }
        let (released, pending) = release_with_merge(&mut work.document, &in_pr, pr, &when)?;
        Ok(json!({"pr": pr, "tasks": changed, "already": already, "released": released, "pending": pending}))
    })
}

#[cfg(test)]
mod tests;
