//! `atm sync` (ADR-017 §6, ATM-1082): push the project's changes and pull others' now. sidedb syncs on its own
//! schedule otherwise; a project whose tasks are files in git has nothing to sync but with git.

use atm_common::Result;
use atm_lib::sync::{SyncOutcome, sync as sync_project};

use super::{Context, WorkingFolder, print_json};

/// What a sync did, in a line.
#[must_use]
pub fn outcome_line(outcome: &SyncOutcome) -> String {
    match outcome {
        SyncOutcome::Synced(summary) => {
            let unsettled = match summary.unsettled {
                0 => String::new(),
                n => format!("; {n} written on two machines apart, for a person to settle"),
            };
            format!(
                "synced: {} pulled, {} pushed{unsettled}",
                summary.pulled, summary.pushed
            )
        }
        SyncOutcome::WithGit => {
            "nothing to sync: this project's tasks are files in git, carried by its pulls and pushes".into()
        }
    }
}

/// `atm sync`.
///
/// # Errors
/// No task data, no remote to sync with, or the remote failed.
pub fn sync(ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    let project = folder.project()?;
    let outcome = sync_project(project)?;
    if ctx.json {
        print_json(&outcome);
    } else {
        say!(project, "{}", outcome_line(&outcome));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
