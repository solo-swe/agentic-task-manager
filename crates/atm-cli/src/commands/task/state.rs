//! `atm task state <id> <state>`: a task to another state. The state
//! names the target; the command that gets there is the one for the kind the task is in (back to to do differs by it).

use atm_common::task::{Answer, Question};
use atm_common::{Claim, CommitSha, Error, Result, StatusId, Task, TaskId};
use atm_lib::changes::{StatusChange, TaskDecision, decide_task, todo_command};
use atm_lib::state::{BlockCause, Command, SkipResolution, StatusCommand, blocked_on, given_note};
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

/// The options given, by name, in the order atm's messages name them.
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

/// `command` with the options it takes ([`takes`]; an empty one is none), each checked: a note or a reason fits in a
/// note, a block says who decides and what it waits for, a skip's resolution is one there is. `duplicate_of` is the
/// task a duplicate duplicates, found already.
///
/// # Errors
/// An option that doesn't fit (exit code 2), before the task is looked at.
fn status_command(
    command: Command,
    args: &StateArgs,
    duplicate_of: Option<TaskId>,
) -> Result<StatusCommand> {
    let note = || given_note(args.note.as_deref());
    let reason = || given_note(args.reason.as_deref());
    Ok(match command {
        Command::Start => StatusCommand::Start,
        Command::Review => StatusCommand::Review { note: note()? },
        Command::Done => StatusCommand::Done {
            note: note()?,
            commit: args
                .commit
                .as_deref()
                .filter(|c| !c.is_empty())
                .map(CommitSha::parse)
                .transpose()?,
        },
        Command::Fail => StatusCommand::Fail { reason: reason()? },
        Command::Release => StatusCommand::Release { handoff: note()? },
        Command::Approve | Command::RequestChanges | Command::Reject => {
            StatusCommand::decision(command, note()?, reason()?)?
        }
        Command::Drop => StatusCommand::Drop { handoff: None },
        Command::Block => {
            let on = blocked_on(args.on.as_deref().filter(|o| !o.is_empty()))?;
            let questions = args
                .question
                .iter()
                .map(|q| Question::try_from(q.as_str()))
                .collect::<Result<Vec<_>>>()?;
            StatusCommand::Block {
                on,
                cause: BlockCause::new(questions, reason()?)?,
            }
        }
        Command::Unblock => StatusCommand::Unblock {
            answers: args
                .answer
                .iter()
                .map(|a| Answer::try_from(a.as_str()))
                .collect::<Result<Vec<_>>>()?,
            handoff: None,
        },
        Command::Reopen => StatusCommand::Reopen { reason: reason()? },
        Command::Skip => StatusCommand::Skip {
            resolution: SkipResolution::parse(args.resolution.as_deref(), duplicate_of)?,
            reason: reason()?,
        },
    })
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
    let task_id = &stored;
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
    let duplicate_of = match args.duplicate_of.as_deref().filter(|d| !d.is_empty()) {
        Some(duplicate) => Some(project.resolve_task(duplicate)?),
        None => None,
    };
    let change = status_command(command, args, duplicate_of)?;
    if ctx.dry(&project.labeled(&format!("{} {task_id}", command.name()))) {
        return Ok(());
    }
    // A task finished whose change an approved live review covers as it is now needs no other review
    // (docs/code-review-design.md §3.5); nor one whose latest review's approval still counts, no commit since it
    // (ATM-1112): it is approved, naming the review, first. Never in the way of done itself
    if command == Command::Done {
        let live = atm_lib::reviews::apply_live_approval(project, task_id);
        let said = match live {
            Ok(Some(header)) => Some(format!("approved in the live review {}", header.reference)),
            _ => match atm_lib::reviews::apply_approval(project, task_id) {
                Ok(moved) => moved.map(|header| format!("approved in {}", header.reference)),
                // A stale approval is the one refusal it makes; anything else is never in done's way
                Err(refused @ Error::Refused(_)) => return Err(refused),
                Err(_) => None,
            },
        };
        if let Some(said) = said
            && !ctx.json
        {
            say!(project, "{task_id}: {said}");
        }
    }
    let decision = decide_task(project, &change, task_id, args.status.as_deref())?;
    report_decision(command, &decision, &args.task_id, ctx, folder);
    Ok(())
}

/// A decision as [`report`] reports a status change; one made in the code review waiting on the task (ATM-967) as the
/// review it was made in, which moved its tasks: `--json` prints the review's header under `review`.
pub fn report_decision(
    command: Command,
    decision: &TaskDecision,
    task: &str,
    ctx: Context,
    folder: &mut WorkingFolder,
) {
    match decision {
        TaskDecision::OnTask(result) => report(command, result, ctx, folder),
        TaskDecision::InReview(header) => {
            if ctx.json {
                print_json(&serde_json::json!({ "review": header }));
                return;
            }
            folder.say(&format!(
                "{task}: decided in {}, now {}",
                header.reference,
                header.status.name().replace('_', " ")
            ));
        }
    }
}

/// On stderr, the claims a command found expired in `project` (their tasks went back to to do).
pub(crate) fn report_expired(project: &atm_lib::Project, expired: &[atm_common::Claim]) {
    for claim in expired {
        esay!(
            project,
            "atm: lease of {} by {} expired; it is available again",
            claim
                .task()
                .map_or_else(|| "None".to_string(), ToString::to_string),
            claim
                .agent()
                .map_or_else(|| "None".to_string(), ToString::to_string)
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
    unblocked: Option<&'a [TaskId]>,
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

/// Print what a status change did.
pub fn report(command: Command, result: &StatusChange, ctx: Context, folder: &mut WorkingFolder) {
    if let Ok(project) = folder.project() {
        report_expired(project, &result.expired);
    }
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
        result.task.id().map_or("None", TaskId::as_str),
        result.previous.as_ref().map_or("None", StatusId::as_str),
        result.task.status().map_or("None", StatusId::as_str)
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
        folder.say(&format!(
            "Now ready: {}",
            crate::commands::joined(&result.unblocked, ", ")
        ));
    }
    if let Some(hint) = &result.hint {
        say!(folder, "{}", hint.text);
    }
}
