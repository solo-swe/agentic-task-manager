//! What a status change writes to the records a clone's worktrees share: the claims, the tasks done (until the
//! branches merge), those waiting (blocked or in review), and the decisions still to be applied where a task waits.

use atm_common::coordination::{Decision, Resolution};
use atm_common::{Claim, CoordinationRecord, Instant, ProjectRecord, Task, TaskId};
use atm_db::working::WorkLocation;

use super::worktrees::WaitingCopy;
use crate::leases::{claim_record, completion_record, waiting_entry};
use crate::state::{Command, StatusCommand};

/// The commands that leave a task waiting (blocked or in review) and record it for every worktree.
const WAITING_COMMANDS: [Command; 5] = [
    Command::Block,
    Command::Review,
    Command::Approve,
    Command::RequestChanges,
    Command::Reject,
];

/// A task started at `now` (`task state <id> in_progress` or `loop next --claim`): its claim, and it is no longer done
/// or waiting anywhere (ATM-657: the loop's claim left both records behind). Returns the claim.
pub(super) fn record_start(
    store: &mut CoordinationRecord,
    here: &WorkLocation,
    record: &ProjectRecord,
    task_id: &TaskId,
    agent: Option<&str>,
    now: Instant,
) -> Claim {
    let claim = claim_record(here, record, task_id, agent, now);
    let task_id = task_id.as_str();
    store.set_claim(task_id, &claim);
    store.remove_completion(task_id); // starting a task again on purpose
    store.remove_waiting(task_id);
    claim
}

/// What a change made here at `now` by `agent` is to `change` on `task` (in `record`, as changed): its claim taken
/// or dropped, done recorded, its wait recorded or ended (T-204). `waits_in` is the worktree it was decided for, when
/// it waits there and not here: the decision is kept until that worktree applies it.
#[allow(clippy::too_many_arguments)] // reason: the change as it was made: what, on which task, by whom, where and when
pub(super) fn record_change(
    store: &mut CoordinationRecord,
    here: &WorkLocation,
    record: &ProjectRecord,
    change: &StatusCommand,
    task: &Task,
    waits_in: Option<WaitingCopy>,
    agent: Option<&str>,
    now: Instant,
) {
    let command = change.command();
    let id = task.id();
    let task_id = id.map_or("", TaskId::as_str);
    match command {
        Command::Start => {
            if let Some(id) = id {
                record_start(store, here, record, id, agent, now);
            }
        }
        Command::Reopen => {
            store.remove_claim(task_id);
            store.remove_completion(task_id); // not done any more, anywhere
        }
        _ => {
            store.remove_claim(task_id);
        }
    }
    if command == Command::Done
        && let Some(id) = id
    {
        store.set_completion(task_id, &completion_record(here, id, agent, now));
    }
    if WAITING_COMMANDS.contains(&command) {
        store.set_waiting(task_id, &waiting_entry(here, task, now));
        return;
    }
    // Any other change ends the wait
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
            &Resolution::new(&decision, now, waits_in.worktree.as_deref()),
        );
    } else if let Some(resolution) = resolution.filter(|r| r.worktree() != here.worktree.as_deref())
    {
        // Still to be applied where it waits
        store.set_resolution(task_id, &resolution);
    }
}

#[cfg(test)]
mod tests;
