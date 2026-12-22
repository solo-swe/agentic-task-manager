//! `atm task comment` and `atm task resolve` (docs/inbox-as-tasks-design.md §4.1): a task's conversation, threads
//! as a review's chains without the code anchor.

use atm_common::Result;
use atm_common::task::CommentId;
use atm_lib::changes::{CommentRequest, comment_on_task, resolve_task_thread, thread_of};
use clap::Args;

use super::super::review::Body;
use super::super::{Context, WorkingFolder, print_json};

/// `atm task comment`'s arguments.
#[derive(Debug, Args)]
pub struct CommentArgs {
    /// The task ID
    task_id: String,
    #[command(flatten)]
    body: Body,
    /// The thread it replies to (its first comment's ID: c3); without it, it starts a thread
    #[arg(long, value_name = "THREAD")]
    reply_to: Option<String>,
    /// It needs an outcome (a question to answer, a change to make): the thread is an issue until resolved
    #[arg(long, conflicts_with = "no_issue")]
    issue: bool,
    /// The thread no longer needs one
    #[arg(long)]
    no_issue: bool,
    /// Who writes it
    #[arg(long)]
    agent: Option<String>,
}

/// `atm task resolve`'s arguments.
#[derive(Debug, Args)]
pub struct ResolveArgs {
    /// The task ID
    task_id: String,
    /// The thread (its first comment's ID: c3)
    thread: String,
    /// Who resolves it
    #[arg(long)]
    agent: Option<String>,
}

/// Run `atm task comment` in `folder`.
///
/// # Errors
/// No text, an unknown task or thread, a comment too long, what the rules refuse, a store error.
pub fn comment(args: &CommentArgs, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    let text = super::super::review::text_of(args.body.clone(), folder.path())?;
    let issue = match (args.issue, args.no_issue) {
        (true, _) => Some(true),
        (_, true) => Some(false),
        _ => None,
    };
    let project = folder.project_as(args.agent.as_deref())?;
    let task_id = project.working_task(&args.task_id)?;
    let doing = args.reply_to.as_ref().map_or_else(
        || format!("start a thread on {}", args.task_id),
        |thread| format!("reply to {thread} on {}", args.task_id),
    );
    if ctx.dry(&doing) {
        return Ok(());
    }
    let request = CommentRequest {
        text,
        reply_to: args.reply_to.clone(),
        issue,
        from_project: None,
    };
    let made = comment_on_task(project, &task_id, &request)?;
    let thread = made.thread();
    if ctx.json {
        print_json(&thread);
    } else {
        let issue = thread
            .as_ref()
            .filter(|t| t.open)
            .map_or("", |_| ", an open issue");
        folder.say(&format!(
            "{}: {} written{issue}",
            args.task_id, made.comment
        ));
    }
    Ok(())
}

/// Run `atm task resolve` in `folder`.
///
/// # Errors
/// An unknown task or thread, one that isn't an open issue, an agent resolving another's, a store error.
pub fn resolve(args: &ResolveArgs, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    let project = folder.project_as(args.agent.as_deref())?;
    let task_id = project.working_task(&args.task_id)?;
    if ctx.dry(&format!("resolve {} on {}", args.thread, args.task_id)) {
        return Ok(());
    }
    let task = resolve_task_thread(project, &task_id, &args.thread)?;
    if ctx.json {
        print_json(&thread_of(&task, &CommentId::parse(&args.thread)?));
    } else {
        folder.say(&format!("{}: {} resolved", args.task_id, args.thread));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
