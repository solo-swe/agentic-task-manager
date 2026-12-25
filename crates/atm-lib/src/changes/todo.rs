use atm_common::coordination::WaitingEntry;
use atm_common::{Error, Kind, Result, TaskId, WorktreePath};

use crate::project::Project;
use crate::state::Command;
use crate::tasks::show_tasks;

/// The status command `atm task state <id> todo` runs, by the kind the task is in: in progress, a failure (`failing`,
/// it says why) or a release; in review, drop (once rejected); blocked, unblock; done or skipped, reopen. A task to do
/// here but claimed (in progress in another worktree, T-202), or blocked or in review in another (T-204), is decided as
/// it is there.
///
/// # Errors
/// `Invalid` when the task is to do already; `NotFound` when there is no such task.
pub fn todo_command(project: &Project, task_id: &TaskId, failing: bool) -> Result<Command> {
    let copies = crate::worktrees::shown_copies(project);
    let copy = copies.iter().find(|c| c.view.id() == Some(task_id));
    let working = project.store().read_tasks(std::slice::from_ref(task_id))?;
    let mut kind = match (copy, working.first()) {
        (Some(copy), _) => copy.view.derived.kind,
        (None, Some(task)) => task.kind(project.store().vocabulary()?),
        (None, None) => {
            show_tasks(project, std::slice::from_ref(task_id))?;
            Some(Kind::Done)
        }
    };
    if kind == Some(Kind::Todo) {
        let store = project.local_record().read().live(project.now());
        let record = store
            .waiting(task_id)
            .filter(|r| *r != WaitingEntry::default());
        let here = project
            .store()
            .working_copy()
            .and_then(|folder| WorktreePath::of(folder).ok());
        if store.claim(task_id).is_some() {
            kind = Some(Kind::Active);
        } else if let Some(record) = record.filter(|r| r.worktree() != here.as_ref()) {
            let vocab = project.store().vocabulary()?;
            kind = record.status().and_then(|s| vocab.kind_of_status(s));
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
