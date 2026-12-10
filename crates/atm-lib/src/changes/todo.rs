//! What `atm task state <id> todo` means for a task: the command that takes it back to to do from where it is.

use atm_common::coordination::WaitingEntry;
use atm_common::{Error, Kind, PathText, Result};
use serde_json::Value;

use crate::project::Project;
use crate::query::{Filters, task_views};
use crate::state::Command;
use crate::tasks::show_tasks;

/// The status command `atm task state <id> todo` runs, by the kind the task is in: in progress, a failure (`failing`,
/// it says why) or a release; in review, drop (once rejected); blocked, unblock; done or skipped, reopen. A task to do
/// here but claimed (in progress in another worktree, T-202), or blocked or in review in another (T-204), is decided as
/// it is there.
///
/// # Errors
/// `Invalid` when the task is to do already; `NotFound` when there is no such task.
pub fn todo_command(project: &Project, task_id: &str, failing: bool) -> Result<Command> {
    let views = task_views(project, &Filters::default())?;
    let mut kind = if let Some(view) = views
        .iter()
        .find(|v| v["task"]["id"].as_str() == Some(task_id))
    {
        view["derived"]
            .get("kind")
            .and_then(Value::as_str)
            .and_then(Kind::parse)
    } else {
        show_tasks(project, &[atm_common::TaskId::new(task_id)])?; // NotFound when it doesn't exist
        Some(Kind::Done) // otherwise it is archived: finished
    };
    if kind == Some(Kind::Todo) {
        // Live claims only, and the project's own statuses (ATM-667, audit L10): an expired claim held nothing, and a
        // project's status IDs aren't the default ones
        let store = project.store().read_coordination().live(project.now());
        let record = store
            .waiting(task_id)
            .filter(|r| *r != WaitingEntry::default());
        let here = project.store().working_copy().map(PathText::shown);
        if store.claim(task_id).is_some() {
            kind = Some(Kind::Active); // the claim's holder check says whose it is
        } else if let Some(record) = record.filter(|r| r.worktree() != here.as_deref()) {
            let vocab = project.store().vocabulary()?;
            kind = record.status().and_then(|s| vocab.kind_of_name(s));
        }
    }
    match kind {
        Some(Kind::Active) => Ok(if failing {
            Command::Fail
        } else {
            Command::Release
        }),
        Some(Kind::Review) => Ok(Command::Drop),
        Some(Kind::Blocked) => Ok(Command::Unblock),
        Some(Kind::Done | Kind::Skipped) => Ok(Command::Reopen),
        other => Err(Error::Invalid(format!(
            "{task_id} is already {}",
            other.map_or("None", Kind::as_str)
        ))),
    }
}

#[cfg(test)]
mod tests;
