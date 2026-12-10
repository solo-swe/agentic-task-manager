//! `atm label`: the tasks' labels (T-499). A label lives on each task that has it; `rename` changes it on all of them.

use atm_common::Result;
use atm_lib::Project;
use atm_lib::edit::relabel;
use clap::Subcommand;
use serde_json::json;

use super::{Context, WorkingFolder, print_json};

/// The label commands.
#[derive(Debug, Subcommand)]
pub enum LabelCommand {
    /// Rename a label on every task that has it, archived ones too.
    Rename {
        /// The label
        label: String,
        /// Its new name (lowercase letters, digits, '-', '_', at most 32)
        new: String,
    },
}

/// Run a label command in `folder`.
///
/// # Errors
/// What atm-lib refuses, and a task file that can't be read.
pub fn run(command: LabelCommand, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    match command {
        LabelCommand::Rename { label, new } => {
            if ctx.dry_run {
                println!("[dry-run] would rename the label {label} to {new}");
                return Ok(());
            }
            rename(folder.project()?, ctx, &label, &new)
        }
    }
}

/// `atm label rename` in `project`.
fn rename(project: &mut Project, ctx: Context, label: &str, new: &str) -> Result<()> {
    let renamed = relabel(project, label, new)?;
    if ctx.json {
        print_json(&json!({
            "from": label,
            "to": new,
            "tasks": renamed.tasks,
            "archived": renamed.archived,
        }));
        return Ok(());
    }
    let n = renamed.tasks + renamed.archived;
    let archived = if renamed.archived > 0 {
        format!(" ({} archived)", renamed.archived)
    } else {
        String::new()
    };
    println!(
        "Renamed the label {label} to {new} on {n} task{}{archived}.",
        if n == 1 { "" } else { "s" }
    );
    Ok(())
}

#[cfg(test)]
mod tests;
