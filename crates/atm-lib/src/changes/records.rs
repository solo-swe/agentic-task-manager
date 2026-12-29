use atm_common::coordination::{Decision, Resolution};
use atm_common::{Actor, Claim, CoordinationRecord, Instant, ProjectRecord, Task, TaskId};
use atm_db::working::WorkLocation;

use super::worktrees::WaitingCopy;
use crate::leases::{claim_record, completion_record, waiting_entry};
use crate::state::{Command, StatusCommand};

const WAITING_COMMANDS: [Command; 5] = [
    Command::Block,
    Command::Review,
    Command::Approve,
    Command::RequestChanges,
    Command::Reject,
];

pub(super) fn record_start(
    store: &mut CoordinationRecord,
    here: &WorkLocation,
    record: &ProjectRecord,
    task_id: &TaskId,
    agent: Option<&Actor>,
    now: Instant,
) -> Claim {
    let claim = claim_record(here, record, task_id, agent, now);
    store.set_claim(task_id, &claim);
    store.remove_completion(task_id);
    store.remove_waiting(task_id);
    claim
}

#[allow(
    clippy::too_many_arguments,
    reason = "the change as it was made: what, on which task, by whom, where and when"
)]
pub(super) fn record_change(
    store: &mut CoordinationRecord,
    here: &WorkLocation,
    record: &ProjectRecord,
    change: &StatusCommand,
    task: &Task,
    waits_in: Option<WaitingCopy>,
    agent: Option<&Actor>,
    now: Instant,
) {
    let command = change.command();
    let Some(task_id) = task.id() else { return };
    match command {
        Command::Start => {
            record_start(store, here, record, task_id, agent, now);
        }
        Command::Reopen => {
            store.remove_claim(task_id);
            store.remove_completion(task_id);
        }
        _ => {
            store.remove_claim(task_id);
        }
    }
    if command == Command::Done {
        store.set_completion(task_id, &completion_record(here, task_id, agent, now));
    }
    if WAITING_COMMANDS.contains(&command) {
        store.set_waiting(task_id, &waiting_entry(here, task, now));
        return;
    }
    store.remove_waiting(task_id);
    let resolution = store.take_resolution(task_id);
    if let Some(waits_in) = waits_in {
        let decision = Decision {
            task: task_id,
            command: command.name(),
            answers: change.answers(),
            reason: change.reason(),
            by: agent,
        };
        store.set_resolution(
            task_id,
            &Resolution::new(&decision, now, waits_in.worktree.as_ref()),
        );
    } else if let Some(resolution) = resolution.filter(|r| r.worktree() != here.worktree.as_ref()) {
        store.set_resolution(task_id, &resolution);
    }
}

#[cfg(test)]
mod tests;
