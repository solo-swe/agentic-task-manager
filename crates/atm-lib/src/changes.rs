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

use atm_common::{
    Claim, Error, ForeignReference, ProjectRecord, Result, Task, Vocabulary, task_id as id_of,
};
use atm_db::working::ChangeData;

use follow_ups::{archive_hint_once, newly_ready, stranded};

use crate::leases::{check_holder, expire, own_lease_expired};
use crate::project::Project;
use crate::state::{Command, StatusCommand, change_status};
use crate::tasks::{TaskDetails, view_task};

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
    /// Its status before; none when it had none (or not as text).
    pub previous: Option<String>,
    /// Its claim now, if it has one.
    pub claim: Option<Claim>,
    /// The tasks now ready (after done).
    pub unblocked: Vec<String>,
    /// The archive hint (after done, at most once a day per clone).
    pub hint: Option<atm_common::archive::ArchiveHint>,
    /// What to do about a task reopened in a closed sprint (T-330).
    pub stranded: Option<String>,
    /// The claims whose lease ran out on the way.
    pub expired: Vec<Claim>,
    /// The task with what is derived for it.
    pub view: Option<TaskDetails>,
}

/// The tasks as a list to read, and the index of the one with this ID (the first, as `find_task` takes it).
fn snapshot(record: &ProjectRecord, task_id: &str) -> (Vec<Task>, Option<usize>) {
    let tasks = record.tasks().to_vec();
    let at = tasks.iter().position(|t| t.id() == Some(task_id));
    (tasks, at)
}

/// The archived tasks a change can see (its own read of the archive).
fn archived_tasks(work: &mut ChangeData) -> Result<Vec<Task>> {
    Ok(work.archive()?.tasks().to_vec())
}

/// One status command on a task, as the project's actor, into `status` when the kind it goes to has several
/// (`--status`).
///
/// # Errors
/// What the state machine or the claims refuse; an unknown task (it says when the task is archived); a store error;
/// an agent's move to review with no code review the task waits on (ATM-770).
pub fn change_task_status(
    project: &mut Project,
    change: &StatusCommand,
    task_id: &str,
    status: Option<&str>,
) -> Result<StatusChange> {
    let command = change.command();
    // An agent's review is a code review (ATM-770): the dashboard decides a task through one, so a task asked into
    // review without one would wait on a decision nobody there can make. Opening the review puts the task in review
    // (`atm review create`, `atm review round`, which move it with [`move_task_status`]); a person may still ask for
    // it, and decide it, themselves
    if command == Command::Review
        && project.by_agent()
        && crate::reviews::awaited_reviews(project, task_id)?.is_empty()
    {
        let key = crate::reviews::task_reference(project, task_id);
        return Err(Error::Refused(format!(
            "{key} is reviewed through a code review: `atm review create --task {key} --range BASE..HEAD \
             --summary-file F` opens one and puts it in review; for a review sent back, `atm review round CR-N` \
             (atm docs reviews)"
        )));
    }
    move_task_status(project, change, task_id, status)
}

/// [`change_task_status`] without the rule that an agent's review is a code review: the reviews' own moves, which
/// put a task in review as its review asks (a review opened, a round, a live review's approval).
///
/// # Errors
/// As [`change_task_status`].
#[allow(clippy::too_many_lines)] // reason: one store change, one step per rule, in the order the Python atm runs them
pub(crate) fn move_task_status(
    project: &mut Project,
    change: &StatusCommand,
    task_id: &str,
    status: Option<&str>,
) -> Result<StatusChange> {
    let command = change.command();
    let actor = project.actor().cloned();
    let name = actor.as_ref().map(ToString::to_string);
    let agent = name.as_deref();
    let now = project.now();
    let runtime = project.shared_runtime();
    let foreign = |other: &ForeignReference| crate::foreign::status(&*runtime, other);
    // None where the change deferred its error: the store returns that error instead
    let outcome = project.change(|work: &mut ChangeData| {
        let vocab = Vocabulary::of_record(&work.record)?;
        let archive = archived_tasks(work)?;
        // The archived task with an ID, for the dependency rules (ATM-667); whether there is one, for the messages
        let archived_of = |id: &str| Ok(last_archived(&archive, id));
        let in_archive = |id: &str| -> Result<bool> { Ok(archived_of(id)?.is_some()) };
        let expired = expire(work, &vocab, now);
        worktrees::apply_resolutions(work, &vocab, &archived_of, &foreign, now);
        let here = work.here().clone();
        let (tasks, at) = snapshot(&work.record, task_id);
        let Some(at) = at else {
            return Err(crate::lookup::no_task(task_id, in_archive(task_id)?));
        };
        if let Some(then) = on_own_claim(command, task_id)
            && let Some(own) =
                own_lease_expired(&expired, &work.record, &vocab, task_id, agent, Some(&then))
        {
            // The expiry is written first, so `atm task details` agrees with the error
            work.defer(own);
            return Ok(None);
        }
        check_holder(&work.coordination, task_id, agent, command.name())?;
        if let Some(dup) = change.duplicate_of().map(atm_common::TaskId::as_str)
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
            &work.coordination,
            here.worktree.as_deref(),
            command,
        );
        let others: Vec<&Task> = tasks.iter().collect();
        let previous = change_status(
            &mut task,
            change,
            status,
            &vocab,
            &others,
            actor.as_ref(),
            now,
            &archived_of,
            &foreign,
        )?;
        work.tasks()[at] = task.clone();
        let record = work.record.clone();
        records::record_change(
            &mut work.coordination,
            &here,
            &record,
            change,
            &task,
            waits_in,
            agent,
            now,
        );
        let (all, _) = snapshot(&work.record, task_id);
        let all_refs: Vec<&Task> = all.iter().collect();
        let (unblocked, hint) = if command == Command::Done {
            let ready = newly_ready(&vocab, &all_refs, task_id, &archived_of, &foreign)?;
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
        let view = view_task(&all[at], false, &all_refs, &lookup, &foreign, &vocab)?;
        let claim = work.coordination.claim(task_id);
        // The task as it is shown: its key with it (ATM-557), never stored
        let task = atm_common::keys::with_key(&work.record, &task);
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
