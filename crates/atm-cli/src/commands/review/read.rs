//! Reading the reviews: `list`, `show`, `comments`.

use clap::Subcommand;

use super::{
    CommentFilter, CommentsFile, Context, FileStore, Result, ReviewFilter, ReviewRef, ReviewStore,
    RoundKind, WorkingFolder, comments_md, print_json, reference, reviews, rounds, status_of,
    summary_line, vcs_of,
};
use super::{ListedReview, ReviewDiff};

/// The commands that read the reviews (in `atm review`'s list, ATM-711).
#[derive(Debug, Subcommand)]
pub enum ReadCommand {
    /// List the reviews, of every working copy, newest first.
    List {
        /// Only these statuses (repeatable): open (any not decided yet: draft, waiting, live or changes_requested), or
        /// one of draft, waiting, live, changes_requested, approved, closed
        #[arg(long = "status", value_name = "STATUS")]
        statuses: Vec<String>,
        /// Only the reviews of this task
        #[arg(long, value_name = "KEY")]
        task: Option<String>,
        /// Only the ones you opened or decide
        #[arg(long)]
        mine: bool,
        /// Only the ones whose title, summary or comments hold every word
        #[arg(long, value_name = "TEXT")]
        search: Option<String>,
    },
    /// A review: its header, summary, rounds and comments; with --round, that round's diff (--against M: what
    /// changed since round M).
    Show {
        /// The review (CR-7)
        review: String,
        /// The round whose diff to print
        #[arg(long, value_name = "N")]
        round: Option<u32>,
        /// With --round: only what changed since this round
        #[arg(long, value_name = "M", requires = "round")]
        against: Option<u32>,
    },
    /// A review's comments, as comments.md has them, then where each stands in the latest round.
    Comments {
        /// The review (CR-7)
        review: String,
        /// Only the chains still open
        #[arg(long)]
        open: bool,
    },
}

/// Run a command that reads the reviews, in `folder`.
///
/// # Errors
/// What the review's rules or atm-lib refuse, and a project or review that can't be read.
#[allow(clippy::too_many_lines)] // reason: one arm per command
pub(super) fn run(command: ReadCommand, ctx: Context, folder: &mut WorkingFolder) -> Result<u8> {
    match command {
        ReadCommand::List {
            statuses,
            task,
            mine,
            search,
        } => {
            let project = folder.project_as(None)?;
            let me = project.review_actor();
            let wanted = task.map(|t| reviews::task_reference(project, &t));
            // Text that can't name a task fits no review
            let no_task = matches!(wanted, Some(None));
            let filter = ReviewFilter {
                statuses: statuses
                    .iter()
                    .map(|s| status_of(s))
                    .collect::<Result<Vec<_>>>()?
                    .concat(),
                task: wanted.flatten(),
            };
            let store = reviews::store(project)?;
            let words: Vec<String> = search
                .as_deref()
                .unwrap_or_default()
                .split_whitespace()
                .map(str::to_lowercase)
                .collect();
            let mut found = Vec::new();
            for f in reviews::list_naming(project, &filter)? {
                if no_task
                    || mine
                        && f.header.author.as_ref() != Some(&me)
                        && !f.header.reviewers.contains(&me)
                {
                    continue;
                }
                if !words.is_empty() {
                    // From the working copy it was found in, else the project's own store
                    let in_copy = f.working_copy.as_ref().map(|copy| {
                        FileStore::open(&copy.join(atm_common::TASK_DIR))
                            .and_then(|s| s.get_review(&ReviewRef(f.header.id.0.clone())))
                    });
                    let review = match in_copy {
                        Some(Ok(review)) => review,
                        _ => store.get_review(&f.header.reference)?,
                    };
                    let mut text = format!("{} {}", review.header.title, review.summary);
                    for comment in review.comments() {
                        text.push(' ');
                        text.push_str(&comment.body);
                    }
                    let text = text.to_lowercase();
                    if !words.iter().all(|w| text.contains(w)) {
                        continue;
                    }
                }
                found.push(f);
            }
            // Whatever the filter (ATM-617): a review atm can't read is listed as such, never left out without a word.
            // With --json, on stderr: the list stays the array older readers expect
            let unreadable: Vec<String> = store
                .unreadable()?
                .iter()
                .map(|u| {
                    format!(
                        "{} ({}): can't be read: {}. A newer atm may have written it.",
                        u.reference, u.folder, u.problem
                    )
                })
                .collect();
            if ctx.json {
                let listed: Vec<_> = found
                    .iter()
                    .map(|f| ListedReview {
                        review: &f.header,
                        branch: &f.branch,
                    })
                    .collect();
                print_json(&listed);
                for line in &unreadable {
                    esay!(project, "atm: {line}");
                }
            } else {
                if found.is_empty() {
                    say!(project, "No reviews.");
                }
                for f in &found {
                    let branch = f
                        .branch
                        .as_ref()
                        .map_or_else(String::new, |b| format!(" · {b}"));
                    say!(project, "{}{branch}", summary_line(&f.header));
                }
                for line in &unreadable {
                    say!(project, "{line}");
                }
            }
        }
        ReadCommand::Show {
            review,
            round,
            against,
        } => {
            let project = folder.project_as(None)?;
            let store = reviews::store(project)?;
            let found = store.get_review(&reference(&review))?;
            if let Some(round) = round {
                let vcs = vcs_of(project)?;
                let (patch, lines) = if reviews::is_live_review(&found) {
                    // A live review's one view, as its page's: the working copy against its baseline (ATM-1123)
                    let baseline = found.header.baseline.as_ref().ok_or_else(|| {
                        atm_common::Error::NotFound(format!(
                            "{} has no baseline",
                            found.header.reference
                        ))
                    })?;
                    let working =
                        rounds::from_working(&vcs, baseline.as_str(), &project.review_actor())?;
                    (working.patch.0, None)
                } else {
                    // The same views as the page's (ATM-725): the whole change from the review's base, or since
                    // round M
                    let since = against.map_or(rounds::RoundStart::Base, rounds::RoundStart::Round);
                    // Each round's tree rebuilt once: round M's is on the way to round N's (ATM-1134)
                    let trees = rounds::RoundTrees::new(&store);
                    let view = rounds::between(&vcs, &trees, &found, since, round)?;
                    // Whose each file's lines are (ATM-1129): known for a view between commits of a review of
                    // tasks
                    let lines = atm_lib::review_pages::review_lines(
                        project,
                        &vcs,
                        &found,
                        (round, against),
                    );
                    (view.diff.patch, lines)
                };
                if ctx.json {
                    print_json(&ReviewDiff {
                        review: &found.header.reference,
                        round,
                        against,
                        diff: &patch,
                        review_lines: lines.as_ref(),
                    });
                } else {
                    put!(project, "{patch}");
                    if let Some(lines) = lines.filter(|l| !l.is_empty()) {
                        put!(project, "\n{}", review_lines_text(&lines));
                    }
                }
                return Ok(0);
            }
            if ctx.json {
                print_json(&found);
                return Ok(0);
            }
            say!(project, "{}", summary_line(&found.header));
            let reviewers: Vec<String> = found
                .header
                .reviewers
                .iter()
                .map(ToString::to_string)
                .collect();
            say!(
                project,
                "  by {} · {} · opened {}",
                found.header.author.as_ref().map_or_else(
                    || "nobody yet (an agent's first round names them)".to_string(),
                    ToString::to_string
                ),
                if reviewers.is_empty() {
                    "decided by anyone but its author".to_string()
                } else {
                    format!("decided by {}", reviewers.join(", "))
                },
                found.header.created
            );
            // Who answers it, once taken over (ATM-1156), and whether they listen, as this machine knows
            if let Some(take) = &found.header.worker {
                let from = take
                    .from
                    .as_ref()
                    .map(|f| format!(" from {f}"))
                    .unwrap_or_default();
                let listening = if atm_lib::review_listen::listens(project, &take.by) {
                    "listening"
                } else {
                    "not listening here"
                };
                say!(
                    project,
                    "  answered by {} since {} (taken over{from}) · {listening}",
                    take.by,
                    take.at
                );
            }
            if !found.summary.is_empty() {
                println!();
                for line in found.summary.lines() {
                    say!(project, "  {line}");
                }
            }
            println!();
            // A live review: the working copy against its baseline, with no rounds (ATM-1123)
            if reviews::is_live_review(&found)
                && let Some(baseline) = &found.header.baseline
            {
                let baseline = baseline.as_str();
                say!(
                    project,
                    "  the working copy against {}",
                    &baseline[..baseline.len().min(7)]
                );
            }
            for r in &found.rounds {
                let what = match &r.kind {
                    RoundKind::Range { base, head } => format!(
                        "{}..{}",
                        &base[..base.len().min(7)],
                        &head[..head.len().min(7)]
                    ),
                    RoundKind::Commits {
                        base,
                        head,
                        commits,
                    } => format!(
                        "{} own commit(s) of {}..{}",
                        commits.len(),
                        &base[..base.len().min(7)],
                        &head[..head.len().min(7)]
                    ),
                    RoundKind::Working { base } => {
                        format!("uncommitted, on {}", &base[..base.len().min(7)])
                    }
                    RoundKind::Files => "files as they are".into(),
                    RoundKind::Commit { commit, .. } => {
                        format!("at {}", &commit[..commit.len().min(7)])
                    }
                };
                say!(
                    project,
                    "  round {} · {what} · {} file(s) · {} · {}",
                    r.number,
                    r.files.len(),
                    r.by,
                    r.at
                );
                // Its own note (ATM-1115), under it; the first round's when it is still the summary above, once
                if let Some(note) = &r.note
                    && note.trim_end() != found.summary.trim_end()
                {
                    for line in note.lines() {
                        say!(project, "    {line}");
                    }
                }
            }
            let open = found.open_comments().count();
            say!(project, "  {} chain(s), {open} open", found.chains.len());
        }
        ReadCommand::Comments { review, open } => {
            let project = folder.project_as(None)?;
            let store = reviews::store(project)?;
            let found = store.get_review(&reference(&review))?;
            let chains =
                store.list_comments(&found.header.id, &CommentFilter { open_only: open })?;
            if ctx.json {
                print_json(&chains);
            } else if chains.is_empty() {
                say!(
                    project,
                    "{}: no comments{}",
                    found.header.reference,
                    if open { " open" } else { "" }
                );
            } else {
                // Where each stands in the latest round (ATM-1130); none to say outside git
                let standings =
                    atm_lib::review_pages::chain_standings(project, &found.header.reference)
                        .unwrap_or_default();
                let stands: Vec<String> = chains
                    .iter()
                    .filter_map(|chain| {
                        let found = standings.iter().find(|s| s.chain == chain.id)?;
                        standing(&chain.id.0, chain.anchor.path.as_deref(), found)
                    })
                    .collect();
                // As comments.md has them, but for each one's blame origin: where it stands says it for a reader
                let shown = chains
                    .into_iter()
                    .map(|mut chain| {
                        chain.anchor.origin = None;
                        chain
                    })
                    .collect();
                put!(
                    project,
                    "{}",
                    comments_md::write(&CommentsFile {
                        chains: shown,
                        unread: Vec::new()
                    })
                );
                if !stands.is_empty() {
                    put!(project, "\nWhere they stand:\n{}\n", stands.join("\n"));
                }
            }
        }
    }
    Ok(0)
}

/// Which of a view's files and lines are the review's tasks' (ATM-1129), one line a file: its lines added or changed,
/// and deleted, the whole file where none of its changes could say (a binary file, one only renamed), or another
/// task's.
fn review_lines_text(
    lines: &std::collections::BTreeMap<String, atm_lib::review_pages::ReviewLines>,
) -> String {
    let mut out = vec!["This review's lines (its tasks'):".to_owned()];
    for (path, file) in lines {
        let mut parts = Vec::new();
        if !file.added.is_empty() {
            parts.push(format!("lines {}", spans(&file.added)));
        }
        if !file.deleted.is_empty() {
            parts.push(format!("deleted {}", spans(&file.deleted)));
        }
        let what = match (file.in_review, parts.is_empty()) {
            (false, _) => "another task's".to_owned(),
            (true, true) => "the whole file".to_owned(),
            (true, false) => parts.join("; "),
        };
        out.push(format!("  {path}: {what}"));
    }
    out.join("\n") + "\n"
}

/// Line numbers, in order, written as runs: `1-3, 7`.
fn spans(lines: &[u32]) -> String {
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for &line in lines {
        match runs.last_mut() {
            Some((_, last)) if *last + 1 == line => *last = line,
            _ => runs.push((line, line)),
        }
    }
    runs.iter()
        .map(|(first, last)| {
            if first == last {
                first.to_string()
            } else {
                format!("{first}-{last}")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The line saying where chain `id` (on `path`) stands in its review's latest round: on its lines, moved, outdated
/// (naming the commit that changed its line) or lost, each linked to where it was made; none for the review's or a
/// whole file's, which stand where they were made.
fn standing(
    id: &str,
    path: Option<&str>,
    found: &atm_lib::review_pages::ChainStanding,
) -> Option<String> {
    let place = &found.placement;
    let path = place.path.as_deref().or(path)?;
    let round = found.round;
    let span = |(first, last): (u32, u32)| {
        if first == last {
            format!("line {first}")
        } else {
            format!("lines {first}-{last}")
        }
    };
    let made = place.drifted.map(|o| {
        format!(
            "made on round {}{}",
            o.round,
            o.lines
                .map(|l| format!(", {}", span(l)))
                .unwrap_or_default()
        )
    });
    Some(match (place.placed, made, &place.outdated_by) {
        (Some(lines), None, _) => format!("  {id}: on {path}, {} in round {round}", span(lines)),
        (_, Some(made), Some(by)) => format!(
            "  {id}: outdated in round {round}: commit {} changed its line ({made})",
            by.get(..12).unwrap_or(by)
        ),
        (Some(lines), Some(made), None) => {
            format!(
                "  {id}: its text changed: last on {path}, {} in round {round} ({made})",
                span(lines)
            )
        }
        (None, Some(made), None) => format!("  {id}: not found in round {round} ({made})"),
        (None, None, _) => return None,
    })
}

#[cfg(test)]
mod tests;
