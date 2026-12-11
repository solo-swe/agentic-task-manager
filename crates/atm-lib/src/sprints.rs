//! Sprints and the backlog (the Python atm's `lib/sprints.py`; docs/sprints-and-releases-design.md §3.1): list, add,
//! edit, start, close and delete sprints (`meta.sprints`), move tasks between sprints and the backlog, list the
//! backlog. Each write is one store change; a task's sprint changes only through `Task::set_sprint`, which keeps its
//! history.

use atm_common::py::{py_repr, repr_str};
use atm_common::sprint_names::generate_sprint_name;
use atm_common::task::HistoryEntry;
use atm_common::vocabulary::MAX_SPRINT_NAME;
use atm_common::{
    Actor, CoordinationRecord, Date, Error, FieldChange, Instant, Kind, KindCounts, ProjectRecord,
    ReleaseId, Result, Sprint, SprintId, SprintReport, SprintState, StatusId, Task, TaskId,
    Vocabulary,
};
use atm_db::working::ChangeData;
use serde::Serialize;
use serde_json::json;

use crate::edit::{open_sprint, sprint_named};
use crate::project::Project;

mod views;
pub(crate) use views::planned_vocabulary;
pub use views::{
    SprintDeadline, SprintDetails, SprintProgress, SprintView, SprintViews, TaskSprint,
    sprint_views, task_sprints,
};

/// Where `atm sprint close --carry-to`, `sprint delete --move-to` and `sprint move --to` send tasks: a sprint, or one
/// of the words atm takes for itself (no sprint is named by one). Each option takes some of the words; a word it
/// doesn't take names a sprint there, as it always did (and so is refused as no open sprint).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SprintDestination {
    /// Out of any sprint (`backlog`).
    Backlog,
    /// A sprint made for them (`new`: `--carry-to` only).
    New,
    /// The active sprint (`active`: `sprint move --to` only).
    Active,
    /// The first planned sprint after the task's own (`next`: `sprint move --to` only).
    Next,
    /// The sprint of that name, in any case.
    Sprint(SprintId),
}

/// The words `atm sprint close --carry-to` takes.
pub const CARRY_TO_WORDS: &[SprintDestination] =
    &[SprintDestination::Backlog, SprintDestination::New];
/// The words `atm sprint delete --move-to` takes.
pub const MOVE_TO_WORDS: &[SprintDestination] = &[SprintDestination::Backlog];
/// The words `atm sprint move --to` takes.
pub const MOVE_WORDS: &[SprintDestination] = &[
    SprintDestination::Backlog,
    SprintDestination::Active,
    SprintDestination::Next,
];

impl SprintDestination {
    /// The destination an option that takes `words` names: one of them, else a sprint's name (a word it doesn't take
    /// included).
    ///
    /// # Errors
    /// A text no sprint can be named (empty, too long, not shell-safe).
    pub fn parse(text: &str, words: &[Self]) -> Result<Self> {
        match words.iter().find(|w| w.to_string() == text) {
            Some(word) => Ok(word.clone()),
            None => Ok(Self::Sprint(SprintId::parse(text)?)),
        }
    }
}

/// The destination `text` names in `project`, as an option that takes `words` gives it: a text no sprint can be named
/// is no open sprint, said with the open sprints there are (as a sprint's name that isn't one is).
///
/// # Errors
/// A text that is neither one of the words nor a sprint's name; task data that can't be read.
pub fn sprint_destination(
    project: &Project,
    text: &str,
    words: &[SprintDestination],
) -> Result<SprintDestination> {
    match SprintDestination::parse(text, words) {
        Ok(destination) => Ok(destination),
        Err(_) => sprint_named(project, text).map(SprintDestination::Sprint),
    }
}

/// What is said when a destination is one of the words an option doesn't take (only a caller of the library can give
/// one: an option reads such a word as a sprint's name).
fn not_taken(option: &str, to: &SprintDestination) -> Error {
    invalid(format!("{option} doesn't take {to}"))
}

impl std::fmt::Display for SprintDestination {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Backlog => "backlog",
            Self::New => "new",
            Self::Active => "active",
            Self::Next => "next",
            Self::Sprint(name) => name.as_str(),
        })
    }
}

/// A refusal of what was asked (exit code 2).
fn invalid(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
}

/// No such sprint (exit code 2, as the Python atm's `NotFound(…, 2)`).
fn not_found(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
}

fn sprint_id(sprint: &Sprint) -> String {
    sprint.id().to_string()
}

fn is_finished(kind: Option<Kind>) -> bool {
    matches!(kind, Some(Kind::Done | Kind::Skipped))
}

/// "is" or "are", "it" or "them": the words for one task or several.
fn one_or_many<'a>(n: usize, one: &'a str, many: &'a str) -> &'a str {
    if n == 1 { one } else { many }
}

/// `now`'s (month, day, hour, minute) in the local time zone, for sprints named by the time.
fn local_time(now: Instant) -> (i64, i64, i64, i64) {
    let (_, month, day, hour, minute) = now.local_civil();
    (month, day, hour, minute)
}

/// A generated name for a new sprint at `now`, none of `taken`; `seed` (the project's `ATM_SEED`) makes it the same
/// every time, for atm's own tests.
fn new_name(vocab: &Vocabulary, taken: &[String], now: Instant, seed: Option<&str>) -> String {
    generate_sprint_name(vocab.sprint_names, taken, local_time(now), seed)
}

/// A sprint as `atm sprint list` gives it: the sprint and its tasks (both files), counted by kind, with how many wait
/// for the sprint review. `tasks` counts those whose status has a kind, as `by_kind` does.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SprintOverview {
    #[serde(flatten)]
    pub sprint: SprintDetails,
    pub tasks: usize,
    pub by_kind: KindCounts,
    pub review_pending: usize,
}

fn sprint_overview(
    vocab: &Vocabulary,
    tasks: &[&Task],
    include_closed: bool,
) -> Vec<SprintOverview> {
    vocab
        .sprints
        .iter()
        .filter(|s| include_closed || s.state() != SprintState::Closed)
        .map(|s| {
            let own: Vec<&&Task> = tasks
                .iter()
                .filter(|task| vocab.sprint_id_of(task) == Some(s.id()))
                .collect();
            let by_kind: KindCounts = own.iter().filter_map(|task| task.kind(vocab)).collect();
            SprintOverview {
                sprint: SprintDetails::of(s.clone()),
                tasks: by_kind.total(),
                by_kind,
                review_pending: own
                    .iter()
                    .filter(|task| task.awaits_sprint_review())
                    .count(),
            }
        })
        .collect()
}

/// Every sprint name in use: the sprints, and the sprints tasks in either file name or named.
fn taken_names(vocab: &Vocabulary, record: &ProjectRecord, archived: &[Task]) -> Vec<String> {
    let mut names: Vec<String> = vocab.sprints.iter().map(sprint_id).collect();
    for task in record.tasks().iter().chain(archived) {
        names.extend(task.sprint().map(ToString::to_string));
        names.extend(
            task.sprint_history()
                .filter_map(|e| e.sprint().map(ToString::to_string)),
        );
    }
    names
}

/// What a person changes on a sprint, beside its name: each field kept, set or removed (`atm sprint add` and `edit`'s
/// options).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SprintEdit {
    /// What it is for.
    pub goal: FieldChange<String>,
    /// The release it delivers to: one of `meta.releases` (SR-2.2).
    pub release: FieldChange<ReleaseId>,
    /// The day it is due.
    pub due: FieldChange<Date>,
}

impl SprintEdit {
    /// The edit made on `sprint`, its release checked to be one of the project's first. Returns the names of the
    /// fields changed, in the task file's words.
    fn apply(self, sprint: &mut Sprint, vocab: &Vocabulary) -> Result<Vec<String>> {
        if let Some(release) = self.release.set_value() {
            vocab.known_release(release)?;
        }
        let changes = [
            ("goal", self.goal.apply(|goal| sprint.set_goal(goal))),
            (
                "release",
                self.release.apply(|release| sprint.set_release(release)),
            ),
            ("due", self.due.apply(|due| sprint.set_due(due))),
        ];
        Ok(changes
            .into_iter()
            .filter(|(_, changed)| *changed)
            .map(|(name, _)| name.to_string())
            .collect())
    }
}

/// Whether a task is in no sprint; a finished one only with `finished`.
fn in_backlog(vocab: &Vocabulary, task: &Task, finished: bool) -> bool {
    task.sprint().is_none() && (finished || !task.is_finished(vocab))
}

/// The sprints with their counts, the backlog's size, and whether the project has sprints at all.
#[derive(Debug, Clone)]
pub struct SprintList {
    /// The sprints in order (the closed ones only when asked), with their task counts.
    pub sprints: Vec<SprintOverview>,
    /// How many unfinished tasks are in no sprint.
    pub backlog: usize,
    /// Whether the project has any sprint, closed ones included.
    pub has_sprints: bool,
}

/// `atm sprint list`: the sprints in order with their task counts (tasks.json and the archive).
///
/// # Errors
/// A task file that can't be read.
pub fn list_sprints(project: &Project, include_closed: bool) -> Result<SprintList> {
    let store = project.store();
    let vocab = store.vocabulary()?;
    let mut tasks = store.list_tasks()?;
    let current = tasks.len();
    tasks.extend(store.list_archived()?);
    Ok(SprintList {
        sprints: sprint_overview(vocab, &tasks, include_closed),
        backlog: tasks[..current]
            .iter()
            .filter(|t| in_backlog(vocab, t, false))
            .count(),
        has_sprints: !vocab.sprints.is_empty(),
    })
}

/// `atm sprint backlog`: the tasks in no sprint (the finished ones too with `finished`), with the vocabularies.
///
/// # Errors
/// A task file that can't be read.
pub fn backlog_tasks(project: &Project, finished: bool) -> Result<(Vec<Task>, Vocabulary)> {
    let store = project.store();
    let vocab = store.vocabulary()?;
    let tasks = store
        .list_tasks()?
        .into_iter()
        .filter(|t| in_backlog(vocab, t, finished))
        .cloned()
        .collect();
    Ok((tasks, vocab.clone()))
}

/// The place among the project's sprints of the one called `name`, or an error naming the sprints.
fn sprint_place(vocab: &Vocabulary, name: &SprintId) -> Result<usize> {
    let name = name.as_str();
    vocab
        .sprints
        .iter()
        .position(|s| s.is_named(name))
        .ok_or_else(|| {
            let ids: Vec<String> = vocab.sprints.iter().map(sprint_id).collect();
            let known = if ids.is_empty() {
                "none yet: atm sprint add".to_string()
            } else {
                ids.join(", ")
            };
            not_found(format!(
                "no sprint {}; the sprints: {known}",
                repr_str(name)
            ))
        })
}

/// Store the change's sprints, and check the project's settings as they are now.
fn store_sprints(work: &mut ChangeData, sprints: &[Sprint]) -> Result<()> {
    work.record.set_sprints(sprints);
    Vocabulary::of_record(&work.record)?;
    Ok(())
}

/// A name for a new sprint: the one given, else one generated at `now` ([`new_name`], with `seed`); refused when
/// taken or not one a sprint may have.
fn checked_name(
    vocab: &Vocabulary,
    given: Option<&SprintId>,
    taken: impl FnOnce() -> Vec<String>,
    now: Instant,
    seed: Option<&str>,
) -> Result<SprintId> {
    let name = match given {
        Some(name) => name.as_str().to_string(),
        None => new_name(vocab, &taken(), now, seed),
    };
    if let Some(existing) = SprintId::parse(&name)
        .ok()
        .and_then(|name| vocab.find_sprint(&name))
    {
        return Err(invalid(format!(
            "there is already a sprint {}",
            py_repr(&json!(sprint_id(existing)))
        )));
    }
    usable_name(&name)?;
    SprintId::parse(&name)
}

/// A name a person gave a sprint (`atm sprint add`, `rename`, `close --name`), trimmed and checked: the edge's parser.
///
/// # Errors
/// An empty name, one too long or not shell-safe, or a word atm takes for itself.
pub fn sprint_name(text: &str) -> Result<SprintId> {
    let name = atm_common::py::strip(text);
    if name.is_empty() {
        return Err(invalid("a sprint needs a name"));
    }
    usable_name(name)?;
    SprintId::parse(name)
}

/// A new name for a sprint, checked (ATM-665): at most [`MAX_SPRINT_NAME`] characters, shell-safe, and none of the
/// words the loop and `sprint move --to` take (`backlog`, `new`, `active`, `next`), which the sprint could never be
/// named by.
fn usable_name(name: &str) -> Result<()> {
    if name.chars().count() > MAX_SPRINT_NAME {
        return Err(invalid(format!(
            "a sprint name is at most {MAX_SPRINT_NAME} characters"
        )));
    }
    if let Some(problem) = atm_common::vocabulary::sprint_name_problem(name) {
        return Err(invalid(problem));
    }
    if atm_common::vocabulary::reserved_sprint_name(name) {
        return Err(invalid(format!(
            "{} is a word atm takes for itself ({}): name the sprint otherwise",
            repr_str(name),
            atm_common::vocabulary::RESERVED_SPRINT_NAMES.join(", ")
        )));
    }
    Ok(())
}

/// `atm sprint add`: a planned sprint, named `name` (generated without one), after the sprint `after` (default: last),
/// with its goal, release and due date (`edit`). Returns the sprint.
///
/// # Errors
/// A name taken or too long, an unknown release or `after`.
pub fn add_sprint(
    project: &mut Project,
    name: Option<&SprintId>,
    edit: &SprintEdit,
    after: Option<&SprintId>,
) -> Result<Sprint> {
    let now = project.now();
    let seed = project.var("ATM_SEED");
    project.change(|work: &mut ChangeData| {
        let vocab = Vocabulary::of_record(&work.record)?;
        let archived = work.archive()?.tasks().to_vec();
        let sprint_name = checked_name(
            &vocab,
            name,
            || taken_names(&vocab, &work.record, &archived),
            now,
            seed.as_deref(),
        )?;
        let mut sprint = Sprint::planned(sprint_name);
        edit.clone().apply(&mut sprint, &vocab)?;
        let mut sprints = vocab.sprints.clone();
        let mut position = sprints.len();
        if let Some(after) = after {
            let Some(previous) = sprints.iter().position(|s| s.is_named(after.as_str())) else {
                return Err(not_found(format!(
                    "no sprint {} to add it after",
                    repr_str(after.as_str())
                )));
            };
            position = previous + 1;
        }
        sprints.insert(position, sprint.clone());
        store_sprints(work, &sprints)?;
        Ok(sprint)
    })
}

/// `atm sprint edit`: a sprint's goal, release or due date, each kept, set or removed (`edit`). Returns the sprint and
/// the fields changed.
///
/// # Errors
/// An unknown sprint or release.
pub fn edit_sprint(
    project: &mut Project,
    name: &SprintId,
    edit: &SprintEdit,
) -> Result<(Sprint, Vec<String>)> {
    project.change(|work: &mut ChangeData| {
        let vocab = Vocabulary::of_record(&work.record)?;
        let at = sprint_place(&vocab, name)?;
        let mut sprints = vocab.sprints.clone();
        let changed = edit.clone().apply(&mut sprints[at], &vocab)?;
        if !changed.is_empty() {
            store_sprints(work, &sprints)?;
        }
        Ok((sprints.swap_remove(at), changed))
    })
}

/// What a sprint's rename changed: its names, and how many tasks and sprint reports follow it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SprintRename {
    /// Its name before.
    pub from: SprintId,
    /// Its name now.
    pub to: SprintId,
    /// The tasks in tasks.json that name it (their sprint or their history).
    pub tasks: usize,
    /// The archived tasks that name it.
    pub archived: usize,
    /// The other sprints whose report carried tasks to it.
    pub reports: usize,
}

/// A task's sprint and its history entries named `from` take the name `to`; whether any did.
fn rename_in_task(task: &mut Task, from: &SprintId, to: &SprintId) -> bool {
    task.rename_sprint(from, to)
}

/// `atm sprint rename` (T-496): a sprint's name, in any state; every task that names it (in tasks.json and the
/// archive, its sprint and its history) and the reports that carried tasks to it follow. A task's `updated_at` stays:
/// the rename is the sprint's, not a change to the task.
///
/// # Errors
/// An unknown sprint; a name a sprint can't have (a word atm takes), or one another sprint has or had (a task's history
/// names it).
pub fn rename_sprint(
    project: &mut Project,
    name: &SprintId,
    new: &SprintId,
) -> Result<SprintRename> {
    project.change(|work: &mut ChangeData| {
        let vocab = Vocabulary::of_record(&work.record)?;
        let at = sprint_place(&vocab, name)?;
        let mut sprints = vocab.sprints.clone();
        let from_id = sprints[at].id().clone();
        let from = sprint_id(&sprints[at]);
        let to = new.as_str();
        usable_name(to)?;
        if to == from {
            return Err(invalid(format!(
                "the sprint is already called {}",
                repr_str(&from)
            )));
        }
        let archived = work.archive()?.tasks().to_vec();
        // Another sprint's name, or one tasks' histories keep from a sprint deleted since: their records would merge
        let same_sprint = |n: &str| n.to_lowercase() == from.to_lowercase();
        if let Some(taken) = taken_names(&vocab, &work.record, &archived)
            .into_iter()
            .find(|n| n.to_lowercase() == to.to_lowercase() && !same_sprint(n))
        {
            return Err(invalid(format!(
                "there is already a sprint {} (or tasks' history names one)",
                repr_str(&taken)
            )));
        }
        sprints[at].rename(new.clone());
        let tasks = work
            .tasks()
            .iter_mut()
            .map(|t| rename_in_task(t, &from_id, new))
            .filter(|changed| *changed)
            .count();
        let mut reports = 0;
        for sprint in &mut sprints {
            if sprint.carried_to().is_some_and(same_sprint) {
                sprint.rename_carried_to(to);
                reports += 1;
            }
        }
        let archived = work
            .archive()?
            .tasks_mut()
            .iter_mut()
            .map(|t| rename_in_task(t, &from_id, new))
            .filter(|changed| *changed)
            .count();
        store_sprints(work, &sprints)?;
        Ok(SprintRename {
            from: from_id,
            to: new.clone(),
            tasks,
            archived,
            reports,
        })
    })
}

/// `atm sprint start`: make a planned sprint the active one (one at a time). Returns the sprint.
///
/// # Errors
/// An unknown sprint, a closed or active one, another sprint active.
pub fn start_sprint(project: &mut Project, name: &SprintId) -> Result<Sprint> {
    let stamp = project.now();
    project.change(|work: &mut ChangeData| {
        let vocab = Vocabulary::of_record(&work.record)?;
        let at = sprint_place(&vocab, name)?;
        let mut sprints = vocab.sprints.clone();
        let sprint = &mut sprints[at];
        match sprint.state() {
            SprintState::Closed => {
                return Err(invalid(format!(
                    "the sprint {} is closed; closed sprints aren't started again",
                    repr_str(sprint.id().as_str())
                )));
            }
            SprintState::Active => {
                return Err(invalid(format!(
                    "the sprint {} is already active",
                    repr_str(sprint.id().as_str())
                )));
            }
            SprintState::Planned => {}
        }
        if let Some(active) = vocab.active_sprint() {
            return Err(invalid(format!(
                "the sprint {} is active; close it first (one active sprint at a time)",
                repr_str(active.id().as_str())
            )));
        }
        sprint.start(stamp);
        work.record.set_sprints(&sprints);
        Ok(sprints.swap_remove(at))
    })
}

/// Whether the task is in the sprint (names compare case-insensitively).
fn in_sprint(task: &Task, id: &SprintId) -> bool {
    task.sprint().is_some_and(|s| s.is_named(id.as_str()))
}

/// The task's history entries for the sprint.
fn history_in<'t>(task: &'t Task, id: &SprintId) -> Vec<&'t HistoryEntry> {
    task.sprint_history()
        .filter(|e| e.sprint().is_some_and(|s| s.is_named(id.as_str())))
        .collect()
}

/// Whether the task joined the sprint after it started: its last history entry for it begins after the start (SR-2.5).
fn added_mid_sprint(task: &Task, sprint: &Sprint) -> bool {
    let entries = history_in(task, sprint.id());
    let start = sprint.started_at();
    match (entries.last(), start) {
        (Some(last), Some(start)) => last.from().is_some_and(|from| from > start),
        _ => false,
    }
}

/// What a sprint's close did: the sprint (with its report), the sprint created for the carried tasks, where they went
/// (`None`: the backlog), and whether it was the active one.
#[derive(Debug, Clone)]
pub struct SprintClosure {
    /// The sprint, closed, with its report.
    pub sprint: Sprint,
    /// What closing it recorded.
    pub report: SprintReport,
    /// The new sprint the unfinished tasks went to, with `--carry-to new`.
    pub created: Option<Sprint>,
    /// Where the unfinished tasks went; none for the backlog.
    pub target: Option<SprintId>,
    /// Whether the sprint was the active one.
    pub was_active: bool,
}

/// A task's ID as messages and a sprint's report write it: empty for a task without one.
fn id_text(task: &Task) -> String {
    task.id().map(ToString::to_string).unwrap_or_default()
}

fn task_ids_of(tasks: &[usize], record: &ProjectRecord) -> Vec<String> {
    tasks.iter().map(|i| id_text(&record.tasks()[*i])).collect()
}

fn indices_in_sprint(record: &ProjectRecord, id: &SprintId) -> Vec<usize> {
    record
        .tasks()
        .iter()
        .enumerate()
        .filter(|(_, t)| in_sprint(t, id))
        .map(|(i, _)| i)
        .collect()
}

fn move_task(
    record: &mut ProjectRecord,
    at: usize,
    target: Option<&SprintId>,
    actor: Option<&Actor>,
    stamp: Instant,
    always_touch: bool,
) -> bool {
    let task = &mut record.tasks_mut()[at];
    let moved = task.set_sprint(target, stamp);
    if moved || always_touch {
        task.touch(actor, stamp);
    }
    moved
}

/// `atm sprint close` (SR-4.3): the unfinished tasks go to `carry_to` (a sprint, `new`, named `new_name`, or
/// `backlog`), keeping their status and history (SR-4.5); the sprint gets `end` and its report {done, carried, added,
/// to}; with `reviewed` its batch tasks are marked reviewed (SR-4.4). `active` and `next` aren't words `--carry-to`
/// takes: they name a sprint, as any other text.
///
/// # Errors
/// An unknown or closed sprint, a task in it in progress, batch tasks not reviewed, unfinished tasks and no
/// `carry_to`, a target that can't take them.
#[allow(clippy::too_many_lines)] // reason: one step per rule, in the order the Python close_sprint checks them
pub fn close_sprint(
    project: &mut Project,
    name: &SprintId,
    carry_to: Option<&SprintDestination>,
    new_sprint: Option<&SprintId>,
    reviewed: bool,
) -> Result<SprintClosure> {
    let actor = project.actor().cloned();
    let when = project.now();
    let seed = project.var("ATM_SEED");
    project.change(|work: &mut ChangeData| {
        let vocab = Vocabulary::of_record(&work.record)?;
        let archived = work.archive()?.tasks().to_vec();
        let at = sprint_place(&vocab, name)?;
        let mut sprints = vocab.sprints.clone();
        let sprint = sprints[at].clone();
        let id = sprint.id().clone();
        if sprint.state() == SprintState::Closed {
            return Err(invalid(format!("the sprint {} is already closed", repr_str(id.as_str()))));
        }
        let record = &work.record;
        let kind = |t: &Task| t.kind(&vocab);
        let own = indices_in_sprint(record, &id);
        let own_archived: Vec<&Task> = archived.iter().filter(|t| in_sprint(t, &id)).collect();
        let task = |i: &usize| &record.tasks()[*i];
        let claimed: Vec<usize> = own
            .iter()
            .copied()
            .filter(|i| worked_on(task(i), kind(task(i)), &work.coordination, when))
            .collect();
        if !claimed.is_empty() {
            let n = claimed.len();
            return Err(invalid(format!(
                "{} {} in progress: finish or release {} before closing the sprint",
                task_ids_of(&claimed, record).join(", "),
                one_or_many(n, "is", "are"),
                one_or_many(n, "it", "them")
            )));
        }
        // Batch tasks wait for the end-of-sprint review (SR-4.4): /atm-close-sprint reviews them, then --reviewed
        let pending: Vec<usize> = own
            .iter()
            .copied()
            .filter(|i| task(i).awaits_sprint_review())
            .collect();
        if !pending.is_empty() && !reviewed {
            let n = pending.len();
            return Err(invalid(format!(
                "{} {} for the end-of-sprint review: review {} with the user (/atm-close-sprint), then close with --reviewed",
                task_ids_of(&pending, record).join(", "),
                one_or_many(n, "waits", "wait"),
                one_or_many(n, "it", "them")
            )));
        }
        let unfinished: Vec<usize> = own.iter().copied().filter(|i| !is_finished(kind(task(i)))).collect();
        if !unfinished.is_empty() && carry_to.is_none() {
            let n = unfinished.len();
            return Err(invalid(format!(
                "{} {}n't finished: say where {} with --carry-to <sprint>, new or backlog",
                task_ids_of(&unfinished, record).join(", "),
                one_or_many(n, "is", "are"),
                one_or_many(n, "it goes", "they go")
            )));
        }
        let done: Vec<String> = own
            .iter()
            .map(task)
            .chain(own_archived.iter().copied())
            .filter(|t| kind(t) == Some(Kind::Done))
            .map(id_text)
            .collect();
        let added: Vec<String> = own
            .iter()
            .map(task)
            .chain(own_archived.iter().copied())
            .filter(|t| added_mid_sprint(t, &sprint))
            .map(id_text)
            .collect();
        let mut report = SprintReport::new(done, task_ids_of(&unfinished, record), added, None);
        let (mut target, mut created) = (None, None);
        if let Some(to) = carry_to.filter(|_| !unfinished.is_empty()) {
            if new_sprint.is_some() && *to != SprintDestination::New {
                return Err(invalid("--name names a new sprint: use it with --carry-to new"));
            }
            match to {
                SprintDestination::Backlog => {}
                SprintDestination::New => {
                    let taken = taken_names(&vocab, record, &archived);
                    let fresh =
                        checked_name(&vocab, new_sprint, || taken, when, seed.as_deref())?;
                    let new = Sprint::planned(fresh.clone());
                    created = Some(new.clone());
                    sprints.insert(at + 1, new);
                    target = Some(fresh);
                }
                SprintDestination::Active | SprintDestination::Next => {
                    return Err(not_taken("--carry-to", to));
                }
                SprintDestination::Sprint(name) => {
                    let to = open_sprint(&vocab, name)?;
                    if to == id {
                        return Err(invalid(format!(
                            "the tasks can't be carried to the sprint that is closing ({})",
                            repr_str(id.as_str())
                        )));
                    }
                    target = Some(to);
                }
            }
            report.to = Some(target.as_ref().map_or_else(|| "backlog".into(), ToString::to_string));
        }
        for i in &unfinished {
            move_task(&mut work.record, *i, target.as_ref(), actor.as_ref(), when, true);
        }
        for i in &pending {
            let task = &mut work.tasks()[*i];
            task.pass_sprint_review();
            task.touch(actor.as_ref(), when);
        }
        // The new sprint, if any, came after the closing one: its position didn't change
        let was_active = sprint.state() == SprintState::Active;
        sprints[at].close(when, &report);
        let closed = sprints[at].clone();
        store_sprints(work, &sprints)?;
        Ok(SprintClosure { sprint: closed, report, created, target, was_active })
    })
}

/// What a sprint's deletion did: the sprint, its state, the tasks moved and where (`None`: the backlog).
#[derive(Debug, Clone)]
pub struct SprintDeletion {
    /// The deleted sprint.
    pub sprint: Sprint,
    /// Its state when it was deleted.
    pub state: SprintState,
    /// The tasks moved out of it (none for one without an ID).
    pub moved: Vec<Option<TaskId>>,
    /// Where they went; none for the backlog.
    pub target: Option<SprintId>,
}

/// `atm sprint delete` (T-339): a sprint created by mistake. An empty one (no task in it, none ever) goes at once,
/// whatever its state; an open one's unfinished tasks go to `move_to` (the backlog by default); one that tasks finished
/// in or moved on from needs `force` when open, and a closed one with any history stays (its record and report).
/// `new`, `active` and `next` aren't words `--move-to` takes: they name a sprint, as any other text.
///
/// # Errors
/// An unknown sprint, a task in it in progress, a history without `force` (or a closed sprint's), a target that can't
/// take its tasks.
pub fn delete_sprint(
    project: &mut Project,
    name: &SprintId,
    move_to: Option<&SprintDestination>,
    force: bool,
) -> Result<SprintDeletion> {
    let actor = project.actor().cloned();
    let when = project.now();
    project.change(|work: &mut ChangeData| {
        let vocab = Vocabulary::of_record(&work.record)?;
        let archived = work.archive()?.tasks().to_vec();
        let at = sprint_place(&vocab, name)?;
        let mut sprints = vocab.sprints.clone();
        let sprint = sprints[at].clone();
        let id = sprint.id().clone();
        let state = sprint.state();
        let record = &work.record;
        let kind = |t: &Task| t.kind(&vocab);
        let task = |i: &usize| &record.tasks()[*i];
        let own = indices_in_sprint(record, &id);
        let claimed: Vec<usize> = own
            .iter()
            .copied()
            .filter(|i| worked_on(task(i), kind(task(i)), &work.coordination, when))
            .collect();
        if !claimed.is_empty() {
            let n = claimed.len();
            return Err(invalid(format!(
                "{} {} in progress: finish or release {} before deleting the sprint",
                task_ids_of(&claimed, record).join(", "),
                one_or_many(n, "is", "are"),
                one_or_many(n, "it", "them")
            )));
        }
        let unfinished: Vec<usize> = own.iter().copied().filter(|i| !is_finished(kind(task(i)))).collect();
        // Its history: tasks that finished in it (archived ones too), or were in it and moved on
        let mut history: Vec<String> =
            task_ids_of(&own.iter().copied().filter(|i| !unfinished.contains(i)).collect::<Vec<_>>(), record);
        let id_or_none = |t: &Task| t.id().map_or_else(|| "None".into(), ToString::to_string);
        history.extend(archived.iter().filter(|t| in_sprint(t, &id)).map(id_or_none));
        let all = record.tasks().iter().chain(&archived);
        history.extend(
            all.filter(|t| !in_sprint(t, &id) && !history_in(t, &id).is_empty())
                .map(id_or_none),
        );
        if !history.is_empty() && state == SprintState::Closed {
            return Err(invalid(format!(
                "the sprint {} is closed and had tasks ({}): its record and report stay; only an empty sprint can be deleted",
                repr_str(id.as_str()),
                history.join(", ")
            )));
        }
        if !history.is_empty() && !force {
            return Err(invalid(format!(
                "tasks finished in the sprint {} or moved on from it ({}): delete it with --force to drop that record (its tasks go to --move-to, the backlog by default)",
                repr_str(id.as_str()),
                history.join(", ")
            )));
        }
        let target = match move_to {
            None | Some(SprintDestination::Backlog) => None,
            Some(SprintDestination::Sprint(name)) => Some(open_sprint(&vocab, name)?),
            Some(word) => return Err(not_taken("--move-to", word)),
        };
        if target.as_ref().is_some_and(|t| t.is_named(id.as_str())) {
            return Err(invalid(format!(
                "the tasks can't move to the sprint being deleted ({})",
                repr_str(id.as_str())
            )));
        }
        // With --force, the finished tasks still in it move too, so no task names a sprint that is gone
        let moving = if force { own.clone() } else { unfinished };
        let moved = moving.iter().map(|i| record.tasks()[*i].id().cloned()).collect();
        for i in &moving {
            move_task(&mut work.record, *i, target.as_ref(), actor.as_ref(), when, true);
        }
        sprints.remove(at);
        store_sprints(work, &sprints)?;
        Ok(SprintDeletion { sprint, state, moved, target })
    })
}

/// The sprint (`None`, the backlog) `atm sprint move --to` means for the task. `new` isn't a word `--to` takes: it
/// names a sprint, as any other text.
fn move_target(
    vocab: &Vocabulary,
    task: &Task,
    to: &SprintDestination,
) -> Result<Option<SprintId>> {
    match to {
        SprintDestination::Backlog => Ok(None),
        SprintDestination::Active => vocab
            .active_sprint()
            .map(|s| Some(s.id().clone()))
            .ok_or_else(|| invalid("no sprint is active (atm sprint start <name>)")),
        SprintDestination::Next => {
            // The first planned sprint after the task's own (for a task in the backlog or a closed sprint: the first
            // planned sprint)
            let current = vocab.sprint_of(task);
            let start = current
                .and_then(|c| {
                    vocab
                        .sprints
                        .iter()
                        .position(|s| sprint_id(s) == sprint_id(c))
                })
                .map_or(0, |i| i + 1);
            vocab.sprints[start.min(vocab.sprints.len())..]
                .iter()
                .find(|s| s.state() == SprintState::Planned)
                .map(|s| Some(s.id().clone()))
                .ok_or_else(|| {
                    invalid(format!(
                        "{}: no planned sprint after {}; add one with atm sprint add [\"<name>\"]",
                        id_text(task),
                        current.map_or_else(|| "the active one".to_string(), sprint_id)
                    ))
                })
        }
        SprintDestination::Sprint(name) => open_sprint(vocab, name).map(Some),
        SprintDestination::New => Err(not_taken("--to", to)),
    }
}

/// Whether `task` is being worked on: in progress in this copy, or with a live claim in the coordination record, which every
/// worktree of the clone shares (ATM-668, audit L8: a task claimed in another worktree is still to do here).
fn worked_on(
    task: &Task,
    kind: Option<Kind>,
    coordination: &CoordinationRecord,
    now: Instant,
) -> bool {
    kind == Some(Kind::Active)
        || task
            .id()
            .and_then(|id| coordination.claim(id.as_str()))
            .is_some_and(|claim| claim.holder(now).is_some())
}

/// A task `atm sprint move` moved: from its sprint to another (`None`: the backlog).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskMove {
    pub id: Option<TaskId>,
    pub from: Option<SprintId>,
    pub to: Option<SprintId>,
}

/// `atm sprint move`: to-do, blocked or in-review tasks into a sprint, the next planned one, the active one, or the
/// backlog (claimed and finished tasks stay where they are), all or none.
///
/// # Errors
/// An unknown task, one in progress or finished, a target that can't take it.
pub fn move_tasks(
    project: &mut Project,
    ids: &[TaskId],
    to: &SprintDestination,
) -> Result<Vec<TaskMove>> {
    let actor = project.actor().cloned();
    let now = project.now();
    project.change(|work: &mut ChangeData| {
        let vocab = Vocabulary::of_record(&work.record)?;
        let mut plans: Vec<(usize, Option<SprintId>)> = Vec::new();
        for task_id in ids {
            let at = crate::lookup::task_at(work, task_id)?;
            let task = work.record.tasks()[at].clone();
            let kind = task.kind(&vocab);
            if worked_on(&task, kind, &work.coordination, now) {
                return Err(invalid(format!(
                    "{task_id} is in progress (claimed): it stays where the work is happening"
                )));
            }
            if let Some(Kind::Done | Kind::Skipped) = kind {
                return Err(invalid(format!(
                    "{task_id} is {}: finished work stays in the sprint it was done in",
                    task.status().map_or("None", StatusId::as_str)
                )));
            }
            plans.push((at, move_target(&vocab, &task, to)?));
        }
        Ok(plans
            .into_iter()
            .map(|(at, target)| {
                let from = work.record.tasks()[at].sprint().cloned();
                move_task(
                    &mut work.record,
                    at,
                    target.as_ref(),
                    actor.as_ref(),
                    now,
                    false,
                );
                let id = work.record.tasks()[at].id().cloned();
                TaskMove {
                    id,
                    from,
                    to: target,
                }
            })
            .collect())
    })
}

#[cfg(test)]
mod tests;
