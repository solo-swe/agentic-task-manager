use atm_common::{Error, Result};
use atm_lib::changes::decide_task;
use atm_lib::state::{Command, StatusCommand, given_note};
use clap::{Args, Subcommand};

use super::state::report_decision;
use crate::commands::{Context, WorkingFolder};

/// The options every decision takes.
#[derive(Debug, Args)]
pub struct Decider {
    #[arg(long)]
    status: Option<String>,
    #[arg(long)]
    agent: Option<String>,
}

/// A review's decisions.
#[derive(Debug, Subcommand)]
pub enum ReviewCommand {
    /// Approve a task in review: then it can be done, or taken back for what is left.
    Approve {
        task_id: String,
        #[arg(long)]
        note: Option<String>,
        #[command(flatten)]
        decider: Decider,
    },
    /// Ask for changes to a task in review: its agent takes it back first.
    RequestChanges {
        task_id: String,
        #[arg(long)]
        reason: Option<String>,
        #[command(flatten)]
        decider: Decider,
    },
    /// Reject a task in review: then it goes back to to do (its work dropped) or is skipped.
    Reject {
        task_id: String,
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
    let required =
        |v: Option<String>| v.ok_or_else(|| Error::Invalid("Missing option '--reason'.".into()));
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
    let stored = project.working_task(&task_id)?;
    if ctx.dry(&format!("{} {task_id}", command.name())) {
        return Ok(());
    }
    let decision = decide_task(project, &change, &stored, decider.status.as_deref())?;
    report_decision(command, &decision, &task_id, ctx, folder);
    Ok(())
}
