//! `atm sprint`: sprints: list, add, edit, rename, start, close, delete,
//! move, backlog, and how they print.

use std::fmt::Write;

use atm_common::{FieldChange, Kind, ReleaseId, Result, SprintId, SprintState, TaskId};
use atm_lib::Project;
use atm_lib::sprints::{
    CARRY_TO_WORDS, MOVE_TO_WORDS, MOVE_WORDS, SprintClosure, SprintDeletion, SprintDetails,
    SprintEdit, SprintOverview, add_sprint, backlog_tasks, close_sprint, delete_sprint,
    edit_sprint, list_sprints, move_tasks, rename_sprint, sprint_destination, sprint_name,
    start_sprint,
};
use clap::Subcommand;
use serde::Serialize;

use super::task::{TaskRow, list_lines};
use super::{Context, WorkingFolder, date_change, print_json};

const NONE_ACTIVE: &str = "No sprint is active now: start the next one (atm sprint start <name>), or plan one with /atm-plan-sprint.";

/// The sprint commands.
#[derive(Debug, Subcommand)]
pub enum SprintCommand {
    /// List the sprints with their task counts, and the backlog's size.
    List {
        /// List closed sprints too
        #[arg(long)]
        all: bool,
    },
    /// Add a sprint (planned).
    Add {
        /// The sprint's name (generated when left out)
        name: Option<String>,
        /// What the sprint is for
        #[arg(long)]
        goal: Option<String>,
        /// The release it delivers to
        #[arg(long)]
        release: Option<String>,
        /// The planned end, YYYY-MM-DD
        #[arg(long, value_name = "DATE")]
        due: Option<String>,
        /// Put it after this sprint (default: last)
        #[arg(long, value_name = "NAME")]
        after: Option<String>,
        /// Who you are (default: ATM_AGENT, else this session)
        #[arg(long)]
        agent: Option<String>,
    },
    /// Change a sprint's goal, release or due date.
    Edit {
        /// The sprint's name
        name: String,
        /// What the sprint is for (empty: remove it)
        #[arg(long)]
        goal: Option<String>,
        /// The release it delivers to (empty: remove it)
        #[arg(long)]
        release: Option<String>,
        /// The planned end, YYYY-MM-DD (empty: remove it)
        #[arg(long, value_name = "DATE")]
        due: Option<String>,
        /// Who you are (default: ATM_AGENT, else this session)
        #[arg(long)]
        agent: Option<String>,
    },
    /// Rename a sprint, in any state: its tasks, archived ones too, and the reports naming it follow.
    Rename {
        /// The sprint's name
        name: String,
        /// Its new name
        new: String,
        /// Who you are (default: ATM_AGENT, else this session)
        #[arg(long)]
        agent: Option<String>,
    },
    /// Make a planned sprint the active one.
    Start {
        /// The sprint's name
        name: String,
        /// Who you are (default: ATM_AGENT, else this session)
        #[arg(long)]
        agent: Option<String>,
    },
    /// Close a sprint: record its report and move its unfinished tasks on.
    Close {
        /// The sprint's name
        name: String,
        /// Where unfinished tasks go: a sprint's name, new, or backlog
        #[arg(long, value_name = "WHERE")]
        carry_to: Option<String>,
        /// With --carry-to new: the new sprint's name (default: generated)
        #[arg(long = "name", value_name = "NAME")]
        new_name: Option<String>,
        /// Its batch tasks were reviewed with the user (the sprint review)
        #[arg(long)]
        reviewed: bool,
        /// Who you are (default: ATM_AGENT, else this session)
        #[arg(long)]
        agent: Option<String>,
    },
    /// Delete a sprint created by mistake.
    Delete {
        /// The sprint's name
        name: String,
        /// Where its tasks go: a sprint's name or backlog (default)
        #[arg(long, value_name = "WHERE")]
        move_to: Option<String>,
        /// Also a sprint tasks finished in or moved on from
        #[arg(long)]
        force: bool,
        /// Who you are (default: ATM_AGENT, else this session)
        #[arg(long)]
        agent: Option<String>,
    },
    /// Move tasks into a sprint, the next sprint, the active one, or the backlog.
    Move {
        /// Task IDs
        #[arg(required = true, value_name = "IDS")]
        ids: Vec<String>,
        /// A sprint's name, next, active, or backlog
        #[arg(long, value_name = "WHERE")]
        to: Option<String>,
        /// Who you are (default: ATM_AGENT, else this session)
        #[arg(long)]
        agent: Option<String>,
    },
    /// The tasks with no sprint (not finished ones, unless --all).
    Backlog {
        /// Also the finished tasks with no sprint
        #[arg(long)]
        all: bool,
    },
}

/// What `--goal`, `--release` and `--due` ask of a sprint (an empty one removes its field).
///
/// # Errors
/// A release that isn't a release's ID, a due date that isn't a date.
fn sprint_edit(
    goal: Option<String>,
    release: Option<&str>,
    due: Option<&str>,
) -> Result<SprintEdit> {
    Ok(SprintEdit {
        goal: FieldChange::of_text(goal),
        release: FieldChange::of_option(release, ReleaseId::parse)?,
        due: date_change("due", due)?,
    })
}

/// With `--dry-run`, say what would be done; whether it was a dry run ([`Context::dry`]).
fn dry(ctx: Context, what: &str) -> bool {
    ctx.dry(what)
}

fn plural(n: u64) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// The sprints as a table (docs/cli-output-design.md §4): name, state, release, due, tasks, the counts by kind (done
/// first); an open sprint's goal under it; the backlog last.
fn sprint_lines(sprints: &[SprintOverview], backlog: u64) -> Vec<String> {
    use crate::output::{Cell, DIM, Table, kind_style};
    let mut table = Table::new().right(4);
    for listed in sprints {
        let s = listed.sprint.sprint();
        let state_kind = match s.state() {
            SprintState::Active => Some(Kind::Active),
            SprintState::Closed => Some(Kind::Skipped),
            SprintState::Planned => None,
        };
        let text = |value: Option<&str>, prefix: &str| {
            value
                .filter(|v| !v.is_empty())
                .map_or_else(String::new, |v| format!("{prefix}{v}"))
        };
        // Done first, then the kinds in their order
        let mut counts: Vec<(Kind, usize)> = listed.by_kind.present().collect();
        counts.sort_by_key(|(kind, _)| *kind != Kind::Done);
        let mut each: Vec<String> = counts
            .iter()
            .map(|(kind, n)| format!("{} {n}", kind.as_str()))
            .collect();
        if listed.review_pending > 0 {
            each.push(format!(
                "{} waiting for the sprint review",
                listed.review_pending
            ));
        }
        let tasks = listed.tasks as u64;
        table.row(vec![
            // The active sprint stands out
            Cell::styled(
                s.id().to_string(),
                if state_kind == Some(Kind::Active) {
                    crate::output::HEADING
                } else {
                    anstyle::Style::new()
                },
            ),
            Cell::styled(s.state().name(), kind_style(state_kind)),
            Cell::new(text(s.release().map(atm_common::ReleaseId::as_str), "")),
            Cell::new(text(s.due().map(atm_common::Date::as_str), "due ")),
            Cell::new(format!("{tasks} task{}", plural(tasks))),
            Cell::new(each.join(" · ")),
        ]);
    }
    table.row(vec![
        Cell::new("backlog"),
        Cell::new(""),
        Cell::new(""),
        Cell::new(""),
        Cell::new(format!("{backlog} task{}", plural(backlog))),
        Cell::styled("(atm sprint backlog)", DIM),
    ]);
    let mut lines = Vec::new();
    for (n, line) in table.lines().into_iter().enumerate() {
        lines.push(line);
        if let Some(listed) = sprints.get(n)
            && listed.sprint.sprint().state() != SprintState::Closed
            && let Some(goal) = listed.sprint.sprint().goal().filter(|g| !g.is_empty())
        {
            lines.extend(crate::output::wrap(
                &format!("  {goal}"),
                crate::output::width(),
            ));
        }
    }
    lines
}

fn show_close(project: &Project, result: &SprintClosure, ctx: Context) {
    if ctx.json {
        print_json(&SprintClosing {
            sprint: SprintDetails::of(result.sprint.clone()),
            created: result.created.clone().map(SprintDetails::of),
        });
        return;
    }
    let (done, carried, added) = (
        &result.report.done,
        &result.report.carried,
        &result.report.added,
    );
    let mut line = format!(
        "Closed the sprint “{}”: {} done",
        result.sprint.id(),
        done.len()
    );
    if !carried.is_empty() {
        let new = if result.created.is_some() {
            " (new, planned)"
        } else {
            ""
        };
        let place = result
            .target
            .as_ref()
            .map_or_else(|| "the backlog".to_string(), |t| format!("“{t}”{new}"));
        let _ = write!(
            line,
            ", {} carried to {place} ({})",
            carried.len(),
            carried.join(", ")
        );
    }
    if !added.is_empty() {
        let _ = write!(line, ", {} added mid-sprint", added.len());
    }
    say!(project, "{line}.");
    if result.was_active {
        say!(project, "{NONE_ACTIVE}");
    }
}

/// The name given for a new sprint (`--name`, `add`'s argument), parsed; none when blank (atm makes one up).
fn given_name(text: Option<&str>) -> Result<Option<SprintId>> {
    text.filter(|n| !n.trim().is_empty())
        .map(sprint_name)
        .transpose()
}

/// Where a task is, as `atm sprint move` says it: its sprint, or the backlog.
fn sprint_or_backlog(sprint: Option<&str>) -> &str {
    sprint.filter(|s| !s.is_empty()).unwrap_or("backlog")
}

fn show_delete(project: &Project, result: &SprintDeletion, ctx: Context) {
    if ctx.json {
        print_json(&SprintRemoval {
            deleted: result.sprint.id(),
            state: &result.state,
            moved: &result.moved,
            to: result.target.as_ref().map_or("backlog", SprintId::as_str),
        });
        return;
    }
    let mut line = format!(
        "Deleted the sprint “{}” ({})",
        result.sprint.id(),
        result.state.name()
    );
    if !result.moved.is_empty() {
        let place = result
            .target
            .as_ref()
            .map_or_else(|| "the backlog".to_string(), |t| format!("“{t}”"));
        let n = result.moved.len() as u64;
        let moved: Vec<String> = result
            .moved
            .iter()
            .map(|id| {
                id.as_ref()
                    .map_or_else(|| "None".to_owned(), ToString::to_string)
            })
            .collect();
        let _ = write!(
            line,
            ": {n} task{} moved to {place} ({})",
            plural(n),
            moved.join(", ")
        );
    }
    say!(project, "{line}.");
    if result.state == SprintState::Active {
        say!(project, "{NONE_ACTIVE}");
    }
}

/// Run a sprint command in `folder`.
///
/// # Errors
/// What atm-lib refuses, and a task file that can't be read.
#[allow(clippy::too_many_lines)] // reason: one arm per command
pub fn run(command: SprintCommand, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    match command {
        SprintCommand::List { all } => {
            let listed = list_sprints(folder.project()?, all)?;
            if ctx.json {
                print_json(&SprintList {
                    sprints: &listed.sprints,
                    backlog: &listed.backlog,
                });
                return Ok(());
            }
            if listed.sprints.is_empty() {
                say!(
                    folder,
                    "{}",
                    if listed.has_sprints {
                        "No open sprints (--all lists the closed ones)."
                    } else {
                        "No sprints yet: atm sprint add creates one."
                    }
                );
            }
            for line in sprint_lines(&listed.sprints, listed.backlog as u64) {
                say!(folder, "{line}");
            }
        }
        SprintCommand::Add {
            name,
            goal,
            release,
            due,
            after,
            agent,
        } => {
            let shown = name
                .clone()
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| "(a generated name)".into());
            if dry(ctx, &format!("add the sprint {shown}")) {
                return Ok(());
            }
            let edit = sprint_edit(goal, release.as_deref(), due.as_deref())?;
            let name = given_name(name.as_deref())?;
            let after = after
                .as_deref()
                .filter(|a| !a.is_empty())
                .map(SprintId::parse)
                .transpose()?;
            let project = folder.project_as(agent.as_deref())?;
            let sprint = add_sprint(project, name.as_ref(), &edit, after.as_ref())?;
            if ctx.json {
                print_json(&SprintDetails::of(sprint));
            } else {
                say!(project, "Added the sprint “{}” (planned).", sprint.id());
            }
        }
        SprintCommand::Edit {
            name,
            goal,
            release,
            due,
            agent,
        } => {
            if dry(ctx, &format!("edit the sprint {name}")) {
                return Ok(());
            }
            let edit = sprint_edit(goal, release.as_deref(), due.as_deref())?;
            let name = SprintId::parse(&name)?;
            let project = folder.project_as(agent.as_deref())?;
            let (sprint, changed) = edit_sprint(project, &name, &edit)?;
            if ctx.json {
                print_json(&SprintDetails::of(sprint));
            } else if changed.is_empty() {
                say!(project, "{}: nothing changed", sprint.id());
            } else {
                say!(project, "{}: changed {}", sprint.id(), changed.join(", "));
            }
        }
        SprintCommand::Rename { name, new, agent } => {
            if dry(ctx, &format!("rename the sprint {name} to {new}")) {
                return Ok(());
            }
            let (name, new) = (SprintId::parse(&name)?, sprint_name(&new)?);
            let renamed = rename_sprint(folder.project_as(agent.as_deref())?, &name, &new)?;
            if ctx.json {
                print_json(&SprintRename {
                    from: &renamed.from,
                    to: &renamed.to,
                    tasks: renamed.tasks,
                    archived: renamed.archived,
                    reports: &renamed.reports,
                });
            } else {
                let n = (renamed.tasks + renamed.archived) as u64;
                let mut line = format!(
                    "Renamed the sprint “{}” to “{}”: {n} task{}",
                    renamed.from,
                    renamed.to,
                    plural(n)
                );
                if renamed.archived > 0 {
                    let _ = write!(line, " ({} archived)", renamed.archived);
                }
                if renamed.reports > 0 {
                    let r = renamed.reports as u64;
                    let _ = write!(line, " and {r} sprint report{}", plural(r));
                }
                say!(folder, "{line} follow it.");
            }
        }
        SprintCommand::Start { name, agent } => {
            if dry(ctx, &format!("start the sprint {name}")) {
                return Ok(());
            }
            let name = SprintId::parse(&name)?;
            let sprint = start_sprint(folder.project_as(agent.as_deref())?, &name)?;
            if ctx.json {
                print_json(&SprintDetails::of(sprint));
            } else {
                say!(folder, "The sprint “{}” is now active.", sprint.id());
            }
        }
        SprintCommand::Close {
            name,
            carry_to,
            new_name,
            reviewed,
            agent,
        } => {
            if dry(ctx, &format!("close the sprint {name}")) {
                return Ok(());
            }
            let name = SprintId::parse(&name)?;
            let new_name = given_name(new_name.as_deref())?;
            let project = folder.project_as(agent.as_deref())?;
            let carry_to = carry_to
                .as_deref()
                .filter(|c| !c.is_empty())
                .map(|c| sprint_destination(project, c, CARRY_TO_WORDS))
                .transpose()?;
            let closed = close_sprint(
                project,
                &name,
                carry_to.as_ref(),
                new_name.as_ref(),
                reviewed,
            )?;
            show_close(project, &closed, ctx);
        }
        SprintCommand::Delete {
            name,
            move_to,
            force,
            agent,
        } => {
            if dry(ctx, &format!("delete the sprint {name}")) {
                return Ok(());
            }
            let name = SprintId::parse(&name)?;
            let project = folder.project_as(agent.as_deref())?;
            let move_to = move_to
                .as_deref()
                .filter(|m| !m.is_empty())
                .map(|m| sprint_destination(project, m, MOVE_TO_WORDS))
                .transpose()?;
            let deleted = delete_sprint(project, &name, move_to.as_ref(), force)?;
            show_delete(project, &deleted, ctx);
        }
        SprintCommand::Move { ids, to, agent } => {
            // A usage error, in the words the skills and tests read
            let Some(to) = to else {
                return Err(atm_common::Error::Invalid("Missing option '--to'.".into()));
            };
            if dry(ctx, &format!("move {} to {to}", ids.join(", "))) {
                return Ok(());
            }
            let project = folder.project_as(agent.as_deref())?;
            let ids = project.resolve_tasks(&ids)?;
            let to = sprint_destination(project, &to, MOVE_WORDS)?;
            let moved = move_tasks(project, &ids, &to)?;
            if ctx.json {
                print_json(&moved);
                return Ok(());
            }
            for m in &moved {
                let (before, after) = (
                    sprint_or_backlog(m.from.as_ref().map(SprintId::as_str)),
                    sprint_or_backlog(m.to.as_ref().map(SprintId::as_str)),
                );
                // A task without an ID shows as `None`
                let id = m.id.as_ref().map_or("None", TaskId::as_str);
                if before == after {
                    say!(project, "{id}: already in {after}");
                } else {
                    say!(project, "{id}: {before} -> {after}");
                }
            }
        }
        SprintCommand::Backlog { all } => {
            let project = folder.project()?;
            let (tasks, vocab) = backlog_tasks(project, all)?;
            let record = project.store().record()?;
            // Their keys, as `atm task list` shows them (ATM-557), and their effective priorities
            let keyed: Vec<(atm_common::Task, atm_common::PriorityId)> = tasks
                .iter()
                .map(|t| atm_common::keys::with_key(record, t))
                .map(|t| {
                    let priority = vocab.priority_of(&t);
                    (t, priority)
                })
                .collect();
            let rows: Vec<TaskRow> = keyed
                .iter()
                .map(|(t, priority)| TaskRow::of(t, t.kind(&vocab), priority))
                .collect();
            if ctx.json {
                print_json(&rows);
            } else if rows.is_empty() {
                say!(project, "The backlog is empty.");
            } else {
                for line in list_lines(&rows, &crate::output::Palette::of_vocab(vocab)) {
                    say!(project, "{line}");
                }
                say!(
                    project,
                    "{}",
                    crate::output::paint(crate::output::DIM, &super::task::count_line(&rows))
                );
            }
        }
    }
    Ok(())
}

/// `atm sprint close --json`: the sprint closed, and the one made for what it carried, if any.
#[derive(Serialize)]
struct SprintClosing<S> {
    sprint: S,
    created: Option<S>,
}

/// `atm sprint delete --json`: the sprint, the state it was in, the tasks moved and where to.
#[derive(Serialize)]
struct SprintRemoval<'a, I, S, M> {
    deleted: I,
    state: &'a S,
    moved: &'a M,
    to: &'a str,
}

/// `atm sprint list --json`: the sprints listed, and the backlog.
#[derive(Serialize)]
struct SprintList<'a, S, B> {
    sprints: &'a S,
    backlog: &'a B,
}

/// `atm sprint rename --json`: its ID before and now, and the tasks and reports that follow it.
#[derive(Serialize)]
struct SprintRename<'a, I, N, R> {
    from: &'a I,
    to: &'a I,
    tasks: N,
    archived: N,
    reports: &'a R,
}

#[cfg(test)]
mod tests;
