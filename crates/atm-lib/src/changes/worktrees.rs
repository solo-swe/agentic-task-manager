//! A task waiting in one worktree, decided in another (T-204): the decision applies here as it would there, and is
//! kept until the worktree it waits in applies it to its own copy.

use atm_common::py::truthy;
use atm_common::rules::ArchivedTask;
use atm_common::time::format_iso;
use atm_common::{Kind, Task, Vocabulary, task_id as id_of};
use atm_db::working::ChangeData;
use serde_json::{Map, Value};

use super::snapshot;
use crate::leases::section;
use crate::state::{Command, Options, change_status};

/// The kinds a task waiting in another worktree must have there for a decision made here to apply to it.
fn remote_kinds(command: Command) -> Option<&'static [Kind]> {
    match command {
        Command::Unblock => Some(&[Kind::Blocked]),
        Command::Skip => Some(&[Kind::Blocked, Kind::Review]),
        Command::Done | Command::Drop => Some(&[Kind::Review]),
        _ => None,
    }
}

/// Apply what was decided in another worktree about a task waiting in this one (`resolved`): the answer, the passed
/// or rejected review, the skip, as if given here at `now`. A task changed here in the meantime is left as it is.
pub(super) fn apply_resolutions(
    work: &mut ChangeData,
    vocab: &Vocabulary,
    archived: &ArchivedTask,
    now: i64,
) {
    let here = work.here().worktree.clone();
    let resolved = section(&mut work.claims_store, "resolved").clone();
    for (task_id, record) in resolved {
        if record.get("worktree").and_then(Value::as_str) != here.as_deref() || !record.is_object()
        {
            continue;
        }
        section(&mut work.claims_store, "resolved").shift_remove(&task_id);
        let (tasks, Some(at)) = snapshot(&work.document, &task_id) else {
            continue;
        };
        let Some(command) = record
            .get("command")
            .and_then(Value::as_str)
            .and_then(|c| Command::ALL.into_iter().find(|k| k.name() == c))
        else {
            continue;
        };
        let answers: Vec<String> = record
            .get("answers")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(atm_common::py::py_str)
            .collect();
        let options = Options {
            reason: record
                .get("reason")
                .and_then(Value::as_str)
                .map(String::from),
            answers,
            ..Options::default()
        };
        let mut task = tasks[at].clone();
        let others: Vec<&Task> = tasks.iter().collect();
        let by = record.get("by").and_then(Value::as_str);
        if change_status(
            &mut task,
            command,
            &options,
            vocab,
            &others,
            by,
            &format_iso(now),
            archived,
        )
        .is_ok()
        {
            work.tasks()[at] = Value::Object(task);
        }
    }
}

/// When the task waits in another worktree (blocked or in review there) but not here, and `command` decides it:
/// give this copy the waiting state, so the command applies here as it would there. Returns the worktree it waits in.
pub(super) fn adopt_waiting(
    task: &mut Task,
    vocab: &Vocabulary,
    store: &Map<String, Value>,
    here: Option<&str>,
    command: Command,
) -> Option<Value> {
    let kinds = remote_kinds(command)?;
    let record = store.get("waiting")?.get(id_of(task)?)?.as_object()?;
    if record.get("worktree").and_then(Value::as_str) == here {
        return None;
    }
    let kind_here = vocab.kind_of(task.get("status"));
    if kind_here.is_some_and(|k| kinds.contains(&k)) {
        return None; // it waits here too: decided here as usual
    }
    if !vocab
        .kind_of(record.get("status"))
        .is_some_and(|k| kinds.contains(&k))
    {
        return None;
    }
    task.insert("status".into(), record["status"].clone());
    for key in ["waiting_on", "questions", "review_state"] {
        if let Some(value) = record.get(key).filter(|v| truthy(v)) {
            task.insert(key.into(), value.clone());
        }
    }
    Some(record.get("worktree").cloned().unwrap_or(Value::Null))
}

#[cfg(test)]
mod tests;
