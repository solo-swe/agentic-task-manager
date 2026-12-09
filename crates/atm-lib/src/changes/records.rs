//! What a status change writes to the records a clone's worktrees share: the claims, the tasks done (until the
//! branches merge), those waiting (blocked or in review), and the decisions still to be applied where a task waits.

use atm_common::time::format_iso;
use atm_common::{ProjectRecord, Task, task_id as id_of};
use atm_db::working::WorkLocation;
use serde_json::{Map, Value, json};

use crate::leases::{claim_record, completion_record, section, waiting_entry};
use crate::state::{Command, Options};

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
    store: &mut Map<String, Value>,
    here: &WorkLocation,
    document: &ProjectRecord,
    task_id: &str,
    agent: Option<&str>,
    now: i64,
) -> Value {
    let record = claim_record(here, document, task_id, agent, now);
    section(store, "claims").insert(task_id.into(), record.clone());
    section(store, "completed").shift_remove(task_id); // starting a task again on purpose
    section(store, "waiting").shift_remove(task_id);
    record
}

/// What a change made here at `now` by `agent` is to `command` on `task` (in `document`, as changed): its claim taken
/// or dropped, done recorded, its wait recorded or ended (T-204). `waits_in` is the worktree it was decided for, when
/// it waits there and not here: the decision is kept until that worktree applies it.
#[allow(clippy::too_many_arguments)] // reason: the change as it was made: what, on which task, by whom, where and when
pub(super) fn record_change(
    store: &mut Map<String, Value>,
    here: &WorkLocation,
    document: &ProjectRecord,
    command: Command,
    task: &Task,
    options: &Options,
    waits_in: Option<Value>,
    agent: Option<&str>,
    now: i64,
) {
    let task_id = id_of(task).unwrap_or_default();
    match command {
        Command::Start => {
            record_start(store, here, document, task_id, agent, now);
        }
        Command::Reopen => {
            section(store, "claims").shift_remove(task_id);
            section(store, "completed").shift_remove(task_id); // not done any more, anywhere
        }
        _ => {
            section(store, "claims").shift_remove(task_id);
        }
    }
    if command == Command::Done {
        section(store, "completed")
            .insert(task_id.into(), completion_record(here, task_id, agent, now));
    }
    if WAITING_COMMANDS.contains(&command) {
        section(store, "waiting").insert(task_id.into(), waiting_entry(here, task, now));
        return;
    }
    // Any other change ends the wait
    section(store, "waiting").shift_remove(task_id);
    let resolution = section(store, "resolved").shift_remove(task_id);
    if let Some(waits_in) = waits_in {
        let record = json!({
            "task": task_id,
            "command": command.name(),
            "answers": options.answers,
            "reason": options.reason,
            "by": agent,
            "at": format_iso(now),
            "worktree": waits_in,
        });
        section(store, "resolved").insert(task_id.into(), record);
    } else if let Some(resolution) =
        resolution.filter(|r| r.get("worktree").and_then(Value::as_str) != here.worktree.as_deref())
    {
        // Still to be applied where it waits
        section(store, "resolved").insert(task_id.into(), resolution);
    }
}

#[cfg(test)]
mod tests;
