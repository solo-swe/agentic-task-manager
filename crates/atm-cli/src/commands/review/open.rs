//! Opening a review and its rounds: `create`, `live`, `round`, `tasks`.

use clap::Subcommand;

use atm_lib::reviews::Markdown;
use atm_lib::reviews::rounds::RangeRound;

use super::RoundRecord;
use super::{
    Actor, Change, Context, Result, Status, WorkingFolder, files_in, new_round, print_json,
    reference, reviews, summary_line, task_list,
};

/// The commands that open a review and add to it (in `atm review`'s list, ATM-711).
#[derive(Debug, Subcommand)]
pub enum OpenCommand {
    /// Open a review of a change: a commit range, or uncommitted changes. A document is reviewed as the commit adding
    /// it.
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
    /// Open a live review: the working tree against --baseline, as it is being made, commented on and closed. With a
    /// live review named, compare its working tree with --baseline instead.
    Live {
        /// The live review whose baseline to change (CR-7); none: open one
        #[arg(requires = "baseline", conflicts_with_all = ["title", "reviewers"])]
        review: Option<String>,
        /// The commit it is against, or a branch, resolved to the commit it is at (HEAD by default)
        #[arg(long, visible_alias = "base", value_name = "REV")]
        baseline: Option<String>,
        /// One line saying what it is
        #[arg(long)]
        title: Option<String>,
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
            let (mut first, baseline) = new_round(project, &change, cwd, None)?;
            // The first round's note is the summary it opens with (ATM-1115)
            first.note = note_text(&summary);
            if ctx.dry_run {
                let files = files_in(project, cwd, &first, baseline.as_ref())?;
                say!(
                    project,
                    "[dry-run] would open a review “{title}” of {files} file(s)"
                );
                return Ok(0);
            }
            let status = if draft {
                Status::Draft
            } else {
                Status::Waiting
            };
            let data = reviews::review_data(
                &title,
                &summary,
                status,
                Some(project.review_actor()),
                reviewers.into_iter().map(Actor::from).collect(),
            );
            let review = reviews::new_code_review(
                data,
                reviews::task_handles(&tasks)?,
                reviews::baseline_at(baseline.as_ref()),
            );
            let header = reviews::create(project, review, &first)?;
            if ctx.json {
                print_json(&header);
            } else {
                say!(project, "Opened {}", summary_line(&header));
            }
        }
        OpenCommand::Live {
            review,
            baseline: rev,
            title,
            reviewers,
            agent,
        } => {
            let project = folder.project_as(agent.as_deref())?;
            let rev = rev.as_deref().unwrap_or("HEAD");
            if let Some(review) = review {
                // Another baseline for an open live review (ATM-1123)
                if ctx.dry_run {
                    say!(project, "[dry-run] would compare {review} with {rev}");
                    return Ok(0);
                }
                let header = reviews::set_baseline(project, &reference(&review), rev)?;
                if ctx.json {
                    print_json(&header);
                } else {
                    let commit = header.baseline.as_ref().map_or("", |b| &b.as_str()[..7]);
                    say!(
                        project,
                        "{}: the working copy against {commit}",
                        header.reference
                    );
                }
                return Ok(0);
            }
            let title = title.unwrap_or_else(|| "Live review".into());
            // The working copy against its baseline, with no round and no task (ADR-018 §4.7, ATM-1123)
            let baseline = reviews::rounds::baseline(&reviews::vcs(project)?, rev)?;
            if ctx.dry_run {
                say!(project, "[dry-run] would open a live review “{title}”");
                return Ok(0);
            }
            // A person opening it reviews an agent's work: atm-lib names the author
            let live = reviews::new_live_review(
                &title,
                Some(project.review_actor()),
                reviewers.into_iter().map(Actor::from).collect(),
                baseline,
            );
            // Refused only by a review store that can't be written (atm-lib's tests)
            let header = reviews::create_live(project, live);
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
            let found = reviews::read(project, &reference(&review))?;
            let last = found.rounds.last();
            // The note and the new summary read before anything is written
            let summary = summary_file
                .map(|file| crate::option_file::read_option_file(cwd, "summary-file", &file))
                .transpose()?;
            let note = note_file
                .map(|file| crate::option_file::read_option_file(cwd, "note-file", &file))
                .transpose()?;
            let (mut round, base) = new_round(project, &change, cwd, last)?;
            round.note = note_text(note.as_deref().unwrap_or_default());
            if ctx.dry_run {
                let noted = !round.note.as_str().is_empty();
                let with = match (noted, summary.is_some()) {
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
                    reviews::add_range_round(project, reference, &RangeRound { round, base })?
                }
                None => reviews::add_round(project, reference, &round)?,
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

/// A round's note as given in a file: without its trailing blank lines; empty when it says nothing.
fn note_text(text: &str) -> Markdown {
    let note = text.trim_end();
    Markdown::new(if note.trim().is_empty() { "" } else { note })
}

#[cfg(test)]
mod tests;
