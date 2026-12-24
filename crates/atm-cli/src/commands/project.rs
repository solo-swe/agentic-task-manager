//! `atm project`: the project (status here; config, workflow and logo in `project/settings.rs`). The lists of projects are `atm workspace`'s (ADR-003 §3).

use std::fmt::Write;

use atm_common::{BlockedOn, ProjectKey, ProjectReference, Result, TaskId};
use atm_lib::query::Filters;
use atm_lib::stats::{StatsQuery, project_stats};
use atm_lib::status::{OtherCopy, ProjectStatus, StatusReport, status_report};
use clap::Subcommand;
use serde::Serialize;

use super::{Context, WorkingFolder, print_json};

/// The project commands.
#[derive(Debug, Subcommand)]
pub enum ProjectCommand {
    /// The overview: counts, what is in progress, in review or blocked, the next task, the file's size.
    Status {
        /// Only this sprint's tasks (repeatable)
        #[arg(long)]
        sprint: Vec<String>,
        /// Only the tasks with no sprint
        #[arg(long)]
        backlog: bool,
        /// Only the tasks in this release
        #[arg(long)]
        release: Option<String>,
        /// Only the tasks in this component
        #[arg(long)]
        component: Option<String>,
        /// Also the counts by sprint, type and label
        #[arg(long)]
        all: bool,
    },
    /// Print where this project's task files are.
    Config,
    /// Print the project's workflow, or set it (atm project workflow set TYPE).
    Workflow(settings::WorkflowArgs),
    /// Print, set or unset the project's logo for the dashboard (meta.logo).
    Logo {
        /// set or unset it
        action: Option<String>,
        /// set: the image (SVG, PNG, WebP or ICO), relative to here
        path: Option<String>,
    },
    /// The project's summary, as the dashboard's overview gets it (JSON).
    #[command(hide = true)]
    Summary,
    /// The project's stats, progress and forecast, as the dashboard gets them (JSON, ATM-722).
    #[command(hide = true)]
    Stats {
        /// Only these tasks (IDs or keys, repeatable): a view's slice
        #[arg(long = "task")]
        tasks: Vec<String>,
        /// The period's start, in ms since 1970
        #[arg(long)]
        from: Option<i64>,
        /// The period's end, in ms since 1970
        #[arg(long)]
        to: Option<i64>,
    },
    /// What happened in a window of time, and what is planned in it: sprints, releases, tasks started and done,
    /// reviews, inbox items; oldest first, newest last (the last 30 days by default).
    Timeline {
        /// The window's start: a date (2026-11-01) or a time (ISO 8601); 30 days before its end by default
        #[arg(long)]
        from: Option<String>,
        /// The window's end: a date (its whole day) or a time; now by default
        #[arg(long)]
        to: Option<String>,
        /// Sum the tasks started and done per day or week
        #[arg(long)]
        bucket: Option<String>,
    },
    /// The project's vocabularies: its statuses, types and priorities.
    #[command(subcommand)]
    Vocab(VocabCommand),
    /// The project's key, its tasks' prefix (ATM in ATM-527): print it, or set it.
    #[command(subcommand)]
    Key(KeyCommand),
}

/// The project key commands (ADR-007, T-540).
#[derive(Debug, Subcommand)]
pub enum KeyCommand {
    /// Print the project's key and the earlier ones that still find tasks.
    Show,
    /// Set the project's key (3 to 6 letters and digits): numbers stay, and the old key still finds each task.
    Set {
        /// The new key
        key: String,
    },
}

/// `atm project stats`: the project's stats, progress and forecast, as the dashboard gets them (ATM-722)
fn stats(
    tasks: Vec<String>,
    from: Option<i64>,
    to: Option<i64>,
    folder: &mut WorkingFolder,
) -> Result<()> {
    let query = StatsQuery {
        tasks: (!tasks.is_empty()).then(|| tasks.into_iter().collect()),
        from,
        to,
    };
    let project = folder.project_with_problems()?;
    let now = project.now();
    print_json(&project_stats(project, &query, now)?);
    Ok(())
}

/// `atm project timeline` (docs/timeline-design.md §4, ATM-816): the project's timeline in a window, as the routes give
/// it with `--json`, else a plain list, oldest first, for an agent's or a person's look back.
fn timeline(
    from: Option<&str>,
    to: Option<&str>,
    bucket: Option<&str>,
    ctx: Context,
    folder: &mut WorkingFolder,
) -> Result<()> {
    use atm_lib::timeline::{Bucket, lines, timeline, window_of};
    let project = folder.project()?;
    let now = project.now();
    let window = window_of(from, to, now)?;
    let bucket = bucket
        .filter(|b| !b.trim().is_empty())
        .map(Bucket::parse)
        .transpose()?;
    let shown = timeline(project, window, bucket, now)?;
    if ctx.json {
        print_json(&shown);
        return Ok(());
    }
    let (start, end) = (shown.from, shown.to);
    let listed = lines(&shown);
    if listed.is_empty() {
        say!(
            project,
            "Nothing happened from {start} to {end}, and nothing is planned then."
        );
        return Ok(());
    }
    say!(project, "From {start} to {end}:");
    for (at, what) in listed {
        say!(project, "  {at}  {what}");
    }
    Ok(())
}

fn key(command: KeyCommand, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    match command {
        KeyCommand::Show => {
            let project = folder.project()?;
            let record = project.store().record()?;
            let key = record.key();
            let history: Vec<&str> = record.key_history().collect();
            if ctx.json {
                print_json(&KeyShown {
                    key,
                    history: &history,
                    format: record.format(),
                });
            } else {
                match key {
                    Some(k) => say!(project, "key: {k}"),
                    None => say!(
                        project,
                        "key: none yet (set one with atm project key set <KEY>)"
                    ),
                }
                if !history.is_empty() {
                    say!(
                        project,
                        "earlier, still finding tasks: {}",
                        history.join(", ")
                    );
                }
            }
            Ok(())
        }
        KeyCommand::Set { key } => {
            if ctx.dry_run {
                say!(folder, "[dry-run] would set the project's key to {key}");
                return Ok(());
            }
            let key = ProjectKey::parse(key.trim())?;
            let project = folder.project()?;
            // A project of IDs (T-527) gets task keys now, with this key: the first migration (ADR-007 §6)
            let legacy = !atm_common::keys::keys_format(project.store().record()?);
            let current = project.store().record()?.key().cloned();
            let set = if legacy && current.as_ref() == Some(&key) {
                atm_lib::settings::KeySet {
                    from: None,
                    to: key,
                    history: Vec::new(),
                }
            } else {
                atm_lib::settings::set_project_key(project, &key)?
            };
            let others = atm_lib::check::key_users(project, set.to.as_str());
            let migrated = if legacy {
                super::db::maintenance(project)?.migrate_to_keys()?
            } else {
                None
            };
            if ctx.json {
                print_json(&KeyChange {
                    from: set.from.as_ref(),
                    to: &set.to,
                    history: &set.history,
                    migrated: migrated.as_ref(),
                    also_used_by: others
                        .iter()
                        .map(|(workspace, project)| KeyUser { workspace, project })
                        .collect(),
                });
            } else {
                if let Some(migration) = &migrated {
                    for line in &migration.lines {
                        say!(project, "{line}");
                    }
                } else {
                    match &set.from {
                        Some(from) => say!(
                            project,
                            "The project's key is {} now (was {from}; {from}-<number> still finds each task).",
                            set.to
                        ),
                        None => say!(project, "The project's key is {} now.", set.to),
                    }
                }
                for (workspace, other) in &others {
                    esay!(
                        project,
                        "warning: {other} (workspace {workspace}) uses the key {} too: its keys and this project's \
                         would read the same across the workspace; give one another key",
                        set.to
                    );
                }
            }
            Ok(())
        }
    }
}

/// The vocabulary commands (T-500).
#[derive(Debug, Subcommand)]
pub enum VocabCommand {
    /// Rename a status, a type or a priority: the tasks using it, archived ones too, follow.
    Rename {
        /// Which list: status, type or priority
        #[arg(value_parser = ["status", "type", "priority"])]
        list: String,
        /// The entry's ID
        id: String,
        /// Its new ID (leave out to change only its label)
        new: Option<String>,
        /// Its new label, as the dashboard shows it
        #[arg(long)]
        label: Option<String>,
    },
}

fn vocab(command: VocabCommand, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    use atm_lib::settings::{TermId, VocabList, rename_term};
    let VocabCommand::Rename {
        list,
        id,
        new,
        label,
    } = command;
    let which = match list.as_str() {
        "status" => VocabList::Status,
        "type" => VocabList::Type,
        _ => VocabList::Priority,
    };
    if ctx.dry_run {
        say!(
            folder,
            "[dry-run] would rename the {list} {id}{}{}",
            new.as_deref()
                .map(|n| format!(" to {n}"))
                .unwrap_or_default(),
            label
                .as_deref()
                .map(|l| format!(" (label {l})"))
                .unwrap_or_default()
        );
        return Ok(());
    }
    let new = new.as_deref().map(str::trim);
    if new == Some("") {
        return Err(atm_common::Error::Invalid("the new ID is empty".into()));
    }
    let project = folder.project()?;
    let new = new.map(|n| TermId::parse(which, n)).transpose()?;
    // An entry to find: one that can't be an ID of the list is none of it, said with those there are
    let from = TermId::parse(which, &id).or_else(|_| {
        let vocab = project.store().vocabulary()?;
        let ids: Vec<String> = match which {
            VocabList::Status => vocab.statuses.iter().map(|s| s.id.to_string()).collect(),
            VocabList::Type => vocab.types.iter().map(|t| t.id.to_string()).collect(),
            VocabList::Priority => vocab.priorities.iter().map(|p| p.id.to_string()).collect(),
        };
        Err(atm_common::Error::Invalid(format!(
            "no {} {id}; the {}: {}",
            which.task_field(),
            which.meta_key(),
            ids.join(", ")
        )))
    })?;
    let renamed = rename_term(project, &from, new.as_ref(), label.as_deref())?;
    if ctx.json {
        print_json(&TermRename {
            list: &list,
            from: &renamed.from,
            to: &renamed.to,
            label: &renamed.label,
            tasks: renamed.tasks,
            archived: renamed.archived,
        });
        return Ok(());
    }
    let n = renamed.tasks + renamed.archived;
    let archived = if renamed.archived > 0 {
        format!(" ({} archived)", renamed.archived)
    } else {
        String::new()
    };
    let what = if renamed.from == renamed.to {
        format!("Relabeled the {list} {} “{}”", renamed.from, renamed.label)
    } else {
        format!(
            "Renamed the {list} {} to {} (“{}”)",
            renamed.from, renamed.to, renamed.label
        )
    };
    let (tasks, use_) = if n == 1 {
        ("task", "uses")
    } else {
        ("tasks", "use")
    };
    say!(project, "{what}: {n} {tasks}{archived} {use_} it.");
    Ok(())
}

/// The status's inbox lines, for the person (ATM-760, ATM-810): the open items and the questions waiting on you here,
/// then each other project whose inbox asks about what this one left there; none when there is nothing
fn inbox_lines(
    open: usize,
    questions: usize,
    asked_elsewhere: &[(ProjectReference, usize)],
) -> Vec<String> {
    let mut lines = Vec::new();
    if open > 0 || questions > 0 {
        let waiting = match questions {
            0 => String::new(),
            1 => ", 1 question waiting on you".into(),
            n => format!(", {n} questions waiting on you"),
        };
        lines.push(format!("Inbox: {open} open{waiting} (/atm-triage-inbox)"));
    }
    for (other, count) in asked_elsewhere {
        lines.push(format!(
            "{other}'s inbox has {count} question{} about what you left there (atm inbox list --project {other} --mine)",
            if *count == 1 { "" } else { "s" }
        ));
    }
    lines
}

/// Run a project command in `folder`.
///
/// # Errors
/// An unknown sprint or release in the scope; task data that can't be read.
pub fn run(command: ProjectCommand, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    match command {
        ProjectCommand::Status {
            sprint,
            backlog,
            release,
            component,
            all,
        } => {
            let filters = Filters {
                sprint,
                backlog,
                release: release.into_iter().collect(),
                component: component.into_iter().collect(),
                ..Filters::default()
            };
            let project = folder.project()?;
            let status = status_report(project, &filters)?;
            // Another registered project with this project's key (ADR-007 §8)
            let shared = atm_lib::check::shared_key_warning(
                project,
                project.store().record()?.key().map(ProjectKey::as_str),
            );
            // When the work may be done, by the agents' pace (ATM-722): atm's forecast, the dashboard's too
            let now = project.now();
            let forecast = project_stats(project, &StatsQuery::default(), now)?.forecast;
            // The inbox's open items (ATM-760, docs/inbox-design.md §5): a line for the person; never the loop's
            let inbox_open = atm_lib::inbox::open_count(project)?;
            // Questions waiting on the requester (ATM-810, docs/inbox-replies-design.md §4): this project's own, and
            // other registered projects' about what this one left there
            let questions = atm_lib::inbox::questions_waiting(project)?;
            let asked_elsewhere = atm_lib::inbox::asked_elsewhere(project).unwrap_or_default();
            // The open reviews no one listens to (ATM-1157); reviews that can't be read name none
            let unlistened = atm_lib::review_listen::unlistened(project)
                .map(|found| atm_lib::review_listen::references(&found))
                .unwrap_or_default();
            if ctx.json {
                let output = StatusOutput {
                    report: &status.report,
                    key_warning: shared.as_deref(),
                    forecast: &forecast,
                    inbox_open,
                    inbox_questions: questions,
                    inbox_asked_elsewhere: asked_elsewhere
                        .iter()
                        .map(|(project, questions)| QuestionsElsewhere {
                            project: project.as_str(),
                            questions: *questions,
                        })
                        .collect(),
                    unlistened_reviews: &unlistened,
                };
                print_json(&output);
                return Ok(());
            }
            // The lines for people name tasks by their keys in the project as it is now (ATM-991)
            let labels: &atm_lib::Project = project;
            let sprints = atm_common::vocabulary::Vocabulary::of_record(project.store().record()?)
                .map(|v| {
                    v.sprints
                        .iter()
                        .map(|s| (s.id().to_string(), s.state().name().to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let with = StatusText {
                labels,
                sprints,
                all,
            };
            for line in status_lines(&status, &with) {
                say!(labels, "{line}");
            }
            if let Some(line) = forecast_line(&forecast.forecast) {
                say!(labels, "{line}");
            }
            for line in inbox_lines(inbox_open, questions, &asked_elsewhere) {
                say!(labels, "{line}");
            }
            if let Some(line) = glance::unlistened_line(&unlistened) {
                say!(labels, "{line}");
            }
            if let Some(warning) = shared {
                say!(labels, "{} {warning}", crate::output::warning_prefix());
            }
            Ok(())
        }
        ProjectCommand::Config => settings::config(ctx, folder),
        ProjectCommand::Workflow(args) => settings::workflow(args, ctx, folder),
        ProjectCommand::Logo { action, path } => {
            settings::logo(action.as_deref(), path.as_deref(), ctx, folder)
        }
        ProjectCommand::Summary => {
            let summary = atm_lib::summary::project_summary(folder.project()?)?;
            print_json(&summary);
            Ok(())
        }
        ProjectCommand::Stats { tasks, from, to } => stats(tasks, from, to, folder),
        ProjectCommand::Timeline { from, to, bucket } => timeline(
            from.as_deref(),
            to.as_deref(),
            bucket.as_deref(),
            ctx,
            folder,
        ),
        ProjectCommand::Vocab(command) => vocab(command, ctx, folder),
        ProjectCommand::Key(command) => key(command, ctx, folder),
    }
}

mod glance;
mod settings;
pub use glance::glance;
/// `atm project key show --json`: the key, the earlier ones that still find tasks, the task file's format.
#[derive(Serialize)]
struct KeyShown<'a, K, F> {
    key: K,
    history: &'a [&'a str],
    format: F,
}

/// `atm project key set --json`: the key before and now, the earlier ones, the keys migration it ran, and the
/// projects that use the key too.
#[derive(Serialize)]
struct KeyChange<'a> {
    from: Option<&'a atm_common::ProjectKey>,
    to: &'a atm_common::ProjectKey,
    history: &'a [String],
    migrated: Option<&'a atm_lib::maintenance::KeysMigration>,
    also_used_by: Vec<KeyUser<'a>>,
}

/// A project of another workspace's that uses the key too.
#[derive(Serialize)]
struct KeyUser<'a> {
    workspace: &'a atm_common::WorkspaceId,
    project: &'a str,
}

/// `atm project vocab rename --json`: the entry renamed in its list, and how many tasks follow it.
#[derive(Serialize)]
struct TermRename<'a, N> {
    list: &'a str,
    from: &'a atm_lib::settings::TermId,
    to: &'a atm_lib::settings::TermId,
    label: &'a str,
    tasks: usize,
    archived: N,
}

#[cfg(test)]
mod tests;

/// Minutes in words: `45 m`, `2 h 10 m`, `3 h`.
fn minutes_text(minutes: f64) -> String {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // reason: minutes of work, small and positive
    let total = minutes.max(0.0).round() as u64;
    match (total / 60, total % 60) {
        (0, m) => format!("{m} m"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} m"),
    }
}

/// `atm project status`'s forecast line (ATM-722): when the sprint the loop works on next may be done, at the agents'
/// pace; none without a pace or anything left to estimate.
fn forecast_line(forecast: &atm_lib::stats::Forecast) -> Option<String> {
    let pace = forecast.pace?;
    let (next, ([likely, low, high], _)) =
        forecast.rows.iter().find_map(|r| Some((r, r.estimate?)))?;
    let name = next
        .sprint
        .as_ref()
        .map_or_else(|| "the backlog".to_string(), |s| format!("the sprint {s}"));
    Some(format!(
        "Forecast: {name} done in about {} of agent work ({} to {}), at {} a task (the last {}).",
        minutes_text(likely),
        minutes_text(low),
        minutes_text(high),
        minutes_text(pace.likely),
        pace.based_on
    ))
}

/// Text as the report has always printed it: none is `None`.
fn or_none(text: Option<&str>) -> &str {
    text.unwrap_or("None")
}

/// ` [in another worktree, <branch>]` for an item waiting in another worktree.
fn elsewhere(copy: Option<&OtherCopy>) -> String {
    match copy {
        None => String::new(),
        Some(copy) => format!(
            " [in another worktree, {}]",
            copy.branch
                .as_ref()
                .map_or("detached", atm_common::BranchName::as_str)
        ),
    }
}

/// `what <text>` when there is text, else nothing.
fn worded(what: &str, text: Option<&str>) -> String {
    text.filter(|t| !t.is_empty())
        .map(|t| format!("{what} {t}"))
        .unwrap_or_default()
}

/// What `atm project status --json` prints: the report, and what the CLI adds to it.
#[derive(Serialize)]
struct StatusOutput<'a> {
    #[serde(flatten)]
    report: &'a ProjectStatus,
    /// Another registered project with this project's key (ADR-007 §8).
    #[serde(skip_serializing_if = "Option::is_none")]
    key_warning: Option<&'a str>,
    forecast: &'a atm_lib::stats::StatsForecast,
    inbox_open: usize,
    inbox_questions: usize,
    inbox_asked_elsewhere: Vec<QuestionsElsewhere<'a>>,
    /// The open reviews no one listens to (ATM-1157), by number.
    unlistened_reviews: &'a [atm_common::review::ReviewRef],
}

/// Another registered project's questions about what this one left there (ATM-810).
#[derive(Serialize)]
struct QuestionsElsewhere<'a> {
    project: &'a str,
    questions: usize,
}

/// What the report's text needs besides the report: the task labels, and the project's sprints in order with their
/// states (for `--all`'s breakdown by sprint).
pub struct StatusText<'a> {
    /// The project whose labels the task UUIDs are shown by.
    pub labels: &'a atm_lib::Project,
    /// The project's sprints, in order: their names and states.
    pub sprints: Vec<(String, String)>,
    /// `--all`: the counts by sprint, type and label too.
    pub all: bool,
}

/// The report as text, line by line (docs/cli-output-design.md §4): the active sprint, what is worked on, what
/// waits, what's next, then the counts in short; the breakdowns with `--all`.
#[must_use]
pub fn status_lines(status: &StatusReport, with: &StatusText) -> Vec<String> {
    use crate::output::{DIM, HEADING, paint, warning_prefix};
    let r = &status.report;
    let label = |text: Option<&str>| with.labels.labeled(or_none(text));
    let mut lines = Vec::new();
    if let Some(sprint) = &r.sprint {
        let mut details = vec![
            or_none(sprint.id.as_ref().map(atm_common::SprintId::as_str)).to_string(),
            "active".into(),
        ];
        let release = sprint.release.as_ref().map(ToString::to_string);
        for (key, value) in [("release", &release), ("due", &sprint.due)] {
            if let Some(value) = value {
                details.push(format!("{key} {value}"));
            }
        }
        details.push(format!("{} of {} done", sprint.done, sprint.tasks));
        lines.push(paint(HEADING, &details.join(" · ")));
        if let Some(goal) = &sprint.goal {
            lines.extend(crate::output::wrap(
                &format!("  {goal}"),
                crate::output::width(),
            ));
        }
        if !sprint.review_pending.is_empty() {
            let ids: Vec<String> = sprint
                .review_pending
                .iter()
                .map(|id| label(id.as_ref().map(TaskId::as_str)))
                .collect();
            lines.push(format!(
                "  waiting for the sprint review: {} (/atm-close-sprint)",
                ids.join(", ")
            ));
        }
    } else if status.has_sprints {
        lines.push("sprint: none active (plan one with /atm-plan-sprint)".into());
    }
    let stranded = &r.open_in_closed_sprints;
    if !stranded.is_empty() {
        let n = stranded.len();
        let each: Vec<String> = stranded
            .iter()
            .map(|t| {
                format!(
                    "{} ({})",
                    label(t.id.as_ref().map(TaskId::as_str)),
                    t.sprint
                )
            })
            .collect();
        lines.push(format!(
            "{} {n} open task{} in closed sprints, which the loop won't take: {} (atm sprint move <id> --to backlog or --to active)",
            warning_prefix(),
            if n == 1 { "" } else { "s" },
            each.join(", ")
        ));
    }
    lines.extend(task_sections(r, &label));
    lines.extend(crate::output::section(
        "Next",
        vec![match &r.next {
            Some(next) => format!(
                "  {}  {}",
                label(next.id.as_ref().map(TaskId::as_str)),
                next.name
            )
            .trim_end()
            .to_string(),
            None => format!("  none: {}", or_none(r.next_reason.as_deref())),
        }],
        None,
    ));
    lines.push(String::new());
    lines.extend(totals(r, &label));
    if with.all {
        lines.extend(breakdowns(r, status.has_sprints, &with.sprints));
    } else if !r.by_type.0.is_empty() {
        lines.push(paint(
            DIM,
            "`atm project status --all` adds the counts by sprint, type and label",
        ));
    }
    // Without a sprint line the report starts with a section, and no blank line before it
    if lines.first().is_some_and(String::is_empty) {
        lines.remove(0);
    }
    lines
}

/// What is worked on and what waits: a section each, a line per task, the name cut on a terminal.
fn task_sections(r: &ProjectStatus, label: &dyn Fn(Option<&str>) -> String) -> Vec<String> {
    use crate::output::{Cell, DIM, Table};
    // Each section: its title, and each task's ID, name and what follows them
    type Row<'r> = (Option<&'r str>, &'r str, String);
    let sections: [(&str, Vec<Row>); 4] = [
        (
            "In progress",
            r.in_progress
                .iter()
                .map(|i| {
                    (
                        i.id.as_ref().map(TaskId::as_str),
                        i.name.as_str(),
                        i.by.as_ref()
                            .map_or_else(|| "None".to_owned(), ToString::to_string),
                    )
                })
                .collect(),
        ),
        (
            "In review",
            r.in_review
                .iter()
                .map(|i| {
                    let since = i.since.map(|at| at.to_string());
                    let since =
                        worded("since", since.as_deref()) + &elsewhere(i.elsewhere.as_ref());
                    (
                        i.id.as_ref().map(TaskId::as_str),
                        i.name.as_str(),
                        since.trim().to_string(),
                    )
                })
                .collect(),
        ),
        (
            "Blocked",
            r.blocked
                .iter()
                .map(|i| {
                    let on = worded("on", i.waiting_on.map(BlockedOn::name))
                        + &elsewhere(i.elsewhere.as_ref());
                    (
                        i.id.as_ref().map(TaskId::as_str),
                        i.name.as_str(),
                        on.trim().to_string(),
                    )
                })
                .collect(),
        ),
        (
            "Waiting on dependencies",
            r.waiting_on_dependencies
                .iter()
                .map(|i| {
                    (
                        i.id.as_ref().map(TaskId::as_str),
                        i.name.as_str(),
                        format!("on {}", super::joined(&i.on, ", ")),
                    )
                })
                .collect(),
        ),
    ];
    let mut lines = Vec::new();
    for (title, items) in sections {
        let mut table = Table::new().indent(2).cut(1);
        for (id, name, extra) in &items {
            table.row(vec![
                Cell::new(label(*id)),
                Cell::new(name.to_string()),
                Cell::styled(label(Some(extra)), DIM),
            ]);
        }
        lines.extend(crate::output::section(
            title,
            table.lines(),
            Some(items.len()),
        ));
    }
    lines
}

/// The project in short: its tasks by status, the file's size, the archive, and the archive's hint.
fn totals(r: &ProjectStatus, label: &dyn Fn(Option<&str>) -> String) -> Vec<String> {
    use crate::output::{DIM, paint};
    let n = r.tasks;
    let by_status: Vec<String> = r
        .by_status
        .0
        .iter()
        .map(|(status, count)| format!("{status} {count}"))
        .collect();
    let mut lines = vec![format!(
        "{n} task{}: {}",
        if n == 1 { "" } else { "s" },
        by_status.join(" · ")
    )];
    let largest: Vec<String> = r
        .largest_tasks
        .iter()
        .map(|i| {
            let kb = i.bytes.kilobytes();
            format!(
                "{} {} KB",
                label(i.id.as_ref().map(TaskId::as_str)),
                if kb == 0 { 1 } else { kb }
            )
        })
        .collect();
    let mut file = format!("file: {} KB", r.file_bytes.kilobytes());
    if !largest.is_empty() {
        let _ = write!(file, " (largest {})", largest.join(", "));
    }
    if r.archived > 0 {
        let _ = write!(
            file,
            " · archive: {} tasks, {} KB",
            r.archived,
            r.archive_bytes.kilobytes()
        );
    }
    lines.push(paint(DIM, &file));
    if let Some(suggest) = &r.suggest {
        lines.push(suggest.archive.text.clone());
    }
    lines
}

/// `--all`: the counts by sprint (in the project's order, the open ones marked), by type and by label (largest
/// first).
fn breakdowns(r: &ProjectStatus, has_sprints: bool, sprints: &[(String, String)]) -> Vec<String> {
    use crate::output::{Cell, DIM, Table};
    let mut lines = Vec::new();
    if has_sprints {
        let by_sprint = &r.by_sprint.0;
        let mut ordered: Vec<(String, usize, String)> = sprints
            .iter()
            .filter_map(|(name, state)| {
                by_sprint.iter().find(|(s, _)| s == name).map(|(_, n)| {
                    let open = if state == "closed" { "" } else { state };
                    (name.clone(), *n, open.to_string())
                })
            })
            .collect();
        // What isn't one of the sprints (the backlog) comes last
        ordered.extend(
            by_sprint
                .iter()
                .filter(|(s, _)| !sprints.iter().any(|(name, _)| name == s))
                .map(|(s, n)| (s.clone(), *n, String::new())),
        );
        let mut table = Table::new().indent(2).right(1);
        for (name, n, state) in ordered {
            table.row(vec![
                Cell::new(name),
                Cell::new(n.to_string()),
                Cell::styled(state, DIM),
            ]);
        }
        lines.extend(crate::output::section("By sprint", table.lines(), None));
    }
    for (title, tally) in [("By type", &r.by_type), ("By label", &r.by_label)] {
        let mut each = tally.0.clone();
        each.sort_by_key(|a| std::cmp::Reverse(a.1));
        let mut table = Table::new().indent(2).right(1);
        for (name, n) in each {
            table.row(vec![Cell::new(name), Cell::new(n.to_string())]);
        }
        lines.extend(crate::output::section(title, table.lines(), None));
    }
    lines
}
