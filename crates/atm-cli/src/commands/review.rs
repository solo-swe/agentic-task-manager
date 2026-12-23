//! `atm review`: code reviews recorded in the project (docs/code-review-design.md §3.9, ATM-566), thin mappings to
//! atm-lib's `reviews` (which keeps the tasks in step). Comments are task text: printed for people through
//! `output::clean` (I30), never run (I1).

use std::path::Path;

use atm_common::{Error, Result};
use atm_lib::Project;
use atm_lib::reviews::comments_md::{self, CommentsFile};
use atm_lib::reviews::{
    self, Actor, CommentFilter, CommentId, Increment, ReviewFilter, ReviewHeader, ReviewRef,
    ReviewStore, Reviews, Round, RoundKind, Side, Status, rounds, vcs as vcs_of,
};
use clap::{Args, Subcommand};
use serde::Serialize;

use super::{Context, WorkingFolder, print_json};

/// What a round is made of: a commit range, or the working tree against a commit. A document is reviewed as the
/// commit that adds or changes it (ADR-018: a round is commits; `--file` is gone, CR-471).
#[derive(Debug, Args, Default)]
pub struct Change {
    /// A commit range, BASE..HEAD
    #[arg(long, value_name = "BASE..HEAD", conflicts_with = "uncommitted")]
    range: Option<String>,
    /// Uncommitted changes (new files too) against --base (HEAD by default)
    #[arg(long)]
    uncommitted: bool,
    /// With --uncommitted: the commit they are against
    #[arg(long, value_name = "REV")]
    base: Option<String>,
}

/// A comment's text: given, or from a file.
#[derive(Debug, Args, Default, Clone)]
pub struct Body {
    /// The text (Markdown)
    #[arg(long, conflicts_with = "body_file")]
    body: Option<String>,
    /// The text, from a file
    #[arg(long, value_name = "FILE")]
    body_file: Option<String>,
}

/// The review commands, a group each (ATM-711), each group's enum in its module with its `run`; flattened, so the
/// command line is the same (`atm review comment …`).
#[derive(Debug, Subcommand)]
pub enum ReviewCommand {
    // create, live, round, tasks
    #[command(flatten)]
    Open(open::OpenCommand),
    // list, show, comments
    #[command(flatten)]
    Read(read::ReadCommand),
    // comment, poke, draft, reply, edit, resolve
    #[command(flatten)]
    Talk(talk::TalkCommand),
    // submit, close
    #[command(flatten)]
    Decide(decide::DecideCommand),
    // wait, watch, inbox
    #[command(flatten)]
    Listen(listen::ListenCommand),
}

/// The text `body` gives, read from its file when it names one; refused when there is none, or it is blank.
pub(crate) fn text_of(body: Body, cwd: &Path) -> Result<String> {
    let text = match (body.body, body.body_file) {
        (Some(text), _) => text,
        (None, Some(file)) => crate::option_file::read_option_file(cwd, "body-file", &file)?,
        (None, None) => {
            return Err(Error::Invalid(
                "give the text with --body or --body-file".into(),
            ));
        }
    };
    if text.trim().is_empty() {
        return Err(Error::Invalid("the text is empty".into()));
    }
    Ok(text)
}

/// A round from what the command names, and where the range it was made of starts (a commit round's); with nothing
/// named, the same kind as `previous` (a range needs naming), in the same repository.
fn new_round(
    project: &Project,
    change: &Change,
    cwd: &Path,
    previous: Option<&Round>,
) -> Result<(Increment, Option<atm_common::ObjectId>)> {
    if let Some(range) = &change.range {
        let (base, head) = range
            .split_once("..")
            .ok_or_else(|| Error::Invalid(format!("--range takes BASE..HEAD, not {range}")))?;
        let here = reviews::repository_here(&vcs_of(project)?, cwd)?;
        let made = rounds::from_range(
            &here,
            base,
            if head.is_empty() { "HEAD" } else { head },
            &project.review_actor(),
        )?;
        return Ok((made.round, Some(made.base)));
    }
    Ok((uncommitted_round(project, change, cwd, previous)?, None))
}

/// How many files `round` changes, made from what the command names and starting at `base` ([`new_round`]'s), in the
/// repository here: what a dry run says it would review.
fn files_in(
    project: &Project,
    cwd: &Path,
    round: &Increment,
    base: Option<&atm_common::ObjectId>,
) -> Result<usize> {
    let here = reviews::repository_here(&vcs_of(project)?, cwd)?;
    Ok(rounds::files_changed(&here, round, base)?.len())
}

/// What to say when a command names no change it can review.
const SAY_WHAT: &str = "say what to review: --range BASE..HEAD or --uncommitted";

/// A round of the working copy, as [`new_round`] makes it. A review of files as they are (made with `--file` before
/// CR-471) still reads, but takes no new round of files: its next round is a range or the working copy, named.
fn uncommitted_round(
    project: &Project,
    change: &Change,
    cwd: &Path,
    previous: Option<&Round>,
) -> Result<Increment> {
    let vcs = vcs_of(project)?;
    let by = project.review_actor();
    match (change.uncommitted, previous) {
        (true, _) => rounds::from_working(
            &reviews::repository_here(&vcs, cwd)?,
            change.base.as_deref().unwrap_or("HEAD"),
            &by,
        ),
        (false, Some(last)) => match &last.kind {
            RoundKind::Working { base } => rounds::from_working(
                &rounds::repository(&vcs, last)?,
                change.base.as_deref().unwrap_or(base),
                &by,
            ),
            RoundKind::Files => Err(Error::Invalid(format!(
                "{SAY_WHAT}: files as they are are no longer reviewed; commit the file and name the commit"
            ))),
            RoundKind::Range { .. } | RoundKind::Commits { .. } | RoundKind::Commit { .. } => {
                Err(Error::Invalid(SAY_WHAT.into()))
            }
        },
        (false, None) => Err(Error::Invalid(SAY_WHAT.into())),
    }
}

fn reference(review: &str) -> ReviewRef {
    ReviewRef(review.to_string())
}

/// A review's tasks as a line lists them: `ATM-1, ATM-2`
fn task_list(tasks: &[atm_common::TaskHandle]) -> String {
    tasks
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}
fn summary_line(header: &ReviewHeader) -> String {
    let tasks = if header.tasks.is_empty() {
        String::new()
    } else {
        format!(" · {}", task_list(&header.tasks))
    };
    format!(
        "{} · {} · {}{tasks}",
        header.reference,
        header.status.name().replace('_', " "),
        header.title
    )
}

/// A review's value as JSON (its types are serde's; the CLI names no serde itself).
/// A comment made, changed or reopened: its review and its ID.
#[derive(Serialize)]
struct CommentAnswer<'a, R, C> {
    review: &'a R,
    comment: &'a C,
}

/// A reply made: its review, its ID and the comment it answers.
#[derive(Serialize)]
struct ReplyAnswer<'a, R, C, T> {
    review: &'a R,
    comment: &'a C,
    reply_to: &'a T,
}

/// A comment resolved or reopened: its review, its ID and whether it is resolved now.
#[derive(Serialize)]
struct CommentResolution<'a, R, C> {
    review: &'a R,
    comment: &'a C,
    resolved: bool,
}

/// A poke made: its review and its ID.
#[derive(Serialize)]
struct PokeAnswer<'a, R, P> {
    review: &'a R,
    poke: &'a P,
}

/// The user's drafts on a review.
#[derive(Serialize)]
struct DraftsAnswer<'a, R, D> {
    review: &'a R,
    drafts: &'a D,
}

/// A draft thrown away: its review, its ID, and that it is.
#[derive(Serialize)]
struct DraftRemoval<'a, R, D> {
    review: &'a R,
    draft: &'a D,
    removed: bool,
}

/// A round added: its review, its number, and whether it was recorded (false: the same as the last).
#[derive(Serialize)]
struct RoundRecord<'a, R, N, B> {
    review: &'a R,
    round: N,
    recorded: B,
}

/// A review's diff: its review, the round and the one it is against, the patch, and each file's lines the review's
/// tasks wrote (ATM-1129), when that is known.
#[derive(Serialize)]
struct ReviewDiff<'a, R, N, A, D, L> {
    review: &'a R,
    round: N,
    against: A,
    diff: &'a D,
    #[serde(skip_serializing_if = "Option::is_none")]
    review_lines: Option<L>,
}

/// A review listed: its header, and the branch it is on.
#[derive(Serialize)]
struct ListedReview<'a, H, B> {
    review: &'a H,
    branch: &'a B,
}

/// A wait that ended with nothing to tell.
#[derive(Serialize)]
struct WaitTimeout<'a, R> {
    review: &'a R,
    timed_out: bool,
}

// The commands, a module per group (ATM-711), after the macro they use
mod decide;
mod listen;
mod open;
mod read;
mod talk;

#[cfg(test)]
use listen::duration_of;
#[cfg(test)]
use talk::parse_lines;

/// The statuses `--status <name>` stands for: `open`, every review not decided yet (ATM-613); any other, its own.
fn status_of(name: &str) -> Result<Vec<Status>> {
    Status::filter_named(name).ok_or_else(|| {
        Error::Invalid(format!(
            "no status {name}: open (any not decided yet), draft, waiting, live, changes_requested, approved or closed"
        ))
    })
}

/// Run a review command in `folder`.
///
/// # Errors
/// What the review's rules or atm-lib refuse, and a project or review that can't be read.
pub fn run(command: ReviewCommand, ctx: Context, folder: &mut WorkingFolder) -> Result<u8> {
    match command {
        ReviewCommand::Open(command) => open::run(command, ctx, folder),
        ReviewCommand::Read(command) => read::run(command, ctx, folder),
        ReviewCommand::Talk(command) => talk::run(command, ctx, folder),
        ReviewCommand::Decide(command) => decide::run(command, ctx, folder),
        ReviewCommand::Listen(command) => listen::run(command, ctx, folder),
    }
}

#[cfg(test)]
mod tests;
