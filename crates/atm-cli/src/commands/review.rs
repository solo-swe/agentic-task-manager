//! `atm review`: code reviews recorded in the project (docs/code-review-design.md §3.9, ATM-566), thin mappings to
//! atm-lib's `reviews` (which keeps the tasks in step). Comments are task text: printed for people through
//! `output::for_people` (I30), never run (I1).

use std::path::Path;

use atm_common::{Error, Result};
use atm_lib::Project;
use atm_lib::reviews::comments_md::{self, CommentsFile};
use atm_lib::reviews::{
    self, Actor, CommentFilter, CommentId, FileStore, NewReview, NewRound, ReviewFilter,
    ReviewHeader, ReviewRef, ReviewStore, Reviews, Round, RoundKind, Side, Status, rounds,
    vcs as vcs_of,
};
use clap::{Args, Subcommand};
use serde_json::{Value, json};

use super::{Context, WorkingFolder, print_json};

/// What a round is made of: a commit range, the working tree against a commit, or files as they are.
#[derive(Debug, Args, Default)]
pub struct Change {
    /// A commit range, BASE..HEAD
    #[arg(long, value_name = "BASE..HEAD", conflicts_with_all = ["uncommitted", "files"])]
    range: Option<String>,
    /// Uncommitted changes (new files too) against --base (HEAD by default)
    #[arg(long, conflicts_with = "files")]
    uncommitted: bool,
    /// With --uncommitted: the commit they are against
    #[arg(long, value_name = "REV")]
    base: Option<String>,
    /// Files as they are, reviewed whole (repeatable)
    #[arg(long = "file", value_name = "PATH")]
    files: Vec<String>,
}

/// A comment's text: given, or from a file.
#[derive(Debug, Args, Default)]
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

fn text_of(body: Body, cwd: &Path) -> Result<String> {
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

/// A round from what the command names; with nothing named, the same kind as `previous` (a range needs naming), in
/// the same repository.
fn new_round(
    project: &Project,
    change: Change,
    cwd: &Path,
    previous: Option<&Round>,
    previous_files: &[atm_common::ProjectPath],
) -> Result<NewRound> {
    let vcs = vcs_of(project)?;
    let by = project.review_actor();
    if let Some(range) = change.range {
        let (base, head) = range
            .split_once("..")
            .ok_or_else(|| Error::Invalid(format!("--range takes BASE..HEAD, not {range}")))?;
        let here = reviews::repository_here(&vcs, cwd)?;
        return rounds::from_range(
            &here,
            base,
            if head.is_empty() { "HEAD" } else { head },
            &by,
        );
    }
    if !change.files.is_empty() {
        let mut paths = vcs.paths(&change.files, Some(cwd))?;
        // A later files round keeps the files the last one reviewed (ATM-622): naming only the file that changed made
        // a round of that file alone, whose whole change was that file and since which every other one looked deleted.
        // A file gone since isn't kept
        if previous.is_some_and(|last| last.kind == RoundKind::Files) {
            let root = project.root().map(Path::to_path_buf).unwrap_or_default();
            for kept in previous_files {
                if !paths.contains(kept) && root.join(kept.as_str()).is_file() {
                    paths.push(kept.clone());
                }
            }
        }
        return rounds::from_files(&reviews::repository_of_files(&vcs, &paths)?, &paths, &by);
    }
    match (change.uncommitted, previous) {
        (true, _) => rounds::from_working(
            &reviews::repository_here(&vcs, cwd)?,
            change.base.as_deref().unwrap_or("HEAD"),
            &by,
        ),
        (false, Some(last)) => {
            let same = rounds::repository(&vcs, last)?;
            match &last.kind {
                RoundKind::Working { base } => {
                    rounds::from_working(&same, change.base.as_deref().unwrap_or(base), &by)
                }
                RoundKind::Files => rounds::from_files(&same, previous_files, &by),
                RoundKind::Range { .. } | RoundKind::Commits { .. } => Err(Error::Invalid(
                    "say what to review: --range BASE..HEAD, --uncommitted, or --file PATH".into(),
                )),
            }
        }
        _ => Err(Error::Invalid(
            "say what to review: --range BASE..HEAD, --uncommitted, or --file PATH".into(),
        )),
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
macro_rules! as_json {
    ($value:expr) => {
        serde_json::to_value($value).unwrap_or(Value::Null)
    };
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
