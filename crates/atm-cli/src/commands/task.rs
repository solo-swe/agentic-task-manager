//! `atm task`: a task's lifecycle. The Rust atm has `task list`, `details`, `deps`, `add`, `note` and `state` so far;
//! the Python atm's `cli/commands/task.py` has the rest.

use std::path::Path;

use atm_common::py::{py_str, py_str_opt, splitlines, strip, truthy};
use atm_common::{Result, TaskId};
use atm_lib::Project;
use atm_lib::query::{Filters, task_dependencies, task_views};
use atm_lib::tasks::{TaskDetails, show_tasks};
use clap::{Args, Subcommand};
use serde_json::{Value, json};

use super::{Context, print_json};

/// `atm task list`'s options.
#[derive(Debug, Args)]
#[allow(clippy::struct_excessive_bools)] // reason: each is one of the command's flags, as the Python atm has them
pub struct ListArgs {
    /// Only these statuses (repeatable)
    #[arg(long)]
    status: Vec<String>,
    /// Only this sprint's tasks (repeatable)
    #[arg(long)]
    sprint: Vec<String>,
    /// Only tasks with no sprint
    #[arg(long)]
    backlog: bool,
    /// Only tasks in this release
    #[arg(long)]
    release: Option<String>,
    /// Only tasks in this component
    #[arg(long)]
    component: Option<String>,
    /// Only this task type
    #[arg(long = "type")]
    type_: Option<String>,
    /// Only this priority
    #[arg(long)]
    priority: Option<String>,
    /// Only tasks with this label (repeatable)
    #[arg(long)]
    label: Vec<String>,
    /// Only tasks started by this agent (`--agent` until 0.43.0, which reads as running as someone else: ATM-679)
    #[arg(long = "started-by", alias = "agent")]
    agent: Option<String>,
    /// Only to-do tasks whose dependencies are done
    #[arg(long)]
    ready: bool,
    /// Only blocked tasks and to-do tasks still waiting
    #[arg(long)]
    blocked: bool,
    /// Only tasks in a PR that isn't recorded as merged
    #[arg(long)]
    in_pr: bool,
    /// Only tasks done together with the user
    #[arg(long)]
    with_user: bool,
    /// List the archive instead
    #[arg(long)]
    archived: bool,
    /// Each task in full as JSON
    #[arg(long)]
    derived: bool,
    /// With --derived: read a malformed tasks.json as far as it can be read
    #[arg(long)]
    tolerant: bool,
}

impl ListArgs {
    fn filters(self) -> Filters {
        Filters {
            sprint: self.sprint,
            backlog: self.backlog,
            release: self.release,
            component: self.component,
            status: self.status,
            type_: self.type_,
            priority: self.priority,
            label: self.label,
            agent: self.agent,
            ready: self.ready,
            blocked: self.blocked,
            in_pr: self.in_pr,
            with_user: self.with_user,
            archived: self.archived,
        }
    }
}

/// The task commands.
#[derive(Debug, Subcommand)]
pub enum TaskCommand {
    /// List tasks: one line per task: ID, status, priority, labels, name.
    List(ListArgs),
    /// Tasks in full (description, dependencies, files, notes).
    Details {
        /// Task IDs
        #[arg(required = true, value_name = "TASK_IDS")]
        task_ids: Vec<String>,
    },
    /// What a task waits for, and what waits for it.
    Deps {
        /// The task ID
        task_id: String,
    },
    /// Add a task with the next ID, or many from a JSON file.
    Add(add::AddArgs),
    /// Add a note to a task (at most 500 characters).
    Note(add::NoteArgs),
    /// Change a task's definition (not its status: use `atm task state`).
    Edit(edit::EditArgs),
    /// Move a task to another state: in_progress, in_review, done, todo, blocked or skipped. A review's decision is
    /// `atm task review`.
    State(state::StateArgs),
    /// Decide a task's review: approve it, ask for changes, or reject it; it stays in review
    #[command(subcommand)]
    Review(review::ReviewCommand),
    /// Delete tasks made by mistake or moved elsewhere, for good (a person's decision): refused for a task at work, one
    /// another waits for, or, without --force, one with history (commits, reviews, a PR, notes).
    Delete {
        /// Task IDs
        #[arg(required = true, value_name = "TASK_IDS")]
        task_ids: Vec<String>,
        /// Also a task with history worth keeping
        #[arg(long)]
        force: bool,
        /// Who you are (default: ATM_AGENT, else this session)
        #[arg(long)]
        agent: Option<String>,
    },
}

/// Run a task command in `cwd`.
///
/// # Errors
/// What atm-lib refuses (an unknown task), or a task file that can't be read.
pub fn run(command: TaskCommand, ctx: Context, cwd: &Path) -> Result<()> {
    match command {
        TaskCommand::List(args) => list(args, ctx, cwd),
        TaskCommand::Details { task_ids } => details(&super::resolved(cwd, &task_ids)?, ctx, cwd),
        TaskCommand::Deps { task_id } => deps(&super::resolved_one(cwd, &task_id)?, ctx, cwd),
        TaskCommand::Add(args) => add::add(args, ctx, cwd),
        TaskCommand::Note(args) => add::note(&args, ctx, cwd),
        TaskCommand::Edit(args) => edit::edit(args, ctx, cwd),
        TaskCommand::State(args) => state::run(&args, ctx, cwd),
        TaskCommand::Delete {
            task_ids,
            force,
            agent,
        } => delete(&task_ids, force, agent.as_deref(), ctx, cwd),
        TaskCommand::Review(command) => review::run(command, ctx, cwd),
    }
}

/// `atm task delete TASK_IDS… [--force]` (ATM-862).
fn delete(
    task_ids: &[String],
    force: bool,
    agent: Option<&str>,
    ctx: Context,
    cwd: &Path,
) -> Result<()> {
    let ids = super::resolved(cwd, task_ids)?;
    if ctx.dry(&format!("delete {}", task_ids.join(", "))) {
        return Ok(());
    }
    let mut project =
        atm_lib::Project::open(cwd)?.with_actor(Some(atm_lib::actor::agent_identity(agent, cwd)));
    let answer = atm_lib::delete::delete_tasks(&mut project, &ids, force)?;
    if ctx.json {
        print_json(&json!(answer));
        return Ok(());
    }
    for task in &answer.deleted {
        let from = if task.archived {
            " (from the archive)"
        } else {
            ""
        };
        super::say(cwd, &format!("Deleted {} {}{from}", task.key, task.name));
    }
    Ok(())
}

fn deps(task_id: &str, ctx: Context, cwd: &Path) -> Result<()> {
    let deps = task_dependencies(&Project::open(cwd)?, task_id)?;
    if ctx.json {
        print_json(&json!(deps));
        return Ok(());
    }
    let line = |tasks: &[atm_lib::query::LinkedTask]| {
        let items: Vec<String> = tasks
            .iter()
            .map(|t| {
                let text = |s: &Option<String>| s.clone().unwrap_or_else(|| "None".into());
                format!("{} ({})", text(&t.id), text(&t.status))
            })
            .collect();
        if items.is_empty() {
            "nothing".to_string()
        } else {
            items.join(", ")
        }
    };
    super::say(
        cwd,
        &format!("{task_id} waits for: {}", line(&deps.waits_for)),
    );
    super::say(
        cwd,
        &format!("{task_id} is waited on by: {}", line(&deps.waited_on_by)),
    );
    Ok(())
}

fn list(args: ListArgs, ctx: Context, cwd: &Path) -> Result<()> {
    let (derived, tolerant) = (args.derived, args.tolerant);
    let filters = args.filters();
    if derived && tolerant {
        // The REST API's snapshot, as the dashboard reads a malformed task file (T-377), without its size
        let snapshot = atm_lib::snapshot::task_snapshot(&Project::open_tolerant(cwd)?, &filters)?;
        let mut printed = json!(snapshot);
        if let Some(fields) = printed.as_object_mut() {
            fields.shift_remove("bytes");
        }
        print_json(&printed);
        return Ok(());
    }
    let project = Project::open(cwd)?;
    let views = task_views(&project, &filters)?;
    if derived {
        // JSON either way: it is for tools (the dashboard's tests take atm's own values from it)
        print_json(&json!(views));
        return Ok(());
    }
    let rows: Vec<Value> = views
        .iter()
        .map(|v| task_row(&v.task, v.derived.kind, &v.derived.priority))
        .collect();
    if ctx.json {
        print_json(&Value::Array(rows));
    } else if rows.is_empty() {
        println!("No tasks match.");
    } else {
        let palette = crate::output::Palette::of_document(project.store().document()?);
        for line in list_lines(&rows, &palette) {
            crate::output::emit(&line);
        }
        crate::output::emit(&crate::output::paint(
            crate::output::DIM,
            &count_line(&rows),
        ));
    }
    Ok(())
}

/// `4 tasks: 1 in progress, 2 blocked, 1 done`: the list's size by status, in the order they first come.
#[must_use]
pub fn count_line(rows: &[Value]) -> String {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for status in rows.iter().map(|r| py_str(&r["status"])) {
        match counts.iter_mut().find(|(s, _)| *s == status) {
            Some((_, n)) => *n += 1,
            None => counts.push((status, 1)),
        }
    }
    let each: Vec<String> = counts
        .iter()
        .map(|(s, n)| format!("{n} {}", s.replace('_', " ")))
        .collect();
    let n = rows.len();
    format!(
        "{n} task{}: {}",
        if n == 1 { "" } else { "s" },
        each.join(", ")
    )
}

/// The fields `atm task list` shows of a task (with its key, as [`atm_common::keys::with_key`] gives it), its kind and
/// its effective priority, as `--json` prints them: `{id, label?, status, kind, sprint, priority, labels, name, pr?,
/// merged_at?, key?}`. With task keys (ADR-007 §1) its label and key are its key, plain (ADR-009); before them, the ID
/// is all there is.
#[must_use]
pub fn task_row(task: &atm_common::Task, kind: Option<atm_common::Kind>, priority: &str) -> Value {
    let mut row = serde_json::Map::new();
    row.insert("id".into(), json!(task.id()));
    if let Some(key) = task.key() {
        row.insert("label".into(), json!(key));
    }
    row.insert("status".into(), json!(task.status()));
    row.insert("kind".into(), json!(kind));
    row.insert("sprint".into(), json!(task.sprint()));
    row.insert("priority".into(), json!(priority));
    row.insert("labels".into(), json!(task.labels().collect::<Vec<_>>()));
    row.insert("name".into(), json!(task.name().unwrap_or_default()));
    if let Some(pr) = task.pull_request() {
        row.insert("pr".into(), json!(pr));
        row.insert("merged_at".into(), json!(task.merged_at()));
    }
    if let Some(key) = task.key() {
        row.insert("key".into(), json!(key));
    }
    Value::Object(row)
}

/// One line per task, as `atm task list` prints them (docs/cli-output-design.md §4): ID, status, priority, name,
/// labels, each column padded to its widest; on a terminal the name is cut so the labels fit.
#[must_use]
pub fn list_lines(rows: &[Value], palette: &crate::output::Palette) -> Vec<String> {
    use crate::output::{Cell, DIM, Table};
    let mut table = Table::new().cut(3);
    for t in rows {
        let status = py_str(&t["status"]);
        let priority = py_str(&t["priority"]);
        table.row(vec![
            task_label_cell(t),
            Cell::styled(&status, palette.status(&status)),
            Cell::styled(&priority, palette.priority(&priority)),
            Cell::new(py_str(&t["name"])),
            Cell::styled(
                t.get("labels")
                    .filter(|l| truthy(l))
                    .map_or_else(String::new, join),
                DIM,
            ),
        ]);
    }
    table.lines()
}

/// A task's label (its key, `~` while provisional) where it has one, else its ID.
fn task_label_cell(row: &Value) -> crate::output::Cell {
    crate::output::Cell::new(row.get("label").map_or_else(|| py_str(&row["id"]), py_str))
}

fn details(task_ids: &[String], ctx: Context, cwd: &Path) -> Result<()> {
    let ids: Vec<TaskId> = task_ids.iter().map(TaskId::new).collect();
    let project = Project::open(cwd)?;
    let views = show_tasks(&project, &ids)?;
    if ctx.json {
        // An archived task says so (T-353)
        let tasks = views
            .into_iter()
            .map(|v| {
                let mut task = v.task.into_value();
                if v.archived {
                    task["archived"] = Value::Bool(true);
                }
                task
            })
            .collect();
        print_json(&Value::Array(tasks));
    } else {
        let palette = crate::output::Palette::of_document(project.store().document()?);
        crate::output::emit(
            &views
                .iter()
                .map(|v| render_task(v, &palette))
                .collect::<Vec<_>>()
                .join("\n\n"),
        );
    }
    Ok(())
}

/// A row's labels on one line.
fn join(labels: &Value) -> String {
    labels
        .as_array()
        .into_iter()
        .flatten()
        .map(py_str)
        .collect::<Vec<_>>()
        .join(", ")
}

/// A task in full, as text (docs/cli-output-design.md §4): what an agent needs to work on it (`atm task state …
/// in_progress` prints the same). Its heading, its facts in a labeled column (lists one item per line), then its
/// description and notes as sections.
#[must_use]
pub fn render_task(view: &TaskDetails, palette: &crate::output::Palette) -> String {
    use crate::output::{Cell, DIM, Table};
    let task = &view.task;
    let mut lines = heading(view, palette);
    let mut fields: Vec<(&str, Vec<String>)> = Vec::new();
    let labels: Vec<&str> = task.labels().collect();
    if !labels.is_empty() {
        fields.push(("labels", vec![labels.join(", ")]));
    }
    if !view.dependencies.is_empty() {
        let deps: Vec<String> = view
            .dependencies
            .iter()
            .map(|d| match d.status.as_ref().filter(|s| !s.is_null()) {
                None => format!("{} (missing)", d.id),
                Some(status) => format!(
                    "{} ({}{})",
                    d.id,
                    py_str(status),
                    if d.archived { ", archived" } else { "" }
                ),
            })
            .collect();
        fields.push(("depends on", deps));
    }
    // How it ended, when it isn't the default, and its relations (SR-2.8)
    if let Some(resolution) = task.resolution() {
        let of = task
            .duplicate_of()
            .map_or_else(String::new, |d| format!(" (of {d})"));
        fields.push(("resolution", vec![format!("{resolution}{of}")]));
    }
    if !view.related.is_empty() {
        fields.push(("related", view.related.clone()));
    }
    if !view.duplicated_by.is_empty() {
        fields.push(("duplicated by", view.duplicated_by.clone()));
    }
    let listed = |items: Vec<&str>| items.into_iter().map(String::from).collect::<Vec<_>>();
    for (title, items) in [
        ("requirements", listed(task.requirements().collect())),
        ("use cases", listed(task.use_cases().collect())),
        ("files", listed(task.files().collect())),
    ] {
        if !items.is_empty() {
            fields.push((title, items));
        }
    }
    fields.extend(who(view));
    if let Some(commit) = task.commit() {
        fields.push(("commit", vec![commit.to_string()]));
    }
    if !fields.is_empty() {
        let mut table = Table::new().indent(2);
        for (title, values) in fields {
            for (n, value) in values.into_iter().enumerate() {
                let title = if n == 0 { title } else { "" };
                table.row(vec![Cell::styled(title, DIM), Cell::new(value)]);
            }
        }
        lines.push(String::new());
        lines.extend(table.lines());
    }
    lines.extend(description_and_notes(task));
    lines.join("\n")
}

/// The task's first two lines: its ID and name, bold, then its status, sprint, type and priority.
fn heading(view: &TaskDetails, palette: &crate::output::Palette) -> Vec<String> {
    use crate::output::{HEADING, paint};
    let task = &view.task;
    // A field the task doesn't have reads `None`, as the Python atm printed it
    let status = task.status().unwrap_or("None").to_string();
    let mut header = vec![
        paint(palette.status(&status), &status),
        task.sprint()
            .filter(|s| !s.is_empty())
            .unwrap_or("backlog")
            .to_string(),
    ];
    // A task from the archive says so (found in T-277, T-353)
    if view.archived {
        header.push("archived".into());
    }
    header.push(task.task_type().unwrap_or("None").to_string());
    header.push(paint(palette.priority(&view.priority), &view.priority));
    vec![
        paint(
            HEADING,
            &format!(
                "{}  {}",
                // Its key (`~` while provisional) with task keys, else its ID (ADR-007 §1)
                atm_common::keys::label_of(&task.to_value()),
                task.name().unwrap_or_default()
            ),
        ),
        format!("  {}", header.join(" · ")),
    ]
}

/// When it was created, started, sent for review and completed, and by whom: a field each.
fn who(view: &TaskDetails) -> Vec<(&'static str, Vec<String>)> {
    let task = &view.task;
    let started_by = view.started_by.as_ref().and_then(Value::as_str);
    [
        ("created", task.created_at(), task.created_by()),
        ("started", task.started_at(), started_by),
        ("review requested", task.review_requested_at(), None),
        ("completed", task.completed_at(), task.completed_by()),
    ]
    .into_iter()
    .filter_map(|(what, at, by)| {
        let at = at.filter(|at| !at.is_empty())?;
        let by = by
            .filter(|by| !by.is_empty())
            .map_or_else(String::new, |by| format!(" by {by}"));
        Some((what, vec![format!("{at}{by}")]))
    })
    .collect()
}

/// The description, indented (wrapped on a terminal), then the notes (or, in files from before notes, the last
/// failure).
fn description_and_notes(task: &atm_common::Task) -> Vec<String> {
    use crate::output::{DIM, HEADING, paint, width, wrap};
    let mut lines = Vec::new();
    let description = strip(task.description().unwrap_or_default());
    if !description.is_empty() {
        lines.extend([String::new(), paint(HEADING, "  description")]);
        for line in splitlines(description) {
            lines.extend(wrap(&format!("    {line}"), width()));
        }
    }
    if task.notes().next().is_some() {
        lines.extend([String::new(), paint(HEADING, "  notes")]);
        for note in task.notes() {
            let field = |key: &str| py_str_opt(note.get(key));
            let by = note
                .get("by")
                .filter(|b| truthy(b))
                .map_or_else(String::new, |b| format!("  {}", py_str(b)));
            lines.push(format!(
                "    {}  {}{}",
                paint(DIM, &field("at")),
                field("kind"),
                paint(DIM, &by)
            ));
            for line in splitlines(&field("text")) {
                lines.extend(wrap(&format!("      {line}"), width()));
            }
        }
    } else if let Some(failure) = task.last_failure() {
        lines.push(String::new());
        lines.push(format!(
            "  last failure: {}: {}",
            failure.at().unwrap_or("None"),
            failure.reason().unwrap_or("None")
        ));
    }
    lines
}

mod add;
mod edit;
mod review;
mod state;

#[cfg(test)]
mod tests;
