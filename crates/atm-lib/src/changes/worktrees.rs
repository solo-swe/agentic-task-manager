//! A task waiting in one worktree, decided in another (T-204): the decision applies here as it would there, and is
//! kept until the worktree it waits in applies it to its own copy.

use atm_common::coordination::{Resolution, WaitingEntry};
use atm_common::rules::{ArchivedTask, ForeignDependency};
use atm_common::time::format_iso;
use atm_common::{
    Actor, CoordinationRecord, ForeignReference, Kind, Task, Vocabulary, task_id as id_of,
};
use atm_db::working::ChangeData;

use super::snapshot;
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
    foreign: &dyn Fn(&ForeignReference) -> Option<ForeignDependency>,
    now: i64,
) {
    let here = work.here().worktree.clone();
    for (task_id, record) in work.coordination.resolutions() {
        // An entry with nothing in it (one that isn't an object) decides nothing: left as it is
        if record == Resolution::default() || record.worktree() != here.as_deref() {
            continue;
        }
        work.coordination.take_resolution(&task_id);
        let (tasks, Some(at)) = snapshot(&work.record, &task_id) else {
            continue;
        };
        let Some(command) = record
            .command()
            .and_then(|c| Command::ALL.into_iter().find(|k| k.name() == c))
        else {
            continue;
        };
        let options = Options {
            reason: record.reason().map(String::from),
            answers: record.answers().map(String::from).collect(),
            ..Options::default()
        };
        let mut task = tasks[at].clone();
        let others: Vec<&Task> = tasks.iter().collect();
        let by = record.by().map(Actor::named);
        if change_status(
            &mut task,
            command,
            &options,
            vocab,
            &others,
            by.as_ref(),
            &format_iso(now),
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
    let record = store.waiting(id_of(task)?)?;
    if record == WaitingEntry::default() || record.worktree() == here {
        return None;
    }
    let kind_here = task.kind(vocab);
    if kind_here.is_some_and(|k| kinds.contains(&k)) {
        return None; // it waits here too: decided here as usual
    }
    if !record
        .status()
        .and_then(|s| vocab.kind_of_name(s))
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
