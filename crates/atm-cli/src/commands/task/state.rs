//! `atm task state <id> <state>`: a task to another state (the Python atm's `task_state` and `run_status`). The state
//! names the target; the command that gets there is the one for the kind the task is in (back to to do differs by it).

use atm_common::{Claim, Error, Result, Task};
use atm_lib::changes::{StatusChange, change_task_status, todo_command};
use atm_lib::state::{Command, Options};
use clap::Args;
use serde::Serialize;

use super::render_task;
use crate::commands::{Context, WorkingFolder, print_json};

/// `atm task state`'s arguments and options.
#[derive(Debug, Args)]
pub struct StateArgs {
    /// The task ID
    task_id: String,
    /// Next state: todo, in_progress, in_review, done, blocked, skipped
    next_state: String,
    /// A note
    #[arg(long)]
    note: Option<String>,
    /// A reason
    #[arg(long)]
    reason: Option<String>,
    /// The task's commit SHA
    #[arg(long)]
    commit: Option<String>,
    /// skipped: why it isn't needed (wont_do, obsolete or duplicate; default wont_do)
    #[arg(long)]
    resolution: Option<String>,
    /// The task it duplicates
    #[arg(long)]
    duplicate_of: Option<String>,
    /// blocked: who has to decide
    #[arg(long, value_parser = ["user", "agent"])]
    on: Option<String>,
    /// An open question (repeatable)
    #[arg(long)]
    question: Vec<String>,
    /// An answer (repeatable)
    #[arg(long)]
    answer: Vec<String>,
    /// Pick among same-kind statuses
    #[arg(long)]
    status: Option<String>,
    /// Who runs it
    #[arg(long)]
    agent: Option<String>,
}

/// The options each command takes, by the name `atm task state` gives them.
fn takes(command: Command) -> &'static [&'static str] {
    match command {
        Command::Start | Command::Drop => &[],
        Command::Review | Command::Approve | Command::Release => &["note"],
        Command::Done => &["note", "commit"],
        Command::Reject | Command::RequestChanges | Command::Reopen | Command::Fail => &["reason"],
        Command::Block => &["on", "question", "reason"],
        Command::Unblock => &["answer"],
        Command::Skip => &["reason", "resolution", "duplicate_of"],
    }
}

/// The options given, by name, in the order the Python atm names them in its messages.
fn given(args: &StateArgs) -> [(&'static str, bool); 8] {
    let text = |o: &Option<String>| o.as_deref().is_some_and(|v| !v.is_empty());
    [
        ("note", text(&args.note)),
        ("reason", text(&args.reason)),
        ("commit", text(&args.commit)),
        ("resolution", text(&args.resolution)),
        ("duplicate_of", text(&args.duplicate_of)),
        ("on", text(&args.on)),
        ("question", !args.question.is_empty()),
        ("answer", !args.answer.is_empty()),
    ]
}

/// The command's options, only those it takes (as Python passes them to atm-lib).
fn options(command: Command, args: &StateArgs) -> Options {
    let has = |name: &str| takes(command).contains(&name);
    let pick = |name: &str, value: &Option<String>| {
        if has(name) {
            value.clone().filter(|v| !v.is_empty())
        } else {
            None
        }
    };
    Options {
        status: args.status.clone(),
        note: pick("note", &args.note),
        reason: pick("reason", &args.reason),
        commit: pick("commit", &args.commit),
        waiting_on: pick("on", &args.on),
        questions: if has("question") {
            args.question.clone()
        } else {
            Vec::new()
        },
        answers: if has("answer") {
            args.answer.clone()
        } else {
            Vec::new()
        },
        resolution: pick("resolution", &args.resolution),
        duplicate_of: pick("duplicate_of", &args.duplicate_of),
    }
}

#[cfg(test)]
mod tests;

/// Run `atm task state` in `folder`.
///
/// # Errors
/// An unknown state, options the command doesn't take or misses, and what atm-lib refuses.
pub fn run(args: &StateArgs, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    let state = args.next_state.as_str();
    let mut command = match state {
        "in_progress" => Command::Start,
        "in_review" => Command::Review,
        "done" => Command::Done,
        "todo" => Command::Fail, // chosen below by the kind the task is in now
        "blocked" => Command::Block,
        "skipped" => Command::Skip,
        other => {
            return Err(Error::Invalid(format!(
                "unknown state '{other}'. Use: blocked, done, in_progress, in_review, skipped, todo"
            )));
        }
    };
    let project = folder.project_as(args.agent.as_deref())?;
    // A key, an earlier prefix, an alias or a UUID in a keys-format project (ADR-007 §5)
    let stored = project.resolve_task(&args.task_id)?;
    let task_id = stored.as_str();
    if state == "todo" {
        // Back to to do is a different command for each kind the task is in (a failure says why: --reason)
        command = todo_command(project, task_id, args.reason.is_some())?;
    }
    let extra: Vec<String> = given(args)
        .into_iter()
        .filter(|(name, set)| *set && !takes(command).contains(name))
        .map(|(name, _)| format!("--{}", name.replace('_', "-")))
        .collect();
    if !extra.is_empty() {
        return Err(Error::Invalid(format!(
            "{}: not for {state} ({}) from where {task_id} is",
            extra.join(", "),
            command.name()
        )));
    }
    let required = match command {
        Command::Reopen | Command::Skip => Some("reason"),
        Command::Block => Some("on"),
        _ => None,
    };
    if let Some(required) = required
        && !given(args)
            .iter()
            .any(|(name, set)| *name == required && *set)
    {
        return Err(Error::Invalid(format!(
            "{state} ({}) needs --{required}",
            command.name()
        )));
    }
    let mut opts = options(command, args);
    if let Some(duplicate) = &opts.duplicate_of {
        opts.duplicate_of = Some(project.resolve_task(duplicate)?);
    }
    if ctx.dry(&format!("{} {task_id}", command.name())) {
        return Ok(());
    }
    // A task finished whose change an approved live review covers as it is now needs no other review
    // (docs/code-review-design.md §3.5): it is approved, naming the review, first. Never in the way of done itself
    if command == Command::Done
        && let Ok(Some(header)) = atm_lib::reviews::apply_live_approval(project, task_id)
        && !ctx.json
    {
        println!(
            "{task_id}: approved in the live review {}",
            header.reference
        );
    }
    let result = change_task_status(project, command, task_id, &opts)?;
    report(command, &result, ctx, folder);
    Ok(())
}

/// On stderr, the claims a command found expired (their tasks went back to to do).
fn report_expired(expired: &[atm_common::Claim]) {
    for claim in expired {
        eprintln!(
            "atm: lease of {} by {} expired; it is available again",
            claim.task().unwrap_or("None"),
            claim.agent().unwrap_or("None")
        );
    }
}

/// A status change as `--json` prints it: the task, then its claim and what the change found (the tasks a finished
/// one freed, a suggestion to archive, what to do about a task reopened in a closed sprint).
#[derive(Serialize)]
struct StatusChangeOutput<'a> {
    #[serde(flatten)]
    task: &'a Task,
    claim: Option<&'a Claim>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unblocked: Option<&'a [String]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    suggest: Option<ArchiveSuggestion<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hint: Option<&'a str>,
}

/// The suggestion to archive a status change makes, at most once a day per clone.
#[derive(Serialize)]
struct ArchiveSuggestion<'a> {
    archive: &'a atm_common::archive::ArchiveHint,
}

/// Print what a status change did, as the Python atm's `run_status` prints it.
pub fn report(command: Command, result: &StatusChange, ctx: Context, folder: &mut WorkingFolder) {
    report_expired(&result.expired);
    if ctx.json {
        print_json(&StatusChangeOutput {
            task: &result.task,
            claim: result.claim.as_ref(),
            unblocked: (command == Command::Done).then_some(result.unblocked.as_slice()),
            suggest: result
                .hint
                .as_ref()
                .map(|archive| ArchiveSuggestion { archive }),
            hint: result.stranded.as_deref(),
        });
        return;
    }
    folder.say(&format!(
        "{}: {} -> {}",
        result.task.id().unwrap_or("None"),
        result.previous.as_deref().unwrap_or("None"),
        result.task.status().unwrap_or("None")
    ));
    if let Some(stranded) = &result.stranded {
        folder.say(&format!("  {stranded}"));
    }
    if command == Command::Start
        && let Some(view) = &result.view
    {
        let palette = folder.palette();
        folder.say(&render_task(view, &palette));
    }
    if !result.unblocked.is_empty() {
        folder.say(&format!("Now ready: {}", result.unblocked.join(", ")));
    }
    if let Some(hint) = &result.hint {
        println!("{}", hint.text);
    }
}
