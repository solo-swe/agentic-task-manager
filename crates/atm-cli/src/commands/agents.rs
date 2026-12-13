//! `atm agents` (T-442): atm's skills, installed where the agent harnesses read them.

use std::path::{Path, PathBuf};

use atm_common::Result;
use atm_lib::agents::{FolderSkills, SkillAction, project_folder};
use clap::{Args, Subcommand};
use serde::Serialize;

use super::{Context, WorkingFolder, print_json};

/// Where the skills go: the user's folder, or this project's.
#[derive(Debug, Args)]
pub struct Scope {
    /// This project's folder (copied, to commit), not your own
    #[arg(long)]
    project: bool,
}

/// The `atm agents` commands.
#[derive(Debug, Subcommand)]
pub enum AgentsCommand {
    /// Put atm's skills, this version's, where the harness reads them: linked to atm's folder (copied with --copy or
    /// --project). Prints every path it wrote; never replaces a folder atm didn't write.
    Install {
        /// Only this harness (claude, agents, antigravity) or the one a tool reads (codex, copilot, cursor, opencode,
        /// gemini); without it, Claude Code's and the shared ~/.agents/skills, and those of the tools found here
        #[arg(long)]
        harness: Option<String>,
        #[command(flatten)]
        scope: Scope,
        /// Copy the skills instead of linking them
        #[arg(long)]
        copy: bool,
    },
    /// Where atm's skills are for each harness: linked, copied, missing, stale, or someone else's; the tools that read
    /// each folder, and those that would list atm's skills twice.
    Status {
        #[command(flatten)]
        scope: Scope,
    },
    /// Remove exactly what `atm agents install` wrote, and nothing else.
    Uninstall {
        /// Only this harness (claude, agents, antigravity) or the one a tool reads; all of them without it
        #[arg(long)]
        harness: Option<String>,
        #[command(flatten)]
        scope: Scope,
    },
    /// Claude Code's hook for your reviews (ATM-708): what you haven't read about your work comes to you as you work
    /// (on each prompt and tool call), and a reply waits for it. One command, `atm review inbox --hook`, in Claude
    /// Code's settings; nothing else there changes.
    Hooks {
        #[command(subcommand)]
        action: HooksAction,
    },
}

/// What `atm agents hooks` does.
#[derive(Debug, Subcommand)]
pub enum HooksAction {
    /// Add atm's hook to Claude Code's settings (yours, ~/.claude/settings.json, or this project's with --project)
    Install {
        #[command(flatten)]
        scope: Scope,
    },
    /// Remove atm's hook, and nothing else
    Uninstall {
        #[command(flatten)]
        scope: Scope,
    },
    /// The events atm's hook is on
    Status {
        #[command(flatten)]
        scope: Scope,
    },
}

/// Claude Code's settings file for `atm agents hooks`: with `--project`, the one at the project's root (Claude Code
/// reads `.claude/` there), else the user's.
fn hooks_file(scope: &Scope, folder: &mut WorkingFolder) -> Result<PathBuf> {
    let cwd = folder.path();
    let project = if scope.project {
        let root = folder.project()?.root();
        Some(root.map_or_else(|| cwd.to_path_buf(), Path::to_path_buf))
    } else {
        None
    };
    Ok(folder.runtime()?.harnesses().hooks_file(project.as_deref()))
}

fn run_hooks(action: HooksAction, ctx: Context, folder: &mut WorkingFolder) -> Result<u8> {
    use atm_lib::agent_hooks::{HOOK_EVENTS, hooks_status, install_hooks, uninstall_hooks};
    let (change, verb) = match action {
        HooksAction::Status { scope } => {
            let (file, on) = hooks_status(&hooks_file(&scope, folder)?);
            if ctx.json {
                print_json(&HooksStatus {
                    file: &file,
                    events: &on,
                });
            } else if on.is_empty() {
                println!("atm's hook isn't in {file}");
            } else {
                let missing: Vec<&str> = HOOK_EVENTS
                    .iter()
                    .copied()
                    .filter(|e| !on.iter().any(|o| o == e))
                    .collect();
                println!(
                    "atm's hook is in {file}, on {}{}",
                    on.join(", "),
                    if missing.is_empty() {
                        String::new()
                    } else {
                        format!(" (not on {})", missing.join(", "))
                    }
                );
            }
            return Ok(0);
        }
        HooksAction::Install { scope } => {
            (install_hooks(&hooks_file(&scope, folder)?)?, "added to")
        }
        HooksAction::Uninstall { scope } => (
            uninstall_hooks(&hooks_file(&scope, folder)?)?,
            "removed from",
        ),
    };
    if ctx.json {
        print_json(&change);
    } else if change.changed.is_empty() {
        println!("{}: nothing to change", change.file);
    } else {
        println!(
            "atm's hook {verb} {}: {}",
            change.file,
            change.changed.join(", ")
        );
    }
    Ok(0)
}

/// The project's folder for `--project`: where the task folder is (the working copy), else `cwd`.
fn project_dir(scope: &Scope, folder: &mut WorkingFolder) -> Result<Option<PathBuf>> {
    if !scope.project {
        return Ok(None);
    }
    let cwd = folder.path();
    Ok(Some(
        project_folder(folder.project()?).unwrap_or_else(|| cwd.to_path_buf()),
    ))
}

/// One skill folder's report of `atm agents status`, for people: where it is, the harnesses found here that read a
/// folder several share, those that list atm's skills twice, and each skill's state.
fn status_lines(f: &FolderSkills) -> Vec<String> {
    let here = if f.detected {
        "installed here"
    } else {
        "not found here"
    };
    let mut lines = vec![format!(
        "{} ({here}), {}: {}",
        f.folder.label,
        f.scope.name(),
        f.path
    )];
    let found: Vec<&str> = f
        .harnesses
        .iter()
        .filter(|p| p.detected)
        .map(|p| p.harness.label)
        .collect();
    if f.harnesses.len() > 1 && !found.is_empty() {
        lines.push(format!("  read by {} here", found.join(", ")));
    }
    if !f.duplicates.is_empty() {
        let twice: Vec<&str> = f.duplicates.iter().map(|h| h.label).collect();
        lines.push(format!(
            "  listed twice in {} (it reads another folder atm is in too; --harness installs into fewer)",
            twice.join(", ")
        ));
    }
    let width = f
        .skills
        .iter()
        .map(|s| s.skill.name.chars().count())
        .max()
        .unwrap_or(0);
    for s in &f.skills {
        lines.push(format!("  {:<width$}  {}", s.skill.name, s.state.name()));
    }
    lines
}

/// Run an `atm agents` command in `folder`. Returns the exit code: 1 when install left a folder alone.
///
/// # Errors
/// An unknown harness; a folder or file that can't be written or removed.
pub fn run(command: AgentsCommand, ctx: Context, folder: &mut WorkingFolder) -> Result<u8> {
    let version = atm_common::VERSION;
    match command {
        AgentsCommand::Hooks { action } => run_hooks(action, ctx, folder),
        AgentsCommand::Install {
            harness,
            scope,
            copy,
        } => {
            let project = project_dir(&scope, folder)?;
            let result = folder.runtime()?.harnesses().install(
                harness.as_deref(),
                project.as_deref(),
                copy,
                version,
            )?;
            if ctx.json {
                print_json(&SkillsInstall {
                    written: &result.written,
                    refused: &result.refused,
                });
            } else {
                let mut lines: Vec<String> = result
                    .written
                    .iter()
                    .map(|w| format!("{}: {} ({})", w.action.name(), w.path, w.how.name()))
                    .collect();
                let changed = result
                    .written
                    .iter()
                    .filter(|w| w.action != SkillAction::Unchanged)
                    .count();
                lines.push(format!(
                    "{changed} written, {} unchanged",
                    result.written.len() - changed
                ));
                println!("{}", lines.join("\n"));
            }
            for r in &result.refused {
                eprintln!("atm: left alone: {} {}", r.path, r.reason);
            }
            Ok(u8::from(!result.refused.is_empty()))
        }
        AgentsCommand::Status { scope } => {
            let project = project_dir(&scope, folder)?;
            let report = folder
                .runtime()?
                .harnesses()
                .status(project.as_deref(), version);
            if ctx.json {
                print_json(&report);
                return Ok(0);
            }
            let lines: Vec<String> = report.iter().flat_map(status_lines).collect();
            println!("{}", lines.join("\n"));
            Ok(0)
        }
        AgentsCommand::Uninstall { harness, scope } => {
            let project = project_dir(&scope, folder)?;
            let removed = folder
                .runtime()?
                .harnesses()
                .uninstall(harness.as_deref(), project.as_deref())?;
            if ctx.json {
                print_json(&SkillsRemoval { removed: &removed });
            } else if removed.is_empty() {
                println!("nothing atm installed to remove");
            } else {
                let lines: Vec<String> = removed.iter().map(|p| format!("removed: {p}")).collect();
                println!("{}", lines.join("\n"));
            }
            Ok(0)
        }
    }
}

/// `atm agents hooks status --json`: the settings file, and the events atm's hook is on there.
#[derive(Serialize)]
struct HooksStatus<'a> {
    file: &'a str,
    events: &'a [String],
}

/// `atm agents install --json`: what was written, and what was refused.
#[derive(Serialize)]
struct SkillsInstall<'a, W, R> {
    written: &'a W,
    refused: &'a R,
}

/// `atm agents uninstall --json`: what was removed.
#[derive(Serialize)]
struct SkillsRemoval<'a, R> {
    removed: &'a R,
}

#[cfg(test)]
mod tests;
