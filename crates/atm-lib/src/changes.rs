//! The status changes (the Python atm's `lib/status.py`): each runs as one change of the store, so the task's status,
//! its claim and the records shared by a clone's worktrees (completed, waiting, resolved: [`records`]) change together
//! or not at all. The transitions themselves are [`crate::state`]'s; the lease rules [`crate::leases`]'; a task
//! waiting in another worktree is decided as [`worktrees`] says.

mod follow_ups;
mod next;
mod note;
mod records;
mod todo;
mod worktrees;

pub use next::{NextTask, next_task_for};
pub use note::add_task_note;
pub use todo::todo_command;

use atm_common::time::format_iso;
use atm_common::{Error, Result, Task, Vocabulary, task_id as id_of};
use atm_db::working::ChangeData;
use serde_json::Value;

use follow_ups::{archive_hint_once, newly_ready, stranded};

use crate::leases::{check_holder, expire, own_lease_expired, section};
use crate::project::Project;
use crate::state::{Command, Options, change_status};
use crate::tasks::{TaskView, view_task};

/// For a command an agent runs on its own claimed task (done, release, fail, review, block): the `atm task state` to
/// run it again with, which a claim that just expired explains instead of refusing. None for the others.
fn on_own_claim(command: Command, task_id: &str) -> Option<String> {
    let state = match command {
        Command::Done => "done",
        Command::Review => "in_review",
        Command::Block => "blocked",
        Command::Release | Command::Fail => "todo",
        _ => return None,
    };
    Some(format!("atm task state {task_id} {state}"))
}

/// The archived task with this ID, the last of them (as the archive keeps the newest copy last); none for an empty one.
fn last_archived(archive: &[Task], id: &str) -> Option<Task> {
    archive
        .iter()
        .rev()
        .find(|t| id_of(t) == Some(id) && !t.is_empty())
        .cloned()
}

/// What a status change did: the task after it, its status before, its claim now, the tasks now ready (after done),
/// the archive hint (at most once a day), a task reopened in a closed sprint, the claims that expired on the way, and
/// the task as `task details` shows it.
#[derive(Debug, Clone)]
pub struct StatusChange {
    /// The task after the change.
    pub task: Task,
    /// Its status before.
    pub previous: Value,
    /// Its claim now (null without one).
    pub claim: Value,
    /// The tasks now ready (after done).
    pub unblocked: Vec<String>,
    /// The archive hint (after done, at most once a day per clone).
    pub hint: Option<Value>,
    /// What to do about a task reopened in a closed sprint (T-330).
    pub stranded: Option<String>,
    /// The claims whose lease ran out on the way.
    pub expired: Vec<Value>,
    /// The task with what is derived for it.
    pub view: Option<TaskView>,
}

/// The tasks as a list to read, and the index of the one with this ID (the first, as `find_task` takes it).
fn snapshot(document: &Value, task_id: &str) -> (Vec<Task>, Option<usize>) {
    let tasks: Vec<Task> = document["tasks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .cloned()
        .collect();
    let at = document["tasks"].as_array().and_then(|list| {
        list.iter()
            .position(|t| t.get("id").and_then(Value::as_str) == Some(task_id))
    });
    (tasks, at)
}

/// The archived tasks a change can see (its own read of the archive).
fn archived_tasks(work: &mut ChangeData) -> Result<Vec<Task>> {
    Ok(work.archive()?["tasks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .cloned()
        .collect())
}

/// One status command on a task, as the project's actor.
///
/// # Errors
/// What the state machine or the claims refuse; an unknown task (it says when the task is archived); a store error;
/// an agent's move to review with no code review the task waits on (ATM-770).
pub fn change_task_status(
    project: &mut Project,
    command: Command,
    task_id: &str,
    options: &Options,
) -> Result<StatusChange> {
    // An agent's review is a code review (ATM-770): the dashboard decides a task through one, so a task asked into
    // review without one would wait on a decision nobody there can make. Opening the review puts the task in review
    // (`atm review create`, `atm review round`, which move it with [`move_task_status`]); a person may still ask for
    // it, and decide it, themselves
    if command == Command::Review
        && atm_common::edits::is_agent(project.actor())
        && crate::reviews::awaited_reviews(project, task_id)?
            .is_some_and(|awaited| awaited.is_empty())
    {
        let key = crate::reviews::task_reference(project, task_id);
        return Err(Error::Refused(format!(
            "{key} is reviewed through a code review: `atm review create --task {key} --range BASE..HEAD \
             --summary-file F` opens one and puts it in review; for a review sent back, `atm review round CR-N` \
             (atm docs reviews)"
        )));
    }
    move_task_status(project, command, task_id, options)
}

/// [`change_task_status`] without the rule that an agent's review is a code review: the reviews' own moves, which
/// put a task in review as its review asks (a review opened, a round, a live review's approval).
///
/// # Errors
/// As [`change_task_status`].
#[allow(clippy::too_many_lines)] // reason: one store change, one step per rule, in the order the Python atm runs them
pub(crate) fn move_task_status(
    project: &mut Project,
    command: Command,
    task_id: &str,
    options: &Options,
) -> Result<StatusChange> {
    let agent = project.actor().map(String::from);
    let agent = agent.as_deref();
    let now = project.now();
    let stamp = format_iso(now);
    // None where the change deferred its error: the store returns that error instead
    let outcome = project.change(|work: &mut ChangeData| {
        let vocab = Vocabulary::of_document(&work.document)?;
        let archive = archived_tasks(work)?;
        // The archived task with an ID, for the dependency rules (ATM-667); whether there is one, for the messages
        let archived_of = |id: &str| Ok(last_archived(&archive, id));
        let in_archive = |id: &str| -> Result<bool> { Ok(archived_of(id)?.is_some()) };
        let expired = expire(work, &vocab, now);
        worktrees::apply_resolutions(work, &vocab, &archived_of, now);
        let here = work.here().clone();
        let (tasks, at) = snapshot(&work.document, task_id);
        let Some(at) = at else {
            return Err(crate::lookup::no_task(task_id, in_archive(task_id)?));
        };
        if let Some(then) = on_own_claim(command, task_id)
            && let Some(own) = own_lease_expired(
                &expired,
                &work.document,
                &vocab,
                task_id,
                agent,
                Some(&then),
            )
        {
            // The expiry is written first, so `atm task details` agrees with the error
            work.defer(own);
            return Ok(None);
        }
        check_holder(
            section(&mut work.claims_store, "claims"),
            task_id,
            agent,
            command.name(),
        )?;
        if let Some(dup) = options.duplicate_of.as_deref().filter(|d| !d.is_empty())
            && !tasks.iter().any(|t| id_of(t) == Some(dup))
            && !in_archive(dup)?
        {
            return Err(Error::Invalid(format!(
                "{task_id} can't be a duplicate of {dup}, which doesn't exist"
            )));
        }
        let mut task = tasks[at].clone();
        let waits_in = worktrees::adopt_waiting(
            &mut task,
            &vocab,
            &work.claims_store,
            here.worktree.as_deref(),
            command,
        );
        let others: Vec<&Task> = tasks.iter().collect();
        let previous = change_status(
            &mut task,
            command,
            options,
            &vocab,
            &others,
            agent,
            &stamp,
            &archived_of,
        )?;
        work.tasks()[at] = Value::Object(task.clone());
        let document = work.document.clone();
        records::record_change(
            &mut work.claims_store,
            &here,
            &document,
            command,
            &task,
            options,
            waits_in,
            agent,
            now,
        );
        let (all, _) = snapshot(&work.document, task_id);
        let all_refs: Vec<&Task> = all.iter().collect();
        let (unblocked, hint) = if command == Command::Done {
            let ready = newly_ready(&vocab, &all_refs, task_id, &archived_of)?;
            (ready, archive_hint_once(work, &vocab, now))
        } else {
            (Vec::new(), None)
        };
        let stranded = (command == Command::Reopen)
            .then(|| stranded(&vocab, &task, task_id))
            .flatten();
        let lookup = |id: &str| -> Result<Option<Task>> {
            Ok(archive.iter().rev().find(|t| id_of(t) == Some(id)).cloned())
        };
        let view = view_task(&all[at], false, &all_refs, &lookup, &vocab)?;
        let claim = section(&mut work.claims_store, "claims")
            .get(task_id)
            .cloned()
            .unwrap_or(Value::Null);
        // The task as it is shown: its key with it (ATM-557), never stored
        let task = atm_common::keys::with_key(&work.document, &task);
        Ok(Some(StatusChange {
            task,
            previous,
            claim,
            unblocked,
            hint,
            stranded,
            expired,
            view: Some(view),
        }))
    })?;
    outcome.ok_or_else(|| Error::failed(format!("no change to {task_id}")))
}

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
