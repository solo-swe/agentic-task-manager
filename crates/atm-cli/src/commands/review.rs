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
    #[arg(long, value_name = "BASE..HEAD", conflicts_with = "uncommitted")]
    range: Option<String>,
    #[arg(long)]
    uncommitted: bool,
    #[arg(long, value_name = "REV")]
    base: Option<String>,
}

/// A comment's text: given, or from a file.
#[derive(Debug, Args, Default, Clone)]
pub struct Body {
    #[arg(long, conflicts_with = "body_file")]
    body: Option<String>,
    #[arg(long, value_name = "FILE")]
    body_file: Option<String>,
}

/// The review commands, a group each (ATM-711), each group's enum in its module with its `run`; flattened, so the
/// command line is the same (`atm review comment …`).
#[derive(Debug, Subcommand)]
pub enum ReviewCommand {
    #[command(flatten)]
    Open(open::OpenCommand),
    #[command(flatten)]
    Read(read::ReadCommand),
    #[command(flatten)]
    Talk(talk::TalkCommand),
    #[command(flatten)]
    Decide(decide::DecideCommand),
    #[command(flatten)]
    Listen(listen::ListenCommand),
}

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

fn files_in(
    project: &Project,
    cwd: &Path,
    round: &Increment,
    base: Option<&atm_common::ObjectId>,
) -> Result<usize> {
    let here = reviews::repository_here(&vcs_of(project)?, cwd)?;
    Ok(rounds::files_changed(&here, round, base)?.len())
}

const SAY_WHAT: &str = "say what to review: --range BASE..HEAD or --uncommitted";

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

fn reviews_reached(folder: &mut WorkingFolder) -> Result<()> {
    match reviews::store(folder.project_as(None)?)?.unreached() {
        Some(why) => Err(Error::failed(why)),
        None => Ok(()),
    }
}

fn reference(review: &str) -> ReviewRef {
    ReviewRef(review.to_string())
}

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

#[derive(Serialize)]
struct CommentAnswer<'a, R, C> {
    review: &'a R,
    comment: &'a C,
}

#[derive(Serialize)]
struct ReplyAnswer<'a, R, C, T> {
    review: &'a R,
    comment: &'a C,
    reply_to: &'a T,
}

#[derive(Serialize)]
struct CommentResolution<'a, R, C> {
    review: &'a R,
    comment: &'a C,
    resolved: bool,
}

#[derive(Serialize)]
struct PokeAnswer<'a, R, P> {
    review: &'a R,
    poke: &'a P,
}

#[derive(Serialize)]
struct DraftsAnswer<'a, R, D> {
    review: &'a R,
    drafts: &'a D,
}

#[derive(Serialize)]
struct DraftRemoval<'a, R, D> {
    review: &'a R,
    draft: &'a D,
    removed: bool,
}

#[derive(Serialize)]
struct RoundRecord<'a, R, N, B> {
    review: &'a R,
    round: N,
    recorded: B,
}

#[derive(Serialize)]
struct ReviewDiff<'a, R, N, A, D, L> {
    review: &'a R,
    round: N,
    against: A,
    diff: &'a D,
    #[serde(skip_serializing_if = "Option::is_none")]
    review_lines: Option<L>,
}

#[derive(Serialize)]
struct ListedReview<'a, H, B> {
    review: &'a H,
    branch: &'a B,
}

#[derive(Serialize)]
struct WaitTimeout<'a, R> {
    review: &'a R,
    timed_out: bool,
}

mod decide;
mod listen;
mod open;
mod read;
mod talk;

#[cfg(test)]
use listen::duration_of;
#[cfg(test)]
use talk::parse_lines;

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
