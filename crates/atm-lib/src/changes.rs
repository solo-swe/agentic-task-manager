mod conversation;
mod decide;
mod follow_ups;
mod next;
mod note;
mod records;
pub(crate) mod scope;
mod todo;
mod worktrees;

pub use conversation::{
    CommentReceipt, CommentRequest, ThreadAnswer, comment_on_task, resolve_task_thread, thread_of,
};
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

use crate::leases::{expire, overtaken};
use crate::project::Project;
use crate::state::{Command, StatusCommand, change_status};
use crate::tasks::{TaskDetails, view_task};

fn on_own_claim(command: Command) -> bool {
    matches!(
        command,
        Command::Done | Command::Review | Command::Block | Command::Release | Command::Fail
    )
}

fn taken_over_from(
    coordination: &atm_common::CoordinationRecord,
    task: &Task,
    task_id: &TaskId,
    kind: Option<atm_common::Kind>,
    command: Command,
    actor: Option<&atm_common::Actor>,
) -> Option<atm_common::Actor> {
    let holder = coordination
        .claim(task_id)
        .and_then(|claim| claim.agent().cloned());
    let starter = (command == Command::Start && kind == Some(atm_common::Kind::Active))
        .then(|| task.started_by().filter(|by| **by != "").cloned())
        .flatten();
    holder.or(starter).filter(|from| Some(from) != actor)
}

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

fn record_person(task: &mut Task, command: Command, person: Option<&Person>) {
    match (command, person) {
        (Command::Start, Some(person)) => task.record_person_at_start(person),
        (Command::Done, Some(person)) => task.record_person_at_done(person),
        _ => {}
    }
}

fn snapshot(record: &ProjectRecord, task_id: &TaskId) -> (Vec<Task>, Option<usize>) {
    let tasks = record.tasks().to_vec();
    let at = tasks.iter().position(|t| t.id() == Some(task_id));
    (tasks, at)
}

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
    let changed = apply_status(project, change, task_id, status)?;
    crate::undo::record_status(project, task_id, change);
    Ok(changed)
}

pub(crate) fn apply_status(
    project: &mut Project,
    change: &StatusCommand,
    task_id: &TaskId,
    status: Option<&str>,
) -> Result<StatusChange> {
    let command = change.command();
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
    crate::reviews::follow_task_decision(project, task_id, change)?;
    if command == Command::Start {
        crate::reviews::take_reviews(project, task_id)?;
    }
    Ok(changed)
}

pub(crate) fn change_holding<T>(
    project: &mut Project,
    values: &[atm_db::HeldValue],
    mut rule: impl FnMut(&mut ChangeData) -> Result<T>,
) -> Result<T> {
    retried(|| {
        let Some(scope) = scope::TaskScope::holding(project, values)? else {
            return project.change(&mut rule);
        };
        project.write_task_changes(|| {
            let mut work = scope.change_data(atm_common::CoordinationRecord::default());
            let out = rule(&mut work)?;
            let held = scope.every_held_task();
            Ok((scope.changes_making(&work.record, &held, &[]), out))
        })
    })
}

pub(crate) fn change_named<T>(
    project: &mut Project,
    named: &[TaskId],
    rule: impl FnMut(&mut ChangeData) -> Result<T>,
) -> Result<T> {
    change_scoped(
        project,
        |project| scope::TaskScope::read(project, named, &project.local_record().read()),
        rule,
    )
}

pub(crate) fn change_every_task<T>(
    project: &mut Project,
    rule: impl FnMut(&mut ChangeData) -> Result<T>,
) -> Result<T> {
    change_scoped(project, scope::TaskScope::every_task, rule)
}

fn change_scoped<T>(
    project: &mut Project,
    read: impl Fn(&Project) -> Result<scope::TaskScope>,
    mut rule: impl FnMut(&mut ChangeData) -> Result<T>,
) -> Result<T> {
    let (out, deferred) = retried(|| {
        let scope = read(project)?;
        project.write_changes(|coordination| {
            let mut work = scope.change_data(std::mem::take(coordination));
            let ruled = rule(&mut work);
            *coordination = std::mem::take(&mut work.coordination);
            let out = ruled?;
            let changes = scope.changes_making(&work.record, &scope.every_held_task(), &[]);
            Ok((changes, (out, work.take_deferred())))
        })
    })?;
    deferred.map_or(Ok(out), Err)
}

const TRIES: u32 = 50;

pub(crate) fn retried<T>(mut attempt: impl FnMut() -> Result<T>) -> Result<T> {
    let mut tries = 1;
    loop {
        match attempt() {
            Err(Error::Conflict(_)) if tries < TRIES => tries += 1,
            done => return done,
        }
    }
}

pub(crate) fn move_task_status(
    project: &mut Project,
    change: &StatusCommand,
    task_id: &TaskId,
    status: Option<&str>,
) -> Result<StatusChange> {
    let command = change.command();
    let actor = project.actor().cloned();
    let now = project.now();
    let person = matches!(command, Command::Start | Command::Done)
        .then(|| project.vcs().and_then(|vcs| vcs.user()))
        .flatten();
    let runtime = project.shared_runtime();
    let foreign = |other: &ForeignReference| crate::foreign::status(&*runtime, other);
    let mut named = vec![task_id.clone()];
    named.extend(change.duplicate_of().cloned());
    let (outcome, deferred) = retried(|| {
        let reading = phase("status: the tasks it reads");
        let scope = scope::TaskScope::read(project, &named, &project.local_record().read())?;
        drop(reading);
        let hints = scope.is_whole() && crate::archive::keeps_an_archive(project).is_ok();
        project.write_changes(|coordination| {
            let mut work = scope.change_data(std::mem::take(coordination));
            let ruled = status_rules(
                &mut work,
                &StatusAsk {
                    change,
                    task_id,
                    status,
                    actor: actor.as_ref(),
                    person: person.as_ref(),
                    now,
                    hints,
                },
                &foreign,
            );
            *coordination = std::mem::take(&mut work.coordination);
            let (outcome, touched) = ruled?;
            let _writing = phase("status: the change set");
            Ok((
                scope.changes(&work.record, &touched),
                (outcome, work.take_deferred()),
            ))
        })
    })?;
    if let Some(error) = deferred {
        return Err(error);
    }
    outcome.ok_or_else(|| Error::failed(format!("no change to {task_id}")))
}

struct StatusAsk<'a> {
    change: &'a StatusCommand,
    task_id: &'a TaskId,
    status: Option<&'a str>,
    actor: Option<&'a atm_common::Actor>,
    person: Option<&'a Person>,
    now: atm_common::Instant,
    hints: bool,
}

#[allow(clippy::too_many_lines, reason = "one change, one step per rule")]
fn status_rules(
    work: &mut ChangeData,
    ask: &StatusAsk,
    foreign: &dyn Fn(&ForeignReference) -> Option<atm_common::rules::ForeignDependency>,
) -> Result<(Option<StatusChange>, Vec<TaskId>)> {
    let StatusAsk {
        change,
        task_id,
        status,
        actor,
        person,
        now,
        hints,
    } = *ask;
    let command = change.command();
    let agent = actor;
    let archives = hints;
    {
        let reading = phase("status: vocabulary and archive");
        let vocab = Vocabulary::of_record(&work.record)?;
        let archive = archived_tasks(work)?;
        drop(reading);
        let archived_of = |id: &TaskId| Ok(last_archived(&archive, id));
        let in_archive = |id: &TaskId| -> Result<bool> { Ok(archived_of(id)?.is_some()) };
        let expiring = phase("status: expire claims, apply resolutions");
        let expired = expire(work, &vocab, now);
        let mut touched: Vec<TaskId> = expired.iter().filter_map(|c| c.task().cloned()).collect();
        touched.extend(worktrees::apply_resolutions(
            work,
            &vocab,
            &archived_of,
            foreign,
            now,
        ));
        drop(expiring);
        let here = work.here().clone();
        let snapshotting = phase("status: snapshot the tasks");
        let (tasks, at) = snapshot(&work.record, task_id);
        drop(snapshotting);
        let Some(at) = at else {
            return Err(crate::lookup::no_task(task_id, in_archive(task_id)?));
        };
        if command != Command::Review
            && on_own_claim(command)
            && let Some(theirs) = overtaken(&work.record, &vocab, task_id, agent)
        {
            work.defer(theirs);
            return Ok((None, touched));
        }
        touched.push(task_id.clone());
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
        let kind = task.kind(&vocab);
        let taken_from = taken_over_from(&work.coordination, &task, task_id, kind, command, agent);
        if on_own_claim(command)
            && kind == Some(atm_common::Kind::Todo)
            && agent.is_some_and(|a| crate::lifecycle::lapsed_for(&task, a))
        {
            change_status(
                &mut task,
                &StatusCommand::Start,
                None,
                &vocab,
                &others,
                agent,
                now,
                &archived_of,
                foreign,
            )?;
        }
        let previous = if command == Command::Start
            && kind == Some(atm_common::Kind::Active)
            && taken_from.is_some()
        {
            task.end_attempt(now, None);
            task.start(now, agent);
            task.touch(agent, now);
            task.status().cloned()
        } else {
            change_status(
                &mut task,
                change,
                status,
                &vocab,
                &others,
                actor,
                now,
                &archived_of,
                foreign,
            )?
        };
        if let Some(from) = &taken_from
            && let Ok(text) =
                atm_common::task::NoteText::try_from(format!("Taken over from {from}"))
        {
            task.add_note(atm_common::task::NoteKind::Note, &text, agent, now);
        }
        record_person(&mut task, command, person);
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
            let ready = newly_ready(&vocab, &all_refs, task_id, &archived_of, foreign)?;
            let hint = archives
                .then(|| archive_hint_once(work, &vocab, now))
                .flatten();
            (ready, hint)
        } else {
            (Vec::new(), None)
        };
        let stranded = (command == Command::Reopen)
            .then(|| stranded(&vocab, &task, task_id))
            .flatten();
        let lookup = |id: &TaskId| -> Result<Option<Task>> {
            Ok(archive.iter().rev().find(|t| t.id() == Some(id)).cloned())
        };
        let view = view_task(&all[at], false, &all_refs, &lookup, foreign, &vocab)?;
        let claim = work.coordination.claim(task_id);
        let task = atm_common::keys::with_key(&work.record, &task);
        Ok((
            Some(StatusChange {
                task,
                previous,
                claim,
                unblocked,
                hint,
                stranded,
                expired,
                view: Some(view),
            }),
            touched,
        ))
    }
}

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
