//! `atm agents` (T-442): atm's skills, installed where the agent harnesses read them. The Python atm's
//! `cli/commands/agents.py`.

use std::path::{Path, PathBuf};

use atm_common::Result;
use atm_lib::Project;
use atm_lib::agents::{
    UserFolders, install_skills, project_folder, skills_status, uninstall_skills,
};
use clap::{Args, Subcommand};
use serde_json::{Value, json};

use super::{Context, print_json};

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

/// The project's root for `atm agents hooks --project`: Claude Code reads `.claude/` there.
fn hooks_dir(scope: &Scope, cwd: &Path) -> Result<Option<PathBuf>> {
    if !scope.project {
        return Ok(None);
    }
    let project = Project::open(cwd)?;
    Ok(Some(
        project
            .root()
            .map_or_else(|| cwd.to_path_buf(), Path::to_path_buf),
    ))
}

fn run_hooks(action: HooksAction, ctx: Context, cwd: &Path) -> Result<u8> {
    use atm_lib::agent_hooks::{HOOK_EVENTS, hooks_status, install_hooks, uninstall_hooks};
    let (change, verb) = match action {
        HooksAction::Status { scope } => {
            let (file, on) = hooks_status(hooks_dir(&scope, cwd)?.as_deref())?;
            if ctx.json {
                print_json(&json!({"file": file, "events": on}));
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
        HooksAction::Install { scope } => (
            install_hooks(hooks_dir(&scope, cwd)?.as_deref())?,
            "added to",
        ),
        HooksAction::Uninstall { scope } => (
            uninstall_hooks(hooks_dir(&scope, cwd)?.as_deref())?,
            "removed from",
        ),
    };
    if ctx.json {
        print_json(&json!({"file": change.file, "changed": change.changed}));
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
fn project_dir(scope: &Scope, cwd: &Path) -> Result<Option<PathBuf>> {
    if !scope.project {
        return Ok(None);
    }
    Ok(Some(
        project_folder(&Project::open(cwd)?).unwrap_or_else(|| cwd.to_path_buf()),
    ))
}

/// One harness's report of `atm agents status`, for people: where it reads skills, the tools found here that read a
/// folder several share, those that list atm's skills twice, and each skill's state.
fn status_lines(h: &Value) -> Vec<String> {
    let here = if h["detected"] == true {
        "installed here"
    } else {
        "not found here"
    };
    let text = |key: &str| h[key].as_str().unwrap_or_default().to_string();
    let mut lines = vec![format!(
        "{} ({here}), {}: {}",
        text("label"),
        text("scope"),
        text("folder")
    )];
    let list = |key: &str| h[key].as_array().cloned().unwrap_or_default();
    let tools = list("tools");
    let found: Vec<&str> = tools
        .iter()
        .filter(|t| t["detected"] == true)
        .filter_map(|t| t["label"].as_str())
        .collect();
    if tools.len() > 1 && !found.is_empty() {
        lines.push(format!("  read by {} here", found.join(", ")));
    }
    let twice: Vec<String> = list("duplicates")
        .iter()
        .filter_map(|d| d.as_str().map(str::to_string))
        .collect();
    if !twice.is_empty() {
        lines.push(format!(
            "  listed twice in {} (it reads another folder atm is in too; --harness installs into fewer)",
            twice.join(", ")
        ));
    }
    let skills = list("skills");
    let width = skills
        .iter()
        .map(|s| s["skill"].as_str().unwrap_or_default().chars().count())
        .max()
        .unwrap_or(0);
    for s in &skills {
        let skill = s["skill"].as_str().unwrap_or_default();
        lines.push(format!(
            "  {skill:<width$}  {}",
            s["state"].as_str().unwrap_or_default()
        ));
    }
    lines
}

/// Run an `atm agents` command in `cwd`. Returns the exit code: 1 when install left a folder alone.
///
/// # Errors
/// An unknown harness; a folder or file that can't be written or removed.
pub fn run(command: AgentsCommand, ctx: Context, cwd: &Path) -> Result<u8> {
    let version = atm_common::VERSION;
    let folders = UserFolders::of_user();
    match command {
        AgentsCommand::Hooks { action } => run_hooks(action, ctx, cwd),
        AgentsCommand::Install {
            harness,
            scope,
            copy,
        } => {
            let project = project_dir(&scope, cwd)?;
            let result = install_skills(
                &folders,
                harness.as_deref(),
                project.as_deref(),
                copy,
                version,
            )?;
            if ctx.json {
                print_json(&json!({"written": result.written, "refused": result.refused}));
            } else {
                let field = |w: &Value, key: &str| w[key].as_str().unwrap_or_default().to_string();
                let mut lines: Vec<String> = result
                    .written
                    .iter()
                    .map(|w| {
                        format!(
                            "{}: {} ({})",
                            field(w, "action"),
                            field(w, "path"),
                            field(w, "how")
                        )
                    })
                    .collect();
                let changed = result
                    .written
                    .iter()
                    .filter(|w| w["action"] != "unchanged")
                    .count();
                lines.push(format!(
                    "{changed} written, {} unchanged",
                    result.written.len() - changed
                ));
                println!("{}", lines.join("\n"));
            }
            for r in &result.refused {
                eprintln!(
                    "atm: left alone: {} {}",
                    r["path"].as_str().unwrap_or_default(),
                    r["reason"].as_str().unwrap_or_default()
                );
            }
            Ok(u8::from(!result.refused.is_empty()))
        }
        AgentsCommand::Status { scope } => {
            let report = skills_status(&folders, project_dir(&scope, cwd)?.as_deref(), version);
            if ctx.json {
                print_json(&Value::Array(report));
                return Ok(0);
            }
            let lines: Vec<String> = report.iter().flat_map(status_lines).collect();
            println!("{}", lines.join("\n"));
            Ok(0)
        }
        AgentsCommand::Uninstall { harness, scope } => {
            let removed = uninstall_skills(
                &folders,
                harness.as_deref(),
                project_dir(&scope, cwd)?.as_deref(),
            )?;
            if ctx.json {
                print_json(&json!({"removed": removed}));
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
