use atm_common::{Label, Result};
use atm_lib::Project;
use atm_lib::edit::{no_task_with_label, relabel};
use clap::Subcommand;
use serde::Serialize;

use super::{Context, WorkingFolder, print_json};

/// The label commands.
#[derive(Debug, Subcommand)]
pub enum LabelCommand {
    /// Rename a label on every task that has it, archived ones too.
    Rename { label: String, new: String },
}

/// Run a label command in `folder`.
///
/// # Errors
/// What atm-lib refuses, and a task file that can't be read.
pub fn run(command: LabelCommand, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    match command {
        LabelCommand::Rename { label, new } => {
            if ctx.dry_run {
                say!(folder, "[dry-run] would rename the label {label} to {new}");
                return Ok(());
            }
            rename(folder.project()?, ctx, &label, &new)
        }
    }
}

fn rename(project: &mut Project, ctx: Context, label: &str, new: &str) -> Result<()> {
    let to = Label::parse(new)?;
    let from = Label::parse(label).map_err(|_| no_task_with_label(label))?;
    let renamed = relabel(project, &from, &to)?;
    if ctx.json {
        print_json(&LabelRename {
            from: label,
            to: new,
            tasks: renamed.tasks,
            archived: renamed.archived,
        });
        return Ok(());
    }
    let n = renamed.tasks + renamed.archived;
    let archived = if renamed.archived > 0 {
        format!(" ({} archived)", renamed.archived)
    } else {
        String::new()
    };
    say!(
        project,
        "Renamed the label {label} to {new} on {n} task{}{archived}.",
        if n == 1 { "" } else { "s" }
    );
    Ok(())
}

#[derive(Serialize)]
struct LabelRename<'a, N> {
    from: &'a str,
    to: &'a str,
    tasks: N,
    archived: N,
}

#[cfg(test)]
mod tests;
