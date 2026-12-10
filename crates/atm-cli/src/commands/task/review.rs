//! `atm task review approve|request-changes|reject` (the Python atm's `review_app`, T-438): a review's decisions. The
//! task stays in review, and each opens one way out of it, which `task state` takes: approved, `done` (or
//! `in_progress` for what is left); changes requested, `in_progress`; rejected, `todo` or `skipped`. The decision comes
//! first on the line, so a permission rule can tell them apart; no skill pre-approves them (I23).

use atm_common::{Error, Result};
use atm_lib::changes::change_task_status;
use atm_lib::state::{Command, StatusCommand, given_note};
use clap::{Args, Subcommand};

use super::state::report;
use crate::commands::{Context, WorkingFolder};

/// The options every decision takes.
#[derive(Debug, Args)]
pub struct Decider {
    /// Pick among same-kind statuses
    #[arg(long)]
    status: Option<String>,
    /// Who decides
    #[arg(long)]
    agent: Option<String>,
}

/// A review's decisions.
#[derive(Debug, Subcommand)]
pub enum ReviewCommand {
    /// Approve a task in review: then it can be done, or taken back for what is left.
    Approve {
        /// The task ID
        task_id: String,
        /// What is left to do, or a word for the agent
        #[arg(long)]
        note: Option<String>,
        #[command(flatten)]
        decider: Decider,
    },
    /// Ask for changes to a task in review: its agent takes it back first.
    RequestChanges {
        /// The task ID
        task_id: String,
        /// What needs to change (a rejection note) [required]
        #[arg(long)]
        reason: Option<String>,
        #[command(flatten)]
        decider: Decider,
    },
    /// Reject a task in review: then it goes back to to do (its work dropped) or is skipped.
    Reject {
        /// The task ID
        task_id: String,
        /// Why (a rejection note) [required]
        #[arg(long)]
        reason: Option<String>,
        #[command(flatten)]
        decider: Decider,
    },
}

#[cfg(test)]
mod tests;

/// Run a review's decision in `folder`.
///
/// # Errors
/// A task that isn't in review (or has no such decision to take), and what atm-lib refuses.
pub fn run(command: ReviewCommand, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    // A usage error, as Click words it (the Python atm's message; the skills and tests read it)
    let required =
        |v: Option<String>| v.ok_or_else(|| Error::Invalid("Missing option '--reason'.".into()));
    // An empty note or reason is none: a decision that isn't approved without one is refused before the task is found
    let (change, task_id, decider) = match command {
        ReviewCommand::Approve {
            task_id,
            note,
            decider,
        } => (
            StatusCommand::Approve {
                note: given_note(note.as_deref())?,
            },
            task_id,
            decider,
        ),
        ReviewCommand::RequestChanges {
            task_id,
            reason,
            decider,
        } => {
            let reason = given_note(Some(&required(reason)?))?;
            let change = StatusCommand::decision(Command::RequestChanges, None, reason)?;
            (change, task_id, decider)
        }
        ReviewCommand::Reject {
            task_id,
            reason,
            decider,
        } => {
            let reason = given_note(Some(&required(reason)?))?;
            let change = StatusCommand::decision(Command::Reject, None, reason)?;
            (change, task_id, decider)
        }
    };
    let command = change.command();
    let project = folder.project_as(decider.agent.as_deref())?;
    // The task is found first, so a dry run refuses an unknown one as the real run does (audit C17)
    let stored = project.working_task(&task_id)?;
    if ctx.dry(&format!("{} {task_id}", command.name())) {
        return Ok(());
    }
    let result = change_task_status(project, &change, &stored, decider.status.as_deref())?;
    report(command, &result, ctx, folder);
    Ok(())
}
