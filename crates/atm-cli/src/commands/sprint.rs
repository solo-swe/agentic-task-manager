//! `atm sprint`: sprints (the Python atm's `cli/commands/sprint.py`): list, add, edit, rename, start, close, delete,
//! move, backlog, and how they print.

use std::fmt::Write;
use std::path::Path;

use atm_common::Result;
use atm_common::py::{py_str, py_str_opt, truthy};
use atm_lib::Project;
use atm_lib::actor::agent_identity;
use atm_lib::sprints::{
    SprintClosure, SprintDeletion, add_sprint, backlog_tasks, close_sprint, delete_sprint,
    edit_sprint, list_sprints, move_tasks, rename_sprint, start_sprint,
};
use clap::Subcommand;
use serde_json::{Value, json};

use super::task::{list_lines, view_row};
use super::{Context, print_json};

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

/// With `--dry-run`, say what would be done; whether it was a dry run ([`Context::dry`]).
fn dry(ctx: Context, what: &str) -> bool {
    ctx.dry(what)
}

fn plural(n: u64) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// The sprints as a table (docs/cli-output-design.md §4): name, state, release, due, tasks, the counts by kind (done
/// first); an open sprint's goal under it; the backlog last.
fn sprint_lines(sprints: &[Value], backlog: u64) -> Vec<String> {
    use crate::output::{Cell, DIM, Table, kind_style};
    let mut table = Table::new().right(4);
    for s in sprints {
        let state = py_str_opt(s.get("state"));
        let state_kind = match state.as_str() {
            "active" => Some(atm_common::Kind::Active),
            "closed" => Some(atm_common::Kind::Skipped),
            _ => None,
        };
        let field = |key: &str| {
            s.get(key)
                .filter(|v| truthy(v))
                .map_or_else(String::new, |v| {
                    format!("{}{}", if key == "due" { "due " } else { "" }, py_str(v))
                })
        };
        let mut counts: Vec<(String, String)> = s["by_kind"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(kind, n)| (kind.clone(), py_str(n)))
            .collect();
        counts.sort_by_key(|(kind, _)| kind != "done");
        let mut each: Vec<String> = counts
            .iter()
            .map(|(kind, n)| format!("{kind} {n}"))
            .collect();
        if let Some(n) = s.get("review_pending").filter(|v| truthy(v)) {
            each.push(format!("{} waiting for the sprint review", py_str(n)));
        }
        let tasks = s["tasks"].as_u64().unwrap_or(0);
        table.row(vec![
            // The active sprint stands out
            Cell::styled(
                py_str_opt(s.get("id")),
                if state_kind == Some(atm_common::Kind::Active) {
                    crate::output::HEADING
                } else {
                    anstyle::Style::new()
                },
            ),
            Cell::styled(state, kind_style(state_kind)),
            Cell::new(field("release")),
            Cell::new(field("due")),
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
        if let Some(s) = sprints.get(n)
            && s.get("state").and_then(Value::as_str) != Some("closed")
            && let Some(goal) = s.get("goal").filter(|v| truthy(v))
        {
            lines.extend(crate::output::wrap(
                &format!("  {}", py_str(goal)),
                crate::output::width(),
            ));
        }
    }
    lines
}

fn show_close(result: &SprintClosure, ctx: Context) {
    if ctx.json {
        print_json(&json!({"sprint": result.sprint, "created": result.created}));
        return;
    }
    let report = result.sprint.report();
    let ids = |key: &str| -> Vec<String> {
        report
            .and_then(|r| r.get(key))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(py_str)
            .collect()
    };
    let (done, carried, added) = (ids("done"), ids("carried"), ids("added"));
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
    println!("{line}.");
    if result.was_active {
        println!("{NONE_ACTIVE}");
    }
}

/// Where a task is, as `atm sprint move` says it: its sprint, or the backlog.
fn sprint_or_backlog(sprint: Option<&str>) -> &str {
    sprint.filter(|s| !s.is_empty()).unwrap_or("backlog")
}

fn show_delete(result: &SprintDeletion, ctx: Context) {
    if ctx.json {
        print_json(&json!({
            "deleted": result.sprint.id(),
            "state": result.state,
            "moved": result.moved,
            "to": result.target.clone().unwrap_or_else(|| "backlog".into()),
        }));
        return;
    }
    let mut line = format!(
        "Deleted the sprint “{}” ({})",
        result.sprint.id(),
        result.state
    );
    if !result.moved.is_empty() {
        let place = result
            .target
            .as_ref()
            .map_or_else(|| "the backlog".to_string(), |t| format!("“{t}”"));
        let n = result.moved.len() as u64;
        let _ = write!(
            line,
            ": {n} task{} moved to {place} ({})",
            plural(n),
            result.moved.join(", ")
        );
    }
    println!("{line}.");
    if result.state == "active" {
        println!("{NONE_ACTIVE}");
    }
}

fn actor_project(agent: Option<&str>, cwd: &Path) -> Result<atm_lib::Project> {
    Ok(Project::open(cwd)?.with_actor(Some(agent_identity(agent, cwd))))
}

/// Run a sprint command in `cwd`.
///
/// # Errors
/// What atm-lib refuses, and a task file that can't be read.
#[allow(clippy::too_many_lines)] // reason: one arm per command, as the Python atm's sprint_app has them
pub fn run(command: SprintCommand, ctx: Context, cwd: &Path) -> Result<()> {
    match command {
        SprintCommand::List { all } => {
            let listed = list_sprints(&Project::open(cwd)?, all)?;
            if ctx.json {
                print_json(&json!({"sprints": listed.sprints, "backlog": listed.backlog}));
                return Ok(());
            }
            if listed.sprints.is_empty() {
                println!(
                    "{}",
                    if listed.has_sprints {
                        "No open sprints (--all lists the closed ones)."
                    } else {
                        "No sprints yet: atm sprint add creates one."
                    }
                );
            }
            for line in sprint_lines(&listed.sprints, listed.backlog as u64) {
                crate::output::emit(&line);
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
            let mut project = actor_project(agent.as_deref(), cwd)?;
            let sprint = add_sprint(
                &mut project,
                name.as_deref(),
                goal.as_deref(),
                release.as_deref(),
                due.as_deref(),
                after.as_deref(),
            )?;
            if ctx.json {
                print_json(&sprint.to_value());
            } else {
                println!("Added the sprint “{}” (planned).", sprint.id());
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
            let mut project = actor_project(agent.as_deref(), cwd)?;
            let (sprint, changed) = edit_sprint(
                &mut project,
                &name,
                goal.as_deref(),
                release.as_deref(),
                due.as_deref(),
            )?;
            if ctx.json {
                print_json(&sprint.to_value());
            } else if changed.is_empty() {
                println!("{}: nothing changed", sprint.id());
            } else {
                println!("{}: changed {}", sprint.id(), changed.join(", "));
            }
        }
        SprintCommand::Rename { name, new, agent } => {
            if dry(ctx, &format!("rename the sprint {name} to {new}")) {
                return Ok(());
            }
            let renamed = rename_sprint(&mut actor_project(agent.as_deref(), cwd)?, &name, &new)?;
            if ctx.json {
                print_json(&json!({
                    "from": renamed.from,
                    "to": renamed.to,
                    "tasks": renamed.tasks,
                    "archived": renamed.archived,
                    "reports": renamed.reports,
                }));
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
                println!("{line} follow it.");
            }
        }
        SprintCommand::Start { name, agent } => {
            if dry(ctx, &format!("start the sprint {name}")) {
                return Ok(());
            }
            let sprint = start_sprint(&mut actor_project(agent.as_deref(), cwd)?, &name)?;
            if ctx.json {
                print_json(&sprint.to_value());
            } else {
                println!("The sprint “{}” is now active.", sprint.id());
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
            let mut project = actor_project(agent.as_deref(), cwd)?;
            let closed = close_sprint(
                &mut project,
                &name,
                carry_to.as_deref(),
                new_name.as_deref(),
                reviewed,
            )?;
            show_close(&closed, ctx);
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
            let mut project = actor_project(agent.as_deref(), cwd)?;
            show_delete(
                &delete_sprint(&mut project, &name, move_to.as_deref(), force)?,
                ctx,
            );
        }
        SprintCommand::Move { ids, to, agent } => {
            // A usage error, as Click words it (the Python atm's message)
            let Some(to) = to else {
                return Err(atm_common::Error::Invalid("Missing option '--to'.".into()));
            };
            if dry(ctx, &format!("move {} to {to}", ids.join(", "))) {
                return Ok(());
            }
            let mut project = actor_project(agent.as_deref(), cwd)?;
            let ids = project.resolve_tasks(&ids)?;
            let moved = move_tasks(&mut project, &ids, &to)?;
            if ctx.json {
                print_json(&json!(moved));
                return Ok(());
            }
            for m in &moved {
                let (before, after) = (
                    sprint_or_backlog(m.from.as_deref()),
                    sprint_or_backlog(m.to.as_deref()),
                );
                // A task without an ID shows as the Python atm printed it
                let id = m.id.as_deref().unwrap_or("None");
                if before == after {
                    println!("{id}: already in {after}");
                } else {
                    println!("{id}: {before} -> {after}");
                }
            }
        }
        SprintCommand::Backlog { all } => {
            let project = Project::open(cwd)?;
            let (tasks, vocab) = backlog_tasks(&project, all)?;
            let document = project.store().document()?;
            let rows: Vec<Value> = tasks
                .iter()
                // Their keys, as `atm task list` shows them (ATM-557)
                .map(|t| atm_common::keys::with_key(document, t))
                .map(|t| {
                    let kind = t.kind(&vocab).map(atm_common::Kind::as_str);
                    view_row(&json!({"task": t, "derived": {"kind": kind, "priority": vocab.priority_of(&t)}}))
                })
                .collect();
            if ctx.json {
                print_json(&Value::Array(rows));
            } else if rows.is_empty() {
                println!("The backlog is empty.");
            } else {
                for line in list_lines(&rows, &crate::output::Palette::of_vocab(vocab)) {
                    crate::output::emit(&line);
                }
                crate::output::emit(&crate::output::paint(
                    crate::output::DIM,
                    &super::task::count_line(&rows),
                ));
            }
        }
    }
    Ok(())
}
