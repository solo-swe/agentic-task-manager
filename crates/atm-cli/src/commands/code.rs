//! `atm code`: what is behind the project's code (ADR-018 §4.8, ATM-1133). `annotate` says, for a line, a range or a
//! whole file, the tasks that wrote it, the review rounds it went through and the comments on it, so an agent reads
//! a line's history before it changes it.

use atm_common::Result;
use atm_lib::reviews::{
    ChainRef, CommitId, FileAnnotation, LineAnnotation, LineAnnotations, LineChain, LineRange,
    LineVersion, Owner, RoundRef, annotate_lines, annotate_whole_file, line_range, shown_file,
};
use clap::Subcommand;

use super::{Context, WorkingFolder, print_json};

/// The code commands.
#[derive(Debug, Subcommand)]
pub enum CodeCommand {
    /// What is behind a file's lines: the tasks that wrote them, the review rounds they went through, the comments on
    /// them. With lines, each in full (every commit that changed it, comments on earlier versions too); without, every
    /// line at a glance.
    Annotate {
        /// The file, from here: `<path>`, `<path>:<line>` or `<path>:<first>-<last>` (at most 200 lines)
        target: String,
        /// The file as this revision has it (a commit, a branch, `HEAD~2`); the working copy's without
        #[arg(long)]
        at: Option<String>,
    },
}

/// Run a code command in `folder`.
///
/// # Errors
/// What atm-lib refuses: a project outside git, a path outside it, a revision git hasn't, lines the file hasn't.
pub fn run(command: CodeCommand, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    let CodeCommand::Annotate { target, at } = command;
    annotate(folder, ctx, &target, at.as_deref())
}

/// `atm code annotate` of `target` (as revision `at` has it) in `folder`'s project.
fn annotate(
    folder: &mut WorkingFolder,
    ctx: Context,
    target: &str,
    at: Option<&str>,
) -> Result<()> {
    let (path, lines) = target_of(target)?;
    let cwd = folder.path().to_path_buf();
    let project = folder.project()?;
    let shown = shown_file(project, path, at, &cwd)?;
    let Some(lines) = lines else {
        let annotated = annotate_whole_file(project, &shown)?;
        if ctx.json {
            print_json(&annotated);
            return Ok(());
        }
        for text in file_at_a_glance(path, &annotated) {
            say!(project, "{text}");
        }
        return Ok(());
    };
    let annotated = annotate_lines(project, &shown, lines)?;
    if ctx.json {
        print_json(&annotated);
        return Ok(());
    }
    for line in &annotated.lines {
        for text in line_in_full(path, line, &annotated) {
            say!(project, "{text}");
        }
    }
    Ok(())
}

/// The path and the lines `target` names: lines after its last `:` when what follows is digits and a `-` (so a path
/// with a `:` of its own is still a path).
fn target_of(target: &str) -> Result<(&str, Option<LineRange>)> {
    match target.rsplit_once(':') {
        Some((path, lines))
            if !path.is_empty()
                && !lines.is_empty()
                && lines.chars().all(|c| c.is_ascii_digit() || c == '-') =>
        {
            Ok((path, Some(line_range(lines)?)))
        }
        _ => Ok((target, None)),
    }
}

/// A commit as a person reads it: its first 7 digits.
fn short(commit: &CommitId) -> &str {
    let id = commit.object().as_str();
    &id[..id.len().min(7)]
}

fn owner_text(owner: Option<&Owner>) -> String {
    match owner {
        None => "not committed".to_owned(),
        Some(Owner::Task(task)) => task.to_string(),
        Some(Owner::Baseline) => "baseline".to_owned(),
        Some(Owner::Unknown(commit)) => format!("{} (no task)", short(commit)),
    }
}

fn round_text(round: &RoundRef) -> String {
    format!("{} round {}", round.review.0, round.round)
}

fn chain_text(chain: &ChainRef) -> String {
    format!("{} {}", chain.review.0, chain.chain.0)
}

fn line_chain_text(chain: &LineChain) -> String {
    match &chain.version {
        LineVersion::Current => chain_text(&chain.chain),
        LineVersion::Earlier { changed_by } => format!(
            "{} (on an earlier version, changed by {})",
            chain_text(&chain.chain),
            short(changed_by)
        ),
    }
}

/// `items` as one list, or `none`.
fn listed(items: &[String]) -> String {
    if items.is_empty() {
        "none".to_owned()
    } else {
        items.join(", ")
    }
}

/// `owner`, with its task's name when `named` has one.
fn named_owner(owner: Option<&Owner>, named: &LineAnnotations) -> String {
    let text = owner_text(owner);
    let Some(Owner::Task(key)) = owner else {
        return text;
    };
    match named
        .tasks
        .iter()
        .find(|t| t.key == *key)
        .and_then(|t| t.name.as_deref())
    {
        Some(name) => format!("{text} ({name})"),
        None => text,
    }
}

/// A line in full: who wrote it, then its history, its reviews, and its comments one a line, each with who started
/// it and its first line (`named`'s).
fn line_in_full(path: &str, line: &LineAnnotation, named: &LineAnnotations) -> Vec<String> {
    let history: Vec<String> = line
        .history
        .iter()
        .map(|change| {
            format!(
                "{} {}",
                short(&change.commit),
                owner_text(Some(&change.owner))
            )
        })
        .collect();
    let reviews: Vec<String> = line
        .reviews
        .iter()
        .map(|round| {
            let title = named.reviews.iter().find(|r| r.review == round.review);
            match title {
                Some(review) => format!("{} ({})", round_text(round), review.title),
                None => round_text(round),
            }
        })
        .collect();
    let mut text = vec![
        format!(
            "{path}:{}  {}",
            line.line.0,
            named_owner(line.owner.as_ref(), named)
        ),
        format!("  changed by: {}", listed(&history)),
        format!("  reviewed in: {}", listed(&reviews)),
    ];
    if line.chains.is_empty() {
        text.push("  comments: none".to_owned());
        return text;
    }
    text.push("  comments:".to_owned());
    for chain in &line.chains {
        let said = named
            .comments
            .iter()
            .find(|c| c.review == chain.chain.review && c.chain == chain.chain.chain);
        text.push(match said {
            Some(comment) => format!(
                "    {}, {}: {}",
                line_chain_text(chain),
                comment.author,
                comment.excerpt
            ),
            None => format!("    {}", line_chain_text(chain)),
        });
    }
    text
}

/// A file at a glance: a line for each of its lines, then the comments on the whole file.
fn file_at_a_glance(path: &str, file: &FileAnnotation) -> Vec<String> {
    let mut lines: Vec<String> = file
        .lines
        .iter()
        .map(|line| {
            let mut text = format!(
                "{path}:{}  {}",
                line.line.0,
                owner_text(line.owner.as_ref())
            );
            if !line.reviews.is_empty() {
                let reviews: Vec<String> = line.reviews.iter().map(round_text).collect();
                text = format!("{text}  reviewed in {}", reviews.join(", "));
            }
            if !line.chains.is_empty() {
                let chains: Vec<String> = line.chains.iter().map(chain_text).collect();
                text = format!("{text}  comments {}", chains.join(", "));
            }
            text
        })
        .collect();
    if !file.file_chains.is_empty() {
        let chains: Vec<String> = file.file_chains.iter().map(chain_text).collect();
        lines.push(format!(
            "{path}  comments on the whole file: {}",
            chains.join(", ")
        ));
    }
    lines
}

#[cfg(test)]
mod tests;
