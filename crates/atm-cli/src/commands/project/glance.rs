//! `atm status` (ATM-1145): where the project stands, short. atm-lib's glance, as text or `--json`.

use atm_common::review::{Actor, ReviewRef};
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

/// A task's lines: its ID (shown by its key) and name, then under them its labeled details, `label: value` each.
fn row(id: Option<&TaskId>, name: &str, details: &[(&str, String)]) -> Vec<String> {
    let id = id.map_or("None", TaskId::as_str);
    let details: Vec<String> = details
        .iter()
        .map(|(label, value)| format!("{label}: {value}"))
        .collect();
    vec![
        format!("  {id}  {name}").trim_end().to_string(),
        format!("    {}", details.join(" · ")),
    ]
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

/// `2 open reviews have no one listening: CR-415, CR-413` (ATM-1157), with the command that takes one; none without
/// any.
#[must_use]
pub fn unlistened_line(reviews: &[ReviewRef]) -> Option<String> {
    let listed = reviews
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    match reviews.len() {
        0 => None,
        1 => Some(format!(
            "1 open review has no one listening: {listed} (atm review adopt {listed})"
        )),
        n => Some(format!(
            "{n} open reviews have no one listening: {listed} (atm review adopt <review>, or --orphaned)"
        )),
    }
}

/// A section: its title with how many tasks are in it, then their lines, or `none`.
fn section(title: &str, count: usize, rows: Vec<String>) -> Vec<String> {
    let rows = if rows.is_empty() {
        vec!["  none".to_string()]
    } else {
        rows
    };
    crate::output::section(title, rows, Some(count))
}

/// The glance as text, line by line, each fact after its label: the active sprint (or none) with its goal, progress
/// and tasks by where they stand, the project's progress, then what is in progress, in review and blocked, each task
/// with its labeled details, `none` when empty.
#[must_use]
pub fn glance_lines(at: &Glance) -> Vec<String> {
    use crate::output::{HEADING, paint};
    let mut lines = Vec::new();
    match &at.sprint {
        Some(sprint) => {
            let due = sprint
                .due
                .as_ref()
                .map(|due| format!(" (due {due})"))
                .unwrap_or_default();
            lines.push(paint(
                HEADING,
                &format!("Active sprint: {}{due}", sprint.id),
            ));
            if let Some(goal) = &sprint.goal {
                lines.extend(crate::output::wrap(
                    &format!("  Goal: {goal}"),
                    crate::output::width(),
                ));
            }
            lines.push(format!("  Progress: {}", done(&sprint.progress)));
            lines.push(format!(
                "  Tasks: {} to do · {} in progress · {} in review · {} blocked",
                sprint.todo, sprint.in_progress, sprint.in_review, sprint.blocked
            ));
        }
        None => lines.push(paint(HEADING, "Active sprint: none")),
    }
    lines.push(paint(
        HEADING,
        &format!("Project progress: {}", done(&at.project)),
    ));
    lines.extend(section(
        "In progress",
        at.in_progress.len(),
        at.in_progress
            .iter()
            .flat_map(|w| {
                let by =
                    w.by.as_ref()
                        .map_or_else(|| "None".into(), ToString::to_string);
                row(w.id.as_ref(), &w.name, &[("by", by)])
            })
            .collect(),
    ));
    lines.extend(section(
        "In review",
        at.in_review.len(),
        at.in_review
            .iter()
            .flat_map(|r| {
                let review = r
                    .review
                    .as_ref()
                    .map_or_else(|| "none".into(), ToString::to_string);
                let on =
                    waits_on(&r.reviewers, r.author.as_ref()) + &elsewhere(r.elsewhere.as_ref());
                row(
                    r.id.as_ref(),
                    &r.name,
                    &[("review", review), ("waiting on", on)],
                )
            })
            .collect(),
    ));
    lines.extend(section(
        "Blocked",
        at.blocked.len(),
        at.blocked
            .iter()
            .flat_map(|b| {
                let on = b.waiting_on.map_or("None", BlockedOn::name).to_string()
                    + &elsewhere(b.elsewhere.as_ref());
                let mut details = vec![("on", on)];
                if let Some(question) = &b.question {
                    details.push(("asks", question.clone()));
                }
                row(b.id.as_ref(), &b.name, &details)
            })
            .collect(),
    ));
    if let Some(line) = unlistened_line(&at.unlistened) {
        lines.push(String::new());
        lines.push(line);
    }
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
