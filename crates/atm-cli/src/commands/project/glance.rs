//! `atm status` (ATM-1145): where the project stands, short. atm-lib's glance, as text or `--json`.

use atm_common::review::Actor;
use atm_common::{BlockedOn, Result, TaskId};
use atm_lib::status::{Glance, Progress, glance as glance_of};

use super::{Context, WorkingFolder, elsewhere, print_json};

/// `x of y done`, and the skipped when there are any.
fn done(progress: &Progress) -> String {
    let skipped = match progress.skipped {
        0 => String::new(),
        n => format!(" ({n} skipped)"),
    };
    format!("{} of {} done{skipped}", progress.done, progress.tasks)
}

/// A task's line: its ID (shown by its key), its name, and what follows them.
fn row(id: Option<&TaskId>, name: &str, after: &str) -> String {
    let id = id.map_or("None", TaskId::as_str);
    format!("  {id}  {name}  {after}").trim_end().to_string()
}

/// Whom a review waits on: its reviewers, or anyone but its author.
fn waits_on(reviewers: &[Actor], author: Option<&Actor>) -> String {
    match (reviewers, author) {
        ([], Some(author)) => format!("anyone but {author}"),
        ([], None) => "anyone".into(),
        (named, _) => named
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", "),
    }
}

/// A section: its title, then its lines, or `none`.
fn section(title: &str, rows: Vec<String>) -> Vec<String> {
    let rows = if rows.is_empty() {
        vec!["  none".to_string()]
    } else {
        rows
    };
    crate::output::section(title, rows, None)
}

/// The glance as text, line by line: the active sprint (or none), the project's progress, then what is in progress,
/// in review and blocked, each `none` when empty.
#[must_use]
pub fn glance_lines(at: &Glance) -> Vec<String> {
    use crate::output::{HEADING, paint};
    let mut lines = Vec::new();
    match &at.sprint {
        Some(sprint) => {
            let mut head = vec![sprint.id.to_string()];
            if let Some(due) = &sprint.due {
                head.push(format!("due {due}"));
            }
            head.push(done(&sprint.progress));
            lines.push(paint(HEADING, &head.join(" · ")));
            if let Some(goal) = &sprint.goal {
                lines.extend(crate::output::wrap(
                    &format!("  {goal}"),
                    crate::output::width(),
                ));
            }
            lines.push(format!(
                "  to do {} · in progress {} · in review {} · blocked {}",
                sprint.todo, sprint.in_progress, sprint.in_review, sprint.blocked
            ));
        }
        None => lines.push("Sprint: none active".into()),
    }
    lines.push(format!("Project: {}", done(&at.project)));
    lines.extend(section(
        "In progress",
        at.in_progress
            .iter()
            .map(|w| {
                let by =
                    w.by.as_ref()
                        .map_or_else(|| "None".into(), ToString::to_string);
                row(w.id.as_ref(), &w.name, &by)
            })
            .collect(),
    ));
    lines.extend(section(
        "In review",
        at.in_review
            .iter()
            .map(|r| {
                let review = r
                    .review
                    .as_ref()
                    .map_or_else(|| "no review".into(), ToString::to_string);
                let on = waits_on(&r.reviewers, r.author.as_ref());
                let after = format!(
                    "{review}, waiting on {on}{}",
                    elsewhere(r.elsewhere.as_ref())
                );
                row(r.id.as_ref(), &r.name, &after)
            })
            .collect(),
    ));
    lines.extend(section(
        "Blocked",
        at.blocked
            .iter()
            .map(|b| {
                let on = b.waiting_on.map_or("None", BlockedOn::name);
                let question = b
                    .question
                    .as_deref()
                    .map(|q| format!(": {q}"))
                    .unwrap_or_default();
                let after = format!("on {on}{question}{}", elsewhere(b.elsewhere.as_ref()));
                row(b.id.as_ref(), &b.name, &after)
            })
            .collect(),
    ));
    lines
}

/// `atm status`: the glance of the project here.
///
/// # Errors
/// Task data or reviews that can't be read.
pub fn glance(ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    let project = folder.project()?;
    let at = glance_of(project)?;
    if ctx.json {
        print_json(&at);
        return Ok(());
    }
    for line in glance_lines(&at) {
        say!(project, "{line}");
    }
    Ok(())
}

#[cfg(test)]
mod tests;
