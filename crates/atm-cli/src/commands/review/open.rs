//! Opening a review and its rounds: `create`, `live`, `round`, `tasks`.

use clap::Subcommand;

use atm_lib::reviews::rounds::RangeRound;

use super::RoundRecord;
use super::{
    Actor, Change, Context, NewReview, Result, ReviewStore, Status, WorkingFolder, new_round,
    print_json, reference, reviews, summary_line, task_list,
};

/// The commands that open a review and add to it (in `atm review`'s list, ATM-711).
#[derive(Debug, Subcommand)]
pub enum OpenCommand {
    /// Open a review of a change: a commit range, uncommitted changes, or files as they are.
    Create {
        /// One line saying what it is
        #[arg(long)]
        title: String,
        /// A task it reviews (repeatable; its key)
        #[arg(long = "task", value_name = "KEY")]
        tasks: Vec<String>,
        #[command(flatten)]
        change: Change,
        /// The summary, in Markdown, from a file
        #[arg(long, value_name = "FILE")]
        summary_file: Option<String>,
        /// Who decides it (repeatable); none: anyone but its author
        #[arg(long = "reviewer", value_name = "NAME")]
        reviewers: Vec<String>,
        /// Keep it a draft, not waiting on anyone yet
        #[arg(long)]
        draft: bool,
        /// Who opens it
        #[arg(long)]
        agent: Option<String>,
    },
    /// Open a live review: the working tree against --base, as it is being made.
    Live {
        /// The commit it is against (HEAD by default)
        #[arg(long, value_name = "REV")]
        base: Option<String>,
        /// A task it reviews (repeatable; its key)
        #[arg(long = "task", value_name = "KEY")]
        tasks: Vec<String>,
        /// One line saying what it is
        #[arg(long, default_value = "Live review")]
        title: String,
        /// Who decides it (repeatable)
        #[arg(long = "reviewer", value_name = "NAME")]
        reviewers: Vec<String>,
        /// Who opens it
        #[arg(long)]
        agent: Option<String>,
    },
    /// The author's next round, after addressing the comments (the same kind as the last one unless given).
    Round {
        /// The review (CR-7)
        review: String,
        #[command(flatten)]
        change: Change,
        /// The round's own note, in Markdown, from a file: what this round changed and what to check now, listed
        /// under the review's description with the earlier rounds' notes
        #[arg(long, value_name = "FILE")]
        note_file: Option<String>,
        /// A new summary (the review's Description), in Markdown, from a file: when what the review is about changed
        #[arg(long, value_name = "FILE")]
        summary_file: Option<String>,
        /// Who adds it
        #[arg(long)]
        agent: Option<String>,
    },
    /// Name more tasks in a review, or fewer.
    Tasks {
        /// The review (CR-7)
        review: String,
        /// A task to add (repeatable)
        #[arg(long, value_name = "KEY")]
        add: Vec<String>,
        /// A task to take out (repeatable)
        #[arg(long, value_name = "KEY")]
        remove: Vec<String>,
        /// Who changes them
        #[arg(long)]
        agent: Option<String>,
    },
}

/// Run a command that opens a review or adds to it, in `folder`.
///
/// # Errors
/// What the review's rules or atm-lib refuse, and a project or review that can't be read.
#[allow(clippy::too_many_lines)] // reason: one arm per command
pub(super) fn run(command: OpenCommand, ctx: Context, folder: &mut WorkingFolder) -> Result<u8> {
    let cwd = folder.path();
    match command {
        OpenCommand::Create {
            title,
            tasks,
            change,
            summary_file,
            reviewers,
            draft,
            agent,
        } => {
            let project = folder.project_as(agent.as_deref())?;
            let summary = match summary_file {
                Some(file) => crate::option_file::read_option_file(cwd, "summary-file", &file)?,
                None => String::new(),
            };
            let (mut first, baseline) = new_round(project, &change, cwd, None, &[])?;
            // The first round's note is the summary it opens with (ATM-1115)
            first.note = note_text(&summary);
            if ctx.dry_run {
                say!(
                    project,
                    "[dry-run] would open a review “{title}” of {} file(s)",
                    first.files.len()
                );
                return Ok(0);
            }
            let author = project.review_actor();
            let header = reviews::create(
                project,
                NewReview {
                    title,
                    summary,
                    tasks: reviews::task_handles(&tasks)?,
                    author: Some(author),
                    reviewers: reviewers.into_iter().map(Actor::from).collect(),
                    baseline,
                    status: if draft {
                        Status::Draft
                    } else {
                        Status::Waiting
                    },
                    first,
                },
            )?;
            if ctx.json {
                print_json(&header);
            } else {
                say!(project, "Opened {}", summary_line(&header));
            }
        }
        OpenCommand::Live {
            base,
            tasks,
            title,
            reviewers,
            agent,
        } => {
            let project = folder.project_as(agent.as_deref())?;
            let change = Change {
                uncommitted: true,
                base,
                ..Change::default()
            };
            let (first, baseline) = new_round(project, &change, cwd, None, &[])?;
            if ctx.dry_run {
                say!(project, "[dry-run] would open a live review “{title}”");
                return Ok(0);
            }
            let author = project.review_actor();
            let live = NewReview {
                title,
                summary: String::new(),
                tasks: reviews::task_handles(&tasks)?,
                // A person opening it reviews an agent's work: atm-lib names the author (§3.5)
                author: Some(author),
                reviewers: reviewers.into_iter().map(Actor::from).collect(),
                baseline,
                status: Status::Live,
                first,
            };
            // Refused only by a review store that can't be written (atm-lib's tests)
            let header = reviews::create(project, live);
            let header = header?;
            if ctx.json {
                print_json(&header);
            } else {
                say!(project, "Opened {}", summary_line(&header));
            }
        }
        OpenCommand::Round {
            review,
            change,
            note_file,
            summary_file,
            agent,
        } => {
            let project = folder.project_as(agent.as_deref())?;
            let store = reviews::store(project)?;
            let found = store.get_review(&reference(&review))?;
            let last = found.rounds.last();
            // As the round recorded them: one that names no path in the project is not kept
            let files: Vec<atm_common::ProjectPath> = last
                .map(|r| {
                    r.files
                        .iter()
                        .filter_map(|f| atm_common::ProjectPath::parse(&f.path).ok())
                        .collect()
                })
                .unwrap_or_default();
            // The note and the new summary read before anything is written
            let summary = summary_file
                .map(|file| crate::option_file::read_option_file(cwd, "summary-file", &file))
                .transpose()?;
            let note = note_file
                .map(|file| crate::option_file::read_option_file(cwd, "note-file", &file))
                .transpose()?;
            let (mut round, base) = new_round(project, &change, cwd, last, &files)?;
            round.note = note.as_deref().and_then(note_text);
            if ctx.dry_run {
                let with = match (round.note.is_some(), summary.is_some()) {
                    (true, true) => ", with its note and a new summary",
                    (true, false) => ", with its note",
                    (false, true) => ", with a new summary",
                    (false, false) => "",
                };
                say!(
                    project,
                    "[dry-run] would add a round to {}{with}",
                    found.header.reference
                );
                return Ok(0);
            }
            let reference = &found.header.reference;
            let added = match base {
                Some(base) => {
                    reviews::add_range_round(project, reference, RangeRound { round, base })?
                }
                None => reviews::add_round(project, reference, round)?,
            };
            let number = added.number;
            if let Some(summary) = summary {
                reviews::edit_summary(project, &found.header.reference, summary.trim_end())?;
            }
            if ctx.json {
                print_json(&RoundRecord {
                    review: &found.header.reference,
                    round: number,
                    recorded: added.recorded,
                });
            } else {
                say!(project, "{}: round {number}", found.header.reference);
                // Its range recorded from where the round before ended (ATM-725), saying so
                if let Some(said) = added.recorded {
                    say!(project, "Round {number}: {said}");
                }
            }
        }
        OpenCommand::Tasks {
            review,
            add,
            remove,
            agent,
        } => {
            let project = folder.project_as(agent.as_deref())?;
            if ctx.dry_run {
                say!(project, "[dry-run] would change {review}'s tasks");
                return Ok(0);
            }
            let (add, remove) = (
                reviews::task_handles(&add)?,
                reviews::task_handles(&remove)?,
            );
            let header = reviews::set_tasks(project, &reference(&review), &add, &remove)?;
            if ctx.json {
                print_json(&header);
            } else {
                say!(
                    project,
                    "{}: {}",
                    header.reference,
                    if header.tasks.is_empty() {
                        "no tasks".into()
                    } else {
                        task_list(&header.tasks)
                    }
                );
            }
        }
    }
    Ok(0)
}

/// A round's note as given in a file: without its trailing blank lines; none when it says nothing.
fn note_text(text: &str) -> Option<String> {
    let note = text.trim_end();
    (!note.trim().is_empty()).then(|| note.to_string())
}

#[cfg(test)]
mod tests;
