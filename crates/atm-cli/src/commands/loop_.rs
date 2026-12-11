//! `atm loop`: the work loop, the next task to work on.

use atm_common::{Error, Result, SprintId, TaskId, TypeId};
use atm_lib::changes::next_task_for;
use atm_lib::loop_rules::Selection;
use clap::{Args, Subcommand};
use serde::Serialize;

use super::{Context, WorkingFolder, print_json};

/// `atm loop next`'s options.
#[derive(Debug, Args)]
#[allow(clippy::struct_excessive_bools)] // reason: each is one of the command's flags
pub struct NextArgs {
    /// This sprint's tasks (repeatable; default: the active one)
    #[arg(long)]
    sprint: Vec<String>,
    /// These tasks, in this order
    #[arg(long, value_name = "ID,ID")]
    tasks: Option<String>,
    /// Every task: the active sprint, the planned ones, the backlog
    #[arg(long)]
    all: bool,
    /// The tasks with no sprint
    #[arg(long)]
    backlog: bool,
    /// Only this task type
    #[arg(long = "type")]
    type_: Option<String>,
    /// Also tasks done together with the user (the user is watching)
    #[arg(long)]
    with_user: bool,
    /// Also start and claim it, atomically
    #[arg(long)]
    claim: bool,
    /// Pick among same-kind statuses
    #[arg(long)]
    status: Option<String>,
    /// Who you are
    #[arg(long)]
    agent: Option<String>,
}

/// The loop's commands.
#[derive(Debug, Subcommand)]
pub enum LoopCommand {
    /// The task /atm-loop-tasks works on next (exit code 3 if there is none).
    Next(NextArgs),
}

/// Run a loop command in `folder`; its exit code (3 when no task is available).
///
/// # Errors
/// Two selections at once, and what atm-lib refuses.
pub fn run(command: LoopCommand, ctx: Context, folder: &mut WorkingFolder) -> Result<u8> {
    match command {
        LoopCommand::Next(args) => next(args, ctx, folder),
    }
}

fn next(args: NextArgs, ctx: Context, folder: &mut WorkingFolder) -> Result<u8> {
    let given: Vec<&str> = [
        ("--sprint", !args.sprint.is_empty()),
        (
            "--tasks",
            args.tasks.as_deref().is_some_and(|t| !t.is_empty()),
        ),
        ("--all", args.all),
        ("--backlog", args.backlog),
    ]
    .into_iter()
    .filter(|(_, set)| *set)
    .map(|(flag, _)| flag)
    .collect();
    if given.len() > 1 {
        return Err(Error::Invalid(format!(
            "{} can't both be given: they choose the tasks in different ways",
            given.join(" and ")
        )));
    }
    if ctx.dry_run {
        println!(
            "[dry-run] would {} the next task",
            if args.claim { "claim" } else { "show" }
        );
        return Ok(0);
    }
    let references: Vec<String> = args
        .tasks
        .as_deref()
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|i| !i.is_empty())
        .map(String::from)
        .collect();
    let mut sel = Selection {
        sprints: args.sprint,
        tasks: Vec::new(),
        all: args.all,
        backlog: args.backlog,
        task_type: args.type_.as_deref().map(TypeId::parse).transpose()?,
    };
    let project = folder.project_as(args.agent.as_deref())?;
    // Keys, earlier prefixes, aliases or UUIDs (ADR-007 §5)
    sel.tasks = project.resolve_tasks(&references)?;
    let result = next_task_for(
        project,
        &sel,
        args.with_user,
        args.claim,
        args.status.as_deref(),
    )?;
    for claim in &result.expired {
        eprintln!(
            "atm: lease of {} by {} expired; it is available again",
            claim
                .task()
                .map_or_else(|| "None".to_string(), ToString::to_string),
            claim
                .agent()
                .map_or_else(|| "None".to_string(), ToString::to_string)
        );
    }
    if ctx.json {
        // Whether the agent's reviews are watched (ATM-642): the loop starts its watch first when not
        let watch = project
            .actor()
            .and_then(|me| atm_lib::review_listen::watch_state(project, me).ok());
        print_json(&LoopPick {
            task: &result.task,
            claim: &result.claim,
            reason: &result.reason,
            watch: &watch,
        });
    } else if let Some(task) = &result.task {
        let verb = if result.claim.is_some() {
            "Claimed"
        } else {
            "Next"
        };
        let where_ = task.sprint().map_or("backlog", SprintId::as_str);
        folder.say(&format!(
            "{verb}: {} {} ({where_}, {})",
            task.id().map_or("None", TaskId::as_str),
            task.name().unwrap_or_default(),
            task.task_type().map_or("None", TypeId::as_str)
        ));
    } else {
        println!(
            "No task available: {}.",
            result.reason.as_deref().unwrap_or("None")
        );
    }
    Ok(if result.task.is_some() { 0 } else { 3 })
}

/// `atm loop next --json`: the task picked (none: why), its claim, and the reviews' watch.
#[derive(Serialize)]
struct LoopPick<'a, T, C, R, W> {
    task: &'a T,
    claim: &'a C,
    reason: &'a R,
    watch: &'a W,
}

#[cfg(test)]
mod tests;
