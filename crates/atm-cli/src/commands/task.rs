//! `atm task`: a task's lifecycle (list, details, deps, add, edit, note, state, delete and the rest of its commands).

use atm_common::revision_history::{RevisionField, TaskRevisions};
use atm_common::search::SearchText;
use atm_common::task::NoteKind;
use atm_common::{
    Collection, Instant, Kind, Label, PriorityId, PullRequestRef, Result, SprintId, StatusId, Task,
    TaskId, TaskKey, TypeId,
};
use atm_lib::commit_location::CommitLocation;
use atm_lib::query::{Filters, task_dependencies, task_views};
use atm_lib::tasks::{TaskDetails, show_tasks, task_history};
use clap::{Args, Subcommand};
use std::num::NonZeroU32;

use super::{Context, WorkingFolder, print_json};

/// `atm task list`'s options.
#[derive(Debug, Args)]
#[allow(clippy::struct_excessive_bools)] // reason: each is one of the command's flags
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
    /// Only tasks in this release (repeatable: any of them)
    #[arg(long)]
    release: Vec<String>,
    /// Only tasks in this component (repeatable: any of them)
    #[arg(long)]
    component: Vec<String>,
    /// Only this task type (repeatable: any of them)
    #[arg(long = "type")]
    type_: Vec<String>,
    /// Only this priority (repeatable: any of them)
    #[arg(long)]
    priority: Vec<String>,
    /// Only tasks with this label (repeatable: any of them)
    #[arg(long)]
    label: Vec<String>,
    /// Only tasks started by this agent, repeatable: any of them (`--agent` until 0.43.0, which reads as running as someone else: ATM-679)
    #[arg(long = "started-by", alias = "agent")]
    agent: Vec<String>,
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
    /// Only tasks whose name, description, labels or a note's text match this search: words all required, OR, NOT, "a phrase", prefix*
    #[arg(long, value_name = "TEXT", value_parser = search_text)]
    search: Option<SearchText>,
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
            stage: Vec::new(),
            label: self.label,
            agent: self.agent,
            ready: self.ready,
            blocked: self.blocked,
            in_pr: self.in_pr,
            with_user: self.with_user,
            question_for_you: false,
            archived: self.archived,
            only: Vec::new(),
            search: self.search,
            page: atm_common::task_page::TaskPage::default(),
        }
    }
}

/// `--search`'s value, as [`SearchText::parse`] reads it.
pub(crate) fn search_text(text: &str) -> std::result::Result<SearchText, String> {
    SearchText::parse(text).map_err(|e| e.to_string())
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
        /// How many of each task's latest revisions to list (5 by default), on a project whose store keeps its
        /// history (a project on sidedb)
        #[arg(long, value_name = "N")]
        history: Option<NonZeroU32>,
    },
    /// What a task waits for, and what waits for it.
    Deps {
        /// The task ID
        task_id: String,
    },
    /// Add a task with the next ID, or many from a JSON file.
    Add(add::AddArgs),
    /// Add a note to a task (at most 20,000 characters).
    Note(add::NoteArgs),
    /// Write in a task's conversation: start a thread, or reply to one (--reply-to c3); --issue when it needs an
    /// outcome, --no-issue when it no longer does.
    Comment(conversation::CommentArgs),
    /// Resolve an issue of a task's conversation: whoever started it, or a person.
    Resolve(conversation::ResolveArgs),
    /// Change a task's definition (not its status: use `atm task state`).
    Edit(edit::EditArgs),
    /// Move a task to another state: in_progress, in_review, done, todo, blocked or skipped. A review's decision is
    /// `atm task review`.
    State(state::StateArgs),
    /// Decide a task's review: approve it, ask for changes, or reject it; it stays in review
    #[command(subcommand)]
    Review(review::ReviewCommand),
    /// Take a task's last change back (an edit, or a status change with a way back), through atm's rules: from your
    /// own undo list, whatever store the project is on.
    Undo {
        /// The task ID
        task_id: String,
    },
    /// Make a task's last undone change again, through atm's rules.
    Redo {
        /// The task ID
        task_id: String,
    },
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

/// `atm task`: a task command, on one collection of the project (ADR-019).
#[derive(Debug, Args)]
pub struct TaskGroup {
    /// The collection it works on: tasks (the project's work, the default) or inbox (what a person noted for later)
    #[arg(long, global = true, value_parser = collection_named)]
    collection: Option<Collection>,
    #[command(subcommand)]
    command: TaskCommand,
}

impl TaskGroup {
    /// Whether it is `atm task list`, whose `--agent` is a filter.
    #[must_use]
    pub fn is_list(&self) -> bool {
        matches!(self.command, TaskCommand::List(_))
    }

    /// Run its command in `folder`, on the collection it names.
    ///
    /// # Errors
    /// As [`run`], and the inbox named in a copy of the project that has none.
    pub fn run(self, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
        if let Some(collection) = self.collection {
            folder.on_collection(collection)?;
        }
        run(self.command, ctx, folder)
    }
}

/// `--collection`'s value, as [`Collection::named`] reads it.
fn collection_named(name: &str) -> std::result::Result<Collection, String> {
    Collection::named(name).map_err(|e| e.to_string())
}

/// Run a task command in `folder`.
///
/// # Errors
/// What atm-lib refuses (an unknown task), or a task file that can't be read.
pub fn run(command: TaskCommand, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    match command {
        TaskCommand::List(args) => list(args, ctx, folder),
        TaskCommand::Details { task_ids, history } => {
            let ids = folder.resolved(&task_ids)?;
            details(&ids, history, ctx, folder)
        }
        TaskCommand::Deps { task_id } => {
            let id = folder.resolved_one(&task_id)?;
            deps(&id, ctx, folder)
        }
        TaskCommand::Add(args) => add::add(args, ctx, folder),
        TaskCommand::Note(args) => add::note(&args, ctx, folder),
        TaskCommand::Comment(args) => conversation::comment(&args, ctx, folder),
        TaskCommand::Resolve(args) => conversation::resolve(&args, ctx, folder),
        TaskCommand::Edit(args) => edit::edit(args, ctx, folder),
        TaskCommand::State(args) => state::run(&args, ctx, folder),
        TaskCommand::Delete {
            task_ids,
            force,
            agent,
        } => delete(&task_ids, force, agent.as_deref(), ctx, folder),
        TaskCommand::Review(command) => review::run(command, ctx, folder),
        TaskCommand::Undo { task_id } => undo_or_redo(&task_id, Way::Undo, ctx, folder),
        TaskCommand::Redo { task_id } => undo_or_redo(&task_id, Way::Redo, ctx, folder),
    }
}

/// Which of `atm task undo` and `atm task redo` runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Undo,
    Redo,
}

/// What `atm task undo --json` and `atm task redo --json` print: the task after it, and which change it was.
#[derive(serde::Serialize)]
struct UndoneChange<'a> {
    task: &'a atm_common::Task,
    change: atm_lib::undo::ChangeKind,
}

/// `atm task undo TASK` and `atm task redo TASK` (ATM-1244).
fn undo_or_redo(task_id: &str, way: Way, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    let id = folder.resolved_one(task_id)?;
    let verb = match way {
        Way::Undo => "undo",
        Way::Redo => "redo",
    };
    if ctx.dry(&format!("{verb} {task_id}'s last change")) {
        return Ok(());
    }
    let project = folder.project()?;
    let report = match way {
        Way::Undo => atm_lib::undo::undo_task(project, &id)?,
        Way::Redo => atm_lib::undo::redo_task(project, &id)?,
    };
    if ctx.json {
        print_json(&UndoneChange {
            task: &report.task,
            change: report.kind,
        });
        return Ok(());
    }
    let done = match way {
        Way::Undo => "Undid",
        Way::Redo => "Redid",
    };
    folder.say(&format!("{done} {task_id}'s {}", report.kind.name()));
    Ok(())
}

/// `atm task delete TASK_IDS… [--force]` (ATM-862).
fn delete(
    task_ids: &[String],
    force: bool,
    agent: Option<&str>,
    ctx: Context,
    folder: &mut WorkingFolder,
) -> Result<()> {
    let ids = folder.resolved(task_ids)?;
    if ctx.dry(&format!("delete {}", task_ids.join(", "))) {
        return Ok(());
    }
    let answer = atm_lib::delete::delete_tasks(folder.project_as(agent)?, &ids, force)?;
    if ctx.json {
        print_json(&answer);
        return Ok(());
    }
    for task in &answer.deleted {
        let from = if task.archived {
            " (from the archive)"
        } else {
            ""
        };
        folder.say(&format!("Deleted {} {}{from}", task.key, task.name));
    }
    Ok(())
}

fn deps(task_id: &atm_common::TaskId, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    let deps = task_dependencies(folder.project()?, task_id)?;
    if ctx.json {
        print_json(&deps);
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
    say!(folder, "{task_id} waits for: {}", line(&deps.waits_for));
    say!(
        folder,
        "{task_id} is waited on by: {}",
        line(&deps.waited_on_by)
    );
    Ok(())
}

fn list(args: ListArgs, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    let (derived, tolerant) = (args.derived, args.tolerant);
    let filters = args.filters();
    if derived && tolerant {
        // The REST API's snapshot, as the dashboard reads a malformed task file (T-377), without its size
        let snapshot =
            atm_lib::snapshot::listed_snapshot(folder.project_with_problems()?, &filters)?;
        print_json(&snapshot);
        return Ok(());
    }
    let project = folder.project()?;
    let views = task_views(project, &filters)?;
    if derived {
        // JSON either way: it is for tools (the dashboard's tests take atm's own values from it)
        print_json(&views);
        return Ok(());
    }
    let rows: Vec<TaskRow> = views
        .iter()
        .map(|v| TaskRow::of(&v.task, v.derived.kind, &v.derived.priority))
        .collect();
    if ctx.json {
        print_json(&rows);
    } else if rows.is_empty() {
        say!(project, "No tasks match.");
    } else {
        let palette = crate::output::Palette::of_record(project.store().record()?);
        for line in list_lines(&rows, &palette) {
            say!(project, "{line}");
        }
        say!(
            project,
            "{}",
            crate::output::paint(crate::output::DIM, &count_line(&rows))
        );
    }
    Ok(())
}

/// A task's status as the list shows it: `None` for a task without one.
fn status_text<'a>(row: &TaskRow<'a>) -> &'a str {
    row.status.map_or("None", StatusId::as_str)
}

/// `4 tasks: 1 in progress, 2 blocked, 1 done`: the list's size by status, in the order they first come.
#[must_use]
pub fn count_line(rows: &[TaskRow]) -> String {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for status in rows.iter().map(status_text) {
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
/// its effective priority, in the order `--json` prints them. With task keys (ADR-007 §1) its label and key are its
/// key, plain (ADR-009); before them, the ID is all there is.
#[derive(Debug, serde::Serialize)]
pub struct TaskRow<'a> {
    id: Option<&'a TaskId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    label: Option<&'a TaskKey>,
    status: Option<&'a StatusId>,
    kind: Option<Kind>,
    sprint: Option<&'a SprintId>,
    priority: &'a PriorityId,
    labels: Vec<&'a Label>,
    name: &'a str,
    #[serde(flatten)]
    pull_request: Option<PullRequestColumns<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<&'a TaskKey>,
}

/// A listed task's pull request and when it was merged (`null` while it isn't): both or neither.
#[derive(Debug, serde::Serialize)]
struct PullRequestColumns<'a> {
    pr: &'a PullRequestRef,
    merged_at: Option<Instant>,
}

impl<'a> TaskRow<'a> {
    /// `task`'s row, with its kind and its effective priority.
    #[must_use]
    pub fn of(task: &'a Task, kind: Option<Kind>, priority: &'a PriorityId) -> Self {
        Self {
            id: task.id(),
            label: task.key(),
            status: task.status(),
            kind,
            sprint: task.sprint(),
            priority,
            labels: task.labels().collect(),
            name: task.name().unwrap_or_default(),
            pull_request: task.pull_request().map(|pr| PullRequestColumns {
                pr,
                merged_at: task.merged_at(),
            }),
            key: task.key(),
        }
    }
}

/// One line per task, as `atm task list` prints them (docs/cli-output-design.md §4): ID, status, priority, name,
/// labels, each column padded to its widest; on a terminal the name is cut so the labels fit.
#[must_use]
pub fn list_lines(rows: &[TaskRow], palette: &crate::output::Palette) -> Vec<String> {
    use crate::output::{Cell, DIM, Table};
    let mut table = Table::new().cut(3);
    for row in rows {
        let status = status_text(row);
        let priority = row.priority.as_str();
        table.row(vec![
            Cell::new(label_text(row)),
            Cell::styled(status, palette.status(status)),
            Cell::styled(priority, palette.priority(priority)),
            Cell::new(row.name),
            Cell::styled(super::joined(&row.labels, ", "), DIM),
        ]);
    }
    table.lines()
}

/// A task's label (its key, `~` while provisional) where it has one, else its ID (`None` without one).
fn label_text(row: &TaskRow) -> String {
    let label = row.label.map(ToString::to_string);
    label
        .or_else(|| row.id.map(ToString::to_string))
        .unwrap_or_else(|| "None".into())
}

/// A task as `atm task show --json` prints it: an archived one says so (T-353).
#[derive(serde::Serialize)]
struct ShownTask<'a> {
    #[serde(flatten)]
    task: &'a atm_common::Task,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    archived: bool,
    /// Where its commit is (ATM-1165), derived, never stored
    #[serde(skip_serializing_if = "Option::is_none")]
    commit_location: Option<&'a CommitLocation>,
    /// Its conversation's threads with their state (docs/inbox-as-tasks-design.md §4.1), derived from `comments`
    #[serde(skip_serializing_if = "Vec::is_empty")]
    threads: Vec<atm_common::task::Thread>,
    /// The tasks made from it, read from their `from` (§4.2)
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    made_into: &'a [String],
    /// Its latest revisions (ATM-1245), where the store keeps its history
    #[serde(skip_serializing_if = "Option::is_none")]
    history: Option<&'a TaskRevisions>,
}

/// How many of a task's latest revisions `atm task details` lists unless asked for another number
const SHOWN_REVISIONS: NonZeroU32 = NonZeroU32::new(5).unwrap();

fn details(
    ids: &[TaskId],
    history: Option<NonZeroU32>,
    ctx: Context,
    folder: &mut WorkingFolder,
) -> Result<()> {
    let project = folder.project()?;
    let views = show_tasks(project, ids)?;
    let limit = history.unwrap_or(SHOWN_REVISIONS);
    let histories = ids
        .iter()
        .map(|id| task_history(project, id, limit))
        .collect::<Result<Vec<_>>>()?;
    if ctx.json {
        let tasks: Vec<ShownTask> = views
            .iter()
            .zip(&histories)
            .map(|(v, history)| ShownTask {
                task: &v.task,
                archived: v.archived,
                commit_location: v.commit_location.as_ref(),
                threads: v.task.threads(),
                made_into: &v.made_into,
                history: history.as_ref(),
            })
            .collect();
        print_json(&tasks);
    } else {
        let palette = crate::output::Palette::of_record(project.store().record()?);
        let rendered: Vec<String> = views
            .iter()
            .zip(&histories)
            .map(|(v, revisions)| {
                let mut text = render_task(v, &palette);
                match revisions {
                    Some(revisions) => text.push_str(&revision_lines(revisions).join("\n")),
                    // Asked for, on a store that keeps none: said plainly
                    None if history.is_some() => {
                        text.push_str("\n\n  ");
                        text.push_str(NO_HISTORY);
                    }
                    None => {}
                }
                text
            })
            .collect();
        say!(project, "{}", rendered.join("\n\n"));
    }
    Ok(())
}

/// What `atm task details --history` says on a project whose store keeps no history
const NO_HISTORY: &str =
    "no history: this project's store keeps none (a project on sidedb keeps each task's)";

/// A task's revisions as text (ATM-1245): a line each, newest first, when, who and the fields it changed, then a hint
/// when older ones are left out.
fn revision_lines(revisions: &TaskRevisions) -> Vec<String> {
    use crate::output::{DIM, HEADING, paint};
    let mut lines = vec![String::new(), paint(HEADING, "  history")];
    if revisions.revisions.is_empty() {
        lines.push(format!("    {}", paint(DIM, "none")));
    }
    for revision in &revisions.revisions {
        let at = revision
            .at
            .map_or_else(|| "None".to_string(), |at| at.to_string());
        let by = revision
            .author
            .as_ref()
            .map_or_else(|| "someone".to_string(), ToString::to_string);
        let changed = revision.changed.as_ref().map_or_else(
            || "fields unknown".to_string(),
            |fields| {
                fields
                    .iter()
                    .map(RevisionField::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            },
        );
        lines.push(format!("    {}  {by}  {changed}", paint(DIM, &at)));
    }
    if revisions.more {
        lines.push(format!(
            "    {}",
            paint(DIM, "older revisions left out: --history <N> lists more")
        ));
    }
    if revisions.trimmed {
        lines.push(format!(
            "    {}",
            paint(
                DIM,
                "the history was trimmed: what came before is kept as the task, not as revisions"
            )
        ));
    }
    lines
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
    let labels: Vec<&atm_common::Label> = task.labels().collect();
    if !labels.is_empty() {
        fields.push(("labels", vec![super::joined(&labels, ", ")]));
    }
    if !view.dependencies.is_empty() {
        let deps: Vec<String> = view
            .dependencies
            .iter()
            .map(|d| match &d.status {
                None => format!("{} (missing)", d.id),
                Some(status) => format!(
                    "{} ({status}{})",
                    d.id,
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
    // `from`, read from both ends (docs/inbox-as-tasks-design.md §4.2)
    if !view.made_from.is_empty() {
        fields.push(("made from", view.made_from.clone()));
    }
    if !view.made_into.is_empty() {
        fields.push(("made into", view.made_into.clone()));
    }
    if let Some(project) = task.from_project() {
        fields.push(("from project", vec![project.to_string()]));
    }
    let listed = |items: Vec<&str>| items.into_iter().map(String::from).collect::<Vec<_>>();
    for (title, items) in [
        ("requirements", listed(task.requirements().collect())),
        ("use cases", listed(task.use_cases().collect())),
        (
            "files",
            task.files().iter().map(ToString::to_string).collect(),
        ),
    ] {
        if !items.is_empty() {
            fields.push((title, items));
        }
    }
    fields.extend(who(view));
    if let Some(commit) = task.commit() {
        fields.push(("commit", vec![commit.to_string()]));
    }
    if let Some(location) = &view.commit_location {
        fields.push(("work", vec![work_line(location, task)]));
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
    lines.extend(conversation(task));
    lines.join("\n")
}

/// Its conversation's threads, each with its state, then its comments (docs/inbox-as-tasks-design.md §4.1).
fn conversation(task: &atm_common::Task) -> Vec<String> {
    use crate::output::{DIM, HEADING, paint, width, wrap};
    let threads = task.threads();
    if threads.is_empty() {
        return Vec::new();
    }
    let mut lines = vec![String::new(), paint(HEADING, "  conversation")];
    for thread in &threads {
        let state = match (thread.issue, thread.open, thread.waiting_on) {
            (false, _, _) => "discussion".to_string(),
            (true, true, Some(atm_common::task::WaitingOn::Requester)) => {
                "open issue, waiting on the requester".to_string()
            }
            (true, true, _) => "open issue".to_string(),
            (true, false, _) => format!(
                "resolved{}",
                thread
                    .resolved_by
                    .as_deref()
                    .map_or_else(String::new, |by| format!(" by {by}"))
            ),
        };
        lines.push(format!("    {}  {}", thread.id, paint(DIM, &state)));
        for comment in &thread.comments {
            let at = comment
                .at()
                .map_or_else(|| "None".into(), |at| at.to_string());
            let by = comment
                .by()
                .filter(|b| !b.is_empty())
                .map_or_else(String::new, |b| format!("  {b}"));
            let from = comment
                .from_project()
                .map_or_else(String::new, |p| format!(" (from {p})"));
            let id = comment
                .id()
                .map_or("None", atm_common::task::CommentId::as_str);
            lines.push(format!(
                "      {id}  {}",
                paint(DIM, &format!("{at}{by}{from}"))
            ));
            for line in comment.text().unwrap_or("None").lines() {
                lines.extend(wrap(&format!("        {line}"), width()));
            }
        }
    }
    lines
}

/// Where its work is, in a line (ATM-1165): on a branch or in the base, its pull request as recorded, its release.
fn work_line(location: &CommitLocation, task: &atm_common::Task) -> String {
    let base = &location.base;
    let mut parts = vec![if location.in_base {
        format!("in {base}")
    } else {
        match &location.branch {
            Some(branch) => format!("on {branch}, not in {base} yet"),
            None => format!("on no branch, not in {base}"),
        }
    }];
    if let Some(pr) = task.pull_request() {
        let state = if task.is_merged() { "merged" } else { "open" };
        parts.push(format!("PR #{} {state}", pr.number()));
    }
    if let Some(release) = &location.release {
        parts.push(format!("released in {release}"));
    }
    parts.join(" · ")
}

/// The task's first two lines: its ID and name, bold, then its status, sprint, type and priority.
fn heading(view: &TaskDetails, palette: &crate::output::Palette) -> Vec<String> {
    use crate::output::{HEADING, paint};
    let task = &view.task;
    // A field the task doesn't have reads `None`
    let status = task.status().map_or("None", StatusId::as_str).to_string();
    let mut header = vec![
        paint(palette.status(&status), &status),
        task.sprint()
            .map_or("backlog", SprintId::as_str)
            .to_string(),
    ];
    // A task from the archive says so (found in T-277, T-353)
    if view.archived {
        header.push("archived".into());
    }
    header.push(task.task_type().map_or("None", TypeId::as_str).to_string());
    let priority = view.priority.as_str();
    header.push(paint(palette.priority(priority), priority));
    vec![
        paint(
            HEADING,
            &format!(
                "{}  {}",
                // Its key (`~` while provisional) with task keys, else its ID (ADR-007 §1)
                atm_common::keys::label_of(task),
                task.name().unwrap_or_default()
            ),
        ),
        format!("  {}", header.join(" · ")),
    ]
}

/// When it was created, started, sent for review and completed, and by whom: a field each. A start and a done name
/// the person too (ATM-900), by name, when it isn't who ran it.
fn who(view: &TaskDetails) -> Vec<(&'static str, Vec<String>)> {
    let task = &view.task;
    let started_by = view.started_by.as_ref();
    [
        ("created", task.created_at(), task.created_by(), None),
        (
            "started",
            task.started_at(),
            started_by,
            task.started_by_person(),
        ),
        ("review requested", task.review_requested_at(), None, None),
        (
            "completed",
            task.completed_at(),
            task.completed_by(),
            task.completed_by_person(),
        ),
    ]
    .into_iter()
    .filter_map(|(what, at, by, person)| {
        let at = at?;
        let by = by.map(ToString::to_string).filter(|by| !by.is_empty());
        let person = person
            .map(atm_common::Person::name)
            .filter(|name| by.as_deref() != Some(*name));
        let by = match (by, person) {
            (Some(by), Some(person)) => format!(" by {by} ({person})"),
            (Some(by), None) => format!(" by {by}"),
            (None, Some(person)) => format!(" by {person}"),
            (None, None) => String::new(),
        };
        Some((what, vec![format!("{at}{by}")]))
    })
    .collect()
}

/// The description, indented (wrapped on a terminal), then the notes (or, in files from before notes, the last
/// failure).
fn description_and_notes(task: &atm_common::Task) -> Vec<String> {
    use crate::output::{DIM, HEADING, paint, width, wrap};
    let mut lines = Vec::new();
    let description = task.description().unwrap_or_default().trim();
    if !description.is_empty() {
        lines.extend([String::new(), paint(HEADING, "  description")]);
        for line in description.lines() {
            lines.extend(wrap(&format!("    {line}"), width()));
        }
    }
    if task.notes().next().is_some() {
        lines.extend([String::new(), paint(HEADING, "  notes")]);
        for note in task.notes() {
            // A field the note doesn't have reads `None`
            let at = note.at().map_or_else(|| "None".into(), |at| at.to_string());
            let kind = note.kind().map_or("None", NoteKind::as_str);
            let by = note
                .by()
                .filter(|b| !b.is_empty())
                .map_or_else(String::new, |b| format!("  {b}"));
            lines.push(format!(
                "    {}  {kind}{}",
                paint(DIM, &at),
                paint(DIM, &by)
            ));
            for line in note.text().unwrap_or("None").lines() {
                lines.extend(wrap(&format!("      {line}"), width()));
            }
        }
    } else if let Some(failure) = task.last_failure() {
        lines.push(String::new());
        lines.push(format!(
            "  last failure: {}: {}",
            failure
                .at()
                .map_or_else(|| "None".to_owned(), |at| at.to_string()),
            failure.reason().unwrap_or("None")
        ));
    }
    lines
}

mod add;
mod conversation;
mod edit;
mod review;
pub(crate) mod state;

#[cfg(test)]
mod tests;
