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
        #[arg(long)]
        title: String,
        #[arg(long = "task", value_name = "KEY")]
        tasks: Vec<String>,
        #[command(flatten)]
        change: Change,
        #[arg(long, value_name = "FILE")]
        summary_file: Option<String>,
        #[arg(long = "reviewer", value_name = "NAME")]
        reviewers: Vec<String>,
        #[arg(long)]
        draft: bool,
        #[arg(long)]
        agent: Option<String>,
    },
    /// Open a live review: the working tree against --baseline, as it is being made, commented on and closed. With a
    /// live review named, compare its working tree with --baseline instead.
    Live {
        #[arg(requires = "baseline", conflicts_with_all = ["title", "reviewers"])]
        review: Option<String>,
        #[arg(long, visible_alias = "base", value_name = "REV")]
        baseline: Option<String>,
        #[arg(long)]
        title: Option<String>,
        #[arg(long = "reviewer", value_name = "NAME")]
        reviewers: Vec<String>,
        #[arg(long)]
        agent: Option<String>,
    },
    /// The author's next round, after addressing the comments (the same kind as the last one unless given).
    Round {
        review: String,
        #[command(flatten)]
        change: Change,
        #[arg(long, value_name = "FILE")]
        note_file: Option<String>,
        #[arg(long, value_name = "FILE")]
        summary_file: Option<String>,
        #[arg(long)]
        agent: Option<String>,
    },
    /// Name more tasks in a review, or fewer.
    Tasks {
        review: String,
        #[arg(long, value_name = "KEY")]
        add: Vec<String>,
        #[arg(long, value_name = "KEY")]
        remove: Vec<String>,
        #[arg(long)]
        agent: Option<String>,
    },
}

#[allow(clippy::too_many_lines, reason = "one arm per command")]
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
            let baseline = reviews::rounds::baseline(&reviews::vcs(project)?, rev)?;
            if ctx.dry_run {
                say!(project, "[dry-run] would open a live review “{title}”");
                return Ok(0);
            }
            let live = reviews::new_live_review(
                &title,
                Some(project.review_actor()),
                reviewers.into_iter().map(Actor::from).collect(),
                baseline,
            );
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

fn note_text(text: &str) -> Markdown {
    let note = text.trim_end();
    Markdown::new(if note.trim().is_empty() { "" } else { note })
}

#[cfg(test)]
mod tests;
