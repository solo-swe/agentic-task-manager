//! A task waiting in one worktree, decided in another (T-204): the decision applies here as it would there, and is
//! kept until the worktree it waits in applies it to its own copy.

use atm_common::coordination::{Resolution, WaitingEntry};
use atm_common::rules::{ArchivedTask, ForeignDependency};
use atm_common::{
    Actor, CoordinationRecord, ForeignReference, Instant, Kind, Task, TaskId, Vocabulary,
};
use atm_db::working::ChangeData;

use super::snapshot;
use crate::state::{Command, SkipResolution, StatusCommand, change_status};

/// The kinds a task waiting in another worktree must have there for a decision made here to apply to it.
fn remote_kinds(command: Command) -> Option<&'static [Kind]> {
    match command {
        Command::Unblock => Some(&[Kind::Blocked]),
        Command::Skip => Some(&[Kind::Blocked, Kind::Review]),
        Command::Done | Command::Drop => Some(&[Kind::Review]),
        _ => None,
    }
}

/// The command a decision made in another worktree records (`record`): its answers and its reason, as it kept them (a
/// skip as won't do). None for a block, which a decision never is, or a decision that isn't approved without a reason.
fn decided(command: Command, record: &Resolution) -> Option<StatusCommand> {
    let reason = record.reason().cloned();
    Some(match command {
        Command::Start => StatusCommand::Start,
        Command::Review => StatusCommand::Review { note: None },
        Command::Done => StatusCommand::Done {
            note: None,
            commit: None,
        },
        Command::Fail => StatusCommand::Fail { reason },
        Command::Release => StatusCommand::Release { handoff: None },
        Command::Drop => StatusCommand::Drop { handoff: None },
        Command::Unblock => StatusCommand::Unblock {
            answers: record.answers().cloned().collect(),
            handoff: None,
        },
        Command::Reopen => StatusCommand::Reopen { reason },
        Command::Skip => StatusCommand::Skip {
            resolution: SkipResolution::WontDo,
            reason,
        },
        Command::Approve | Command::RequestChanges | Command::Reject => {
            StatusCommand::decision(command, None, reason).ok()?
        }
        Command::Block => return None,
    })
}

/// Apply what was decided in another worktree about a task waiting in this one (`resolved`): the answer, the passed
/// or rejected review, the skip, as if given here at `now`. A task changed here in the meantime is left as it is.
pub(super) fn apply_resolutions(
    work: &mut ChangeData,
    vocab: &Vocabulary,
    archived: &ArchivedTask,
    foreign: &dyn Fn(&ForeignReference) -> Option<ForeignDependency>,
    now: Instant,
) {
    let here = work.here().worktree.clone();
    for (task_id, record) in work.coordination.resolutions() {
        // An entry with nothing in it (one that isn't an object) decides nothing: left as it is
        if record == Resolution::default() || record.worktree() != here.as_deref() {
            continue;
        }
        work.coordination.take_resolution(&task_id);
        // A resolution of an ID no task can have decides nothing
        let Ok(task_id) = TaskId::parse(&task_id) else {
            continue;
        };
        let (tasks, Some(at)) = snapshot(&work.record, &task_id) else {
            continue;
        };
        let Some(change) = record
            .command()
            .and_then(|c| Command::ALL.into_iter().find(|k| k.name() == c))
            .and_then(|command| decided(command, &record))
        else {
            continue;
        };
        let mut task = tasks[at].clone();
        let others: Vec<&Task> = tasks.iter().collect();
        let by = record.by().map(Actor::named);
        if change_status(
            &mut task,
            &change,
            None,
            vocab,
            &others,
            by.as_ref(),
            now,
            archived,
            foreign,
        )
        .is_ok()
        {
            work.tasks()[at] = task;
        }
    }
}

/// The working copy a task waits in, where a decision made elsewhere is applied: its folder, none outside git.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct WaitingCopy {
    pub worktree: Option<String>,
}

/// When the task waits in another worktree (blocked or in review there) but not here, and `command` decides it:
/// give this copy the waiting state, so the command applies here as it would there. Returns where it waits.
pub(super) fn adopt_waiting(
    task: &mut Task,
    vocab: &Vocabulary,
    store: &CoordinationRecord,
    here: Option<&str>,
    command: Command,
) -> Option<WaitingCopy> {
    let kinds = remote_kinds(command)?;
    let record = store.waiting(task.id()?.as_str())?;
    if record == WaitingEntry::default() || record.worktree() == here {
        return None;
    }
    let kind_here = task.kind(vocab);
    if kind_here.is_some_and(|k| kinds.contains(&k)) {
        return None; // it waits here too: decided here as usual
    }
    if !record
        .status()
        .and_then(|s| vocab.kind_of_status(s))
        .is_some_and(|k| kinds.contains(&k))
    {
        return None;
    }
    task.wait_as(&record);
    Some(WaitingCopy {
        worktree: record.worktree().map(String::from),
    })
}

#[cfg(test)]
mod tests;
