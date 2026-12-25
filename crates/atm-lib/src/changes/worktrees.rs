use atm_common::coordination::{Resolution, WaitingEntry};
use atm_common::rules::{ArchivedTask, ForeignDependency};
use atm_common::{
    CoordinationRecord, ForeignReference, Instant, Kind, Task, TaskId, Vocabulary, WorktreePath,
};
use atm_db::working::ChangeData;

use super::snapshot;
use crate::state::{Command, SkipResolution, StatusCommand, change_status};

fn remote_kinds(command: Command) -> Option<&'static [Kind]> {
    match command {
        Command::Unblock => Some(&[Kind::Blocked]),
        Command::Skip => Some(&[Kind::Blocked, Kind::Review]),
        Command::Done | Command::Drop => Some(&[Kind::Review]),
        _ => None,
    }
}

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

pub(super) fn apply_resolutions(
    work: &mut ChangeData,
    vocab: &Vocabulary,
    archived: &ArchivedTask,
    foreign: &dyn Fn(&ForeignReference) -> Option<ForeignDependency>,
    now: Instant,
) -> Vec<TaskId> {
    let here = work.here().worktree.clone();
    let mut moved = Vec::new();
    for (task_id, record) in work.coordination.resolutions() {
        if record == Resolution::default() || record.worktree() != here.as_ref() {
            continue;
        }
        work.coordination.take_resolution(&task_id);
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
        let by = record.by().cloned();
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
            moved.push(task_id);
        }
    }
    moved
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct WaitingCopy {
    pub worktree: Option<WorktreePath>,
}

pub(super) fn adopt_waiting(
    task: &mut Task,
    vocab: &Vocabulary,
    store: &CoordinationRecord,
    here: Option<&WorktreePath>,
    command: Command,
) -> Option<WaitingCopy> {
    let kinds = remote_kinds(command)?;
    let record = store.waiting(task.id()?)?;
    if record == WaitingEntry::default() || record.worktree() == here {
        return None;
    }
    let kind_here = task.kind(vocab);
    if kind_here.is_some_and(|k| kinds.contains(&k)) {
        return None;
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
        worktree: record.worktree().cloned(),
    })
}

#[cfg(test)]
mod tests;
