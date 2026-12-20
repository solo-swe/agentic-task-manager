//! The status changes: each runs as one change of the store, so the task's status,
//! its claim and the records shared by a clone's worktrees (completed, waiting, resolved: [`records`]) change together
//! or not at all. The transitions themselves are [`crate::state`]'s; the lease rules [`crate::leases`]'; a task
//! waiting in another worktree is decided as [`worktrees`] says.

mod decide;
mod follow_ups;
mod next;
mod note;
mod records;
mod todo;
mod worktrees;

pub use decide::{TaskDecision, decide_task};
pub use next::{NextTask, next_task_for};
pub use note::add_task_note;
pub use todo::todo_command;

use atm_common::timings::phase;
use atm_common::{
    Claim, Error, ForeignReference, Person, ProjectRecord, Result, StatusId, Task, TaskId,
    Vocabulary,
};
use atm_db::working::ChangeData;

use follow_ups::{archive_hint_once, newly_ready, stranded};

use crate::leases::{check_holder, expire, overtaken, own_lease_expired};
use crate::project::Project;
use crate::state::{Command, StatusCommand, change_status};
use crate::tasks::{TaskDetails, view_task};

/// For a command an agent runs on its own claimed task (done, release, fail, review, block): the `atm task state` to
/// run it again with, which a claim that just expired explains instead of refusing. None for the others.
fn on_own_claim(command: Command, task_id: &TaskId) -> Option<String> {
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
fn last_archived(archive: &[Task], id: &TaskId) -> Option<Task> {
    archive
        .iter()
        .rev()
        .find(|t| t.id() == Some(id) && !t.is_empty())
        .cloned()
}

/// What a status change did: the task after it, its status before, its claim now, the tasks now ready (after done),
/// the archive hint (at most once a day), a task reopened in a closed sprint, the claims that expired on the way, and
/// the task as `task details` shows it.
#[derive(Debug, Clone)]
pub struct StatusChange {
    /// The task after the change.
    pub task: Task,
    /// Its status before; none when it had none (or not as an ID).
    pub previous: Option<StatusId>,
    /// Its claim now, if it has one.
    pub claim: Option<Claim>,
    /// The tasks now ready (after done).
    pub unblocked: Vec<TaskId>,
    /// The archive hint (after done, at most once a day per clone).
    pub hint: Option<atm_common::archive::ArchiveHint>,
    /// What to do about a task reopened in a closed sprint (T-330).
    pub stranded: Option<String>,
    /// The claims whose lease ran out on the way.
    pub expired: Vec<Claim>,
    /// The task with what is derived for it.
    pub view: Option<TaskDetails>,
}

/// The person a start or a done records on the task (ATM-900): the working copy's user, beside the actor; nothing for
/// another command, or without a user.
fn record_person(task: &mut Task, command: Command, person: Option<&Person>) {
    match (command, person) {
        (Command::Start, Some(person)) => task.record_person_at_start(person),
        (Command::Done, Some(person)) => task.record_person_at_done(person),
        _ => {}
    }
}

/// The tasks as a list to read, and the index of the one with this ID (the first, as `find_task` takes it).
fn snapshot(record: &ProjectRecord, task_id: &TaskId) -> (Vec<Task>, Option<usize>) {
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
    task_id: &TaskId,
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
        let key = crate::reviews::key_of_id(project, task_id);
        return Err(Error::Refused(format!(
            "{key} is reviewed through a code review: `atm review create --task {key} --range BASE..HEAD \
             --summary-file F` opens one and puts it in review; for a review sent back, `atm review round CR-N` \
             (atm docs reviews)"
        )));
    }
    let changed = move_task_status(project, change, task_id, status)?;
    // A person's decision on the task ends the reviews still waiting on it the same way (ATM-1111)
    crate::reviews::follow_task_decision(project, task_id, change)?;
    // Taking it takes its open reviews (ATM-1155)
    if command == Command::Start {
        crate::reviews::take_reviews(project, task_id)?;
    }
    Ok(changed)
}

/// [`change_task_status`] without the rule that an agent's review is a code review: the reviews' own moves, which
/// put a task in review as its review asks (a review opened, a round, an approval that still counts).
///
/// # Errors
/// As [`change_task_status`].
#[allow(clippy::too_many_lines)] // reason: one store change, one step per rule
pub(crate) fn move_task_status(
    project: &mut Project,
    change: &StatusCommand,
    task_id: &TaskId,
    status: Option<&str>,
) -> Result<StatusChange> {
    let command = change.command();
    let actor = project.actor().cloned();
    let agent = actor.as_ref();
    let now = project.now();
    let person = matches!(command, Command::Start | Command::Done)
        .then(|| project.vcs().and_then(|vcs| vcs.user()))
        .flatten();
    let runtime = project.shared_runtime();
    let foreign = |other: &ForeignReference| crate::foreign::status(&*runtime, other);
    // None where the change deferred its error: the store returns that error instead
    let outcome = project.change(|work: &mut ChangeData| {
        let reading = phase("status: vocabulary and archive");
        let vocab = Vocabulary::of_record(&work.record)?;
        let archive = archived_tasks(work)?;
        drop(reading);
        // The archived task with an ID, for the dependency rules (ATM-667); whether there is one, for the messages
        let archived_of = |id: &TaskId| Ok(last_archived(&archive, id));
        let in_archive = |id: &TaskId| -> Result<bool> { Ok(archived_of(id)?.is_some()) };
        let expiring = phase("status: expire claims, apply resolutions");
        let expired = expire(work, &vocab, now);
        worktrees::apply_resolutions(work, &vocab, &archived_of, &foreign, now);
        drop(expiring);
        let here = work.here().clone();
        let snapshotting = phase("status: snapshot the tasks");
        let (tasks, at) = snapshot(&work.record, task_id);
        drop(snapshotting);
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
        // Its own work, which another working copy's start took over (ATM-900): the dropped claim is written first. A
        // review's moves aren't: a review covers its tasks as they are, whoever started them
        if command != Command::Review
            && on_own_claim(command, task_id).is_some()
            && let Some(theirs) = overtaken(&work.record, &vocab, task_id, agent)
        {
            work.defer(theirs);
            return Ok(None);
        }
        if let Some(dup) = change.duplicate_of()
            && !tasks.iter().any(|t| t.id() == Some(dup))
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
            here.worktree.as_ref(),
            command,
        );
        let others: Vec<&Task> = tasks.iter().collect();
        let transition = phase("status: the transition");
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
        record_person(&mut task, command, person.as_ref());
        drop(transition);
        let recording = phase("status: record the change for the clone");
        work.tasks()[at] = task.clone();
        records::record_change(
            &mut work.coordination,
            &here,
            &work.record,
            change,
            &task,
            waits_in,
            agent,
            now,
        );
        drop(recording);
        let _following = phase("status: what follows (ready tasks, the view)");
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
        let lookup = |id: &TaskId| -> Result<Option<Task>> {
            Ok(archive.iter().rev().find(|t| t.id() == Some(id)).cloned())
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
