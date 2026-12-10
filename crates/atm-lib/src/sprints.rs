//! Sprints and the backlog (the Python atm's `lib/sprints.py`; docs/sprints-and-releases-design.md §3.1): list, add,
//! edit, start, close and delete sprints (`meta.sprints`), move tasks between sprints and the backlog, list the
//! backlog. Each write is one store change; a task's sprint changes only through `set_sprint`, which keeps its history.

use atm_common::edits::{set_sprint, touch};
use atm_common::py::{py_repr, repr_str};
use atm_common::sprint_names::generate_sprint_name;
use atm_common::time::format_iso;
use atm_common::vocabulary::{MAX_SPRINT_NAME, is_date};
use atm_common::{
    Error, Kind, ProjectRecord, Result, Sprint, SprintField, SprintState, Task, Vocabulary,
};
use atm_db::working::ChangeData;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::edit::open_sprint;
use crate::project::Project;

mod views;
pub use views::{TaskSprint, sprint_views, task_sprints};
pub(crate) use views::{due_fields, planned_vocabulary};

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
fn local_time(now: i64) -> (i64, i64, i64, i64) {
    let (_, month, day, hour, minute) = atm_common::time::civil(atm_common::time::local_of(now));
    (month, day, hour, minute)
}

/// A generated name for a new sprint at `now`, none of `taken`; `seed` (the project's `ATM_SEED`) makes it the same
/// every time, for atm's own tests.
fn new_name(vocab: &Vocabulary, taken: &[String], now: i64, seed: Option<&str>) -> String {
    generate_sprint_name(&vocab.sprint_names, taken, local_time(now), seed)
}

/// A sprint with its task counts: `{…sprint, tasks, by_kind, review_pending}`.
fn sprint_overview(vocab: &Vocabulary, tasks: &[&Task], include_closed: bool) -> Vec<Value> {
    vocab
        .sprints
        .iter()
        .filter(|s| include_closed || s.state() != SprintState::Closed)
        .map(|s| {
            let mut counts = [0usize; 6];
            let mut pending = 0;
            for task in tasks {
                if vocab.sprint_id_of(task) != Some(s.id()) {
                    continue;
                }
                if let Some(kind) = task.kind(vocab)
                    && let Some(at) = Kind::ALL.iter().position(|k| *k == kind)
                {
                    counts[at] += 1;
                }
                if task.awaits_sprint_review() {
                    pending += 1;
                }
            }
            let mut out = s.to_value();
            out["tasks"] = json!(counts.iter().sum::<usize>());
            let by_kind: Map<String, Value> = Kind::ALL
                .iter()
                .zip(counts)
                .filter(|(_, n)| *n > 0)
                .map(|(k, n)| (k.as_str().to_string(), json!(n)))
                .collect();
            out["by_kind"] = Value::Object(by_kind);
            out["review_pending"] = json!(pending);
            out
        })
        .collect()
}

/// Every sprint name in use: the sprints, and the sprints tasks in either file name or named.
fn taken_names(vocab: &Vocabulary, document: &ProjectRecord, archived: &[Task]) -> Vec<String> {
    let mut names: Vec<String> = vocab.sprints.iter().map(sprint_id).collect();
    for task in document.tasks().iter().chain(archived) {
        names.extend(task.sprint().map(String::from));
        names.extend(
            task.sprint_history()
                .filter_map(|e| e.get("sprint").and_then(Value::as_str).map(String::from)),
        );
    }
    names
}

/// `goal`, `release` and `due` on a sprint (`None` leaves one as it is); an empty value removes the field; a release
/// must be one of `meta.releases` (SR-2.2). Returns the names changed.
fn apply_fields(
    sprint: &mut Sprint,
    vocab: &Vocabulary,
    goal: Option<&str>,
    release: Option<&str>,
    due: Option<&str>,
) -> Result<Vec<String>> {
    if let Some(release) = release.filter(|r| !r.is_empty()) {
        vocab.known_release(release)?;
    }
    if let Some(due) = due.filter(|d| !d.is_empty())
        && !is_date(&json!(due))
    {
        return Err(invalid(format!(
            "--due {}: use a date, YYYY-MM-DD",
            repr_str(due)
        )));
    }
    let mut changed = Vec::new();
    for (field, value) in [
        (SprintField::Goal, goal),
        (SprintField::Release, release),
        (SprintField::Due, due),
    ] {
        let Some(value) = value else { continue };
        let did = if value.is_empty() {
            sprint.unset(field)
        } else {
            sprint.set(field, value)
        };
        if did {
            changed.push(field.name().to_string());
        }
    }
    Ok(changed)
}

/// Whether a task is in no sprint; a finished one only with `finished`.
fn in_backlog(vocab: &Vocabulary, task: &Task, finished: bool) -> bool {
    task.sprint().is_none_or(str::is_empty) && (finished || !task.is_finished(vocab))
}

/// The sprints with their counts, the backlog's size, and whether the project has sprints at all.
#[derive(Debug, Clone)]
pub struct SprintList {
    /// The sprints in order (the closed ones only when asked), with their task counts.
    pub sprints: Vec<Value>,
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
fn sprint_place(vocab: &Vocabulary, name: &str) -> Result<usize> {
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
    work.document.set_sprints(sprints);
    Vocabulary::of_document(&work.document)?;
    Ok(())
}

/// A name for a new sprint: the one given (trimmed), else one generated at `now` ([`new_name`], with `seed`); refused
/// when taken or too long.
fn checked_name(
    vocab: &Vocabulary,
    given: Option<&str>,
    taken: impl FnOnce() -> Vec<String>,
    now: i64,
    seed: Option<&str>,
) -> Result<String> {
    let name = match given.map(atm_common::py::strip).filter(|n| !n.is_empty()) {
        Some(name) => name.to_string(),
        None => new_name(vocab, &taken(), now, seed),
    };
    if let Some(existing) = vocab.find_sprint(&name) {
        return Err(invalid(format!(
            "there is already a sprint {}",
            py_repr(&json!(sprint_id(existing)))
        )));
    }
    usable_name(&name)?;
    Ok(name)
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
/// with its goal, release and due date. Returns the sprint.
///
/// # Errors
/// A name taken or too long, an unknown release or `after`, a bad date.
pub fn add_sprint(
    project: &mut Project,
    name: Option<&str>,
    goal: Option<&str>,
    release: Option<&str>,
    due: Option<&str>,
    after: Option<&str>,
) -> Result<Sprint> {
    let now = project.now();
    let seed = project.var("ATM_SEED");
    project.change(|work: &mut ChangeData| {
        let vocab = Vocabulary::of_document(&work.document)?;
        let archived = work.archive()?.tasks().to_vec();
        let sprint_name = checked_name(
            &vocab,
            name,
            || taken_names(&vocab, &work.document, &archived),
            now,
            seed.as_deref(),
        )?;
        let mut sprint = Sprint::planned(&sprint_name);
        apply_fields(&mut sprint, &vocab, goal, release, due)?;
        let mut sprints = vocab.sprints.clone();
        let mut position = sprints.len();
        if let Some(after) = after.filter(|a| !a.is_empty()) {
            let Some(previous) = sprints.iter().position(|s| s.is_named(after)) else {
                return Err(not_found(format!(
                    "no sprint {} to add it after",
                    repr_str(after)
                )));
            };
            position = previous + 1;
        }
        sprints.insert(position, sprint.clone());
        store_sprints(work, &sprints)?;
        Ok(sprint)
    })
}

/// `atm sprint edit`: a sprint's goal, release or due date (`None` leaves one, an empty value removes it). Returns the
/// sprint and the fields changed.
///
/// # Errors
/// An unknown sprint or release, a bad date.
pub fn edit_sprint(
    project: &mut Project,
    name: &str,
    goal: Option<&str>,
    release: Option<&str>,
    due: Option<&str>,
) -> Result<(Sprint, Vec<String>)> {
    project.change(|work: &mut ChangeData| {
        let vocab = Vocabulary::of_document(&work.document)?;
        let at = sprint_place(&vocab, name)?;
        let mut sprints = vocab.sprints.clone();
        let changed = apply_fields(&mut sprints[at], &vocab, goal, release, due)?;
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
    pub from: String,
    /// Its name now.
    pub to: String,
    /// The tasks in tasks.json that name it (their sprint or their history).
    pub tasks: usize,
    /// The archived tasks that name it.
    pub archived: usize,
    /// The other sprints whose report carried tasks to it.
    pub reports: usize,
}

/// A task's sprint and its history entries named `from` take the name `to`; whether any did.
fn rename_in_task(task: &mut Task, from: &str, to: &str) -> bool {
    task.rename_sprint(from, to)
}

/// `atm sprint rename` (T-496): a sprint's name, in any state; every task that names it (in tasks.json and the
/// archive, its sprint and its history) and the reports that carried tasks to it follow. A task's `updated_at` stays:
/// the rename is the sprint's, not a change to the task.
///
/// # Errors
/// An unknown sprint; an empty or too long name, or one another sprint has or had (a task's history names it).
pub fn rename_sprint(project: &mut Project, name: &str, new: &str) -> Result<SprintRename> {
    project.change(|work: &mut ChangeData| {
        let vocab = Vocabulary::of_document(&work.document)?;
        let at = sprint_place(&vocab, name)?;
        let mut sprints = vocab.sprints.clone();
        let from = sprint_id(&sprints[at]);
        let to = atm_common::py::strip(new).to_string();
        if to.is_empty() {
            return Err(invalid("a sprint needs a name"));
        }
        usable_name(&to)?;
        if to == from {
            return Err(invalid(format!(
                "the sprint is already called {}",
                repr_str(&from)
            )));
        }
        let archived = work.archive()?.tasks().to_vec();
        // Another sprint's name, or one tasks' histories keep from a sprint deleted since: their records would merge
        let same_sprint = |n: &str| n.to_lowercase() == from.to_lowercase();
        if let Some(taken) = taken_names(&vocab, &work.document, &archived)
            .into_iter()
            .find(|n| n.to_lowercase() == to.to_lowercase() && !same_sprint(n))
        {
            return Err(invalid(format!(
                "there is already a sprint {} (or tasks' history names one)",
                repr_str(&taken)
            )));
        }
        sprints[at].rename(&to);
        let tasks = work
            .tasks()
            .iter_mut()
            .map(|t| rename_in_task(t, &from, &to))
            .filter(|changed| *changed)
            .count();
        let mut reports = 0;
        for sprint in &mut sprints {
            if sprint.carried_to().is_some_and(same_sprint) {
                sprint.rename_carried_to(&to);
                reports += 1;
            }
        }
        let archived = work
            .archive()?
            .tasks_mut()
            .iter_mut()
            .map(|t| rename_in_task(t, &from, &to))
            .filter(|changed| *changed)
            .count();
        store_sprints(work, &sprints)?;
        Ok(SprintRename {
            from: from.clone(),
            to: to.clone(),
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
pub fn start_sprint(project: &mut Project, name: &str) -> Result<Sprint> {
    let stamp = project.now_iso();
    project.change(|work: &mut ChangeData| {
        let vocab = Vocabulary::of_document(&work.document)?;
        let at = sprint_place(&vocab, name)?;
        let mut sprints = vocab.sprints.clone();
        let sprint = &mut sprints[at];
        match sprint.state() {
            SprintState::Closed => {
                return Err(invalid(format!(
                    "the sprint {} is closed; closed sprints aren't started again",
                    repr_str(sprint.id())
                )));
            }
            SprintState::Active => {
                return Err(invalid(format!(
                    "the sprint {} is already active",
                    repr_str(sprint.id())
                )));
            }
            SprintState::Planned => {}
        }
        if let Some(active) = vocab.active_sprint() {
            return Err(invalid(format!(
                "the sprint {} is active; close it first (one active sprint at a time)",
                repr_str(active.id())
            )));
        }
        sprint.start(&stamp);
        work.document.set_sprints(&sprints);
        Ok(sprints.swap_remove(at))
    })
}

/// Whether the task is in the sprint (names compare case-insensitively).
fn in_sprint(task: &Task, id: &str) -> bool {
    task.sprint()
        .is_some_and(|s| s.to_lowercase() == id.to_lowercase())
}

/// The task's history entries for the sprint.
fn history_in<'t>(task: &'t Task, id: &str) -> Vec<&'t Map<String, Value>> {
    task.sprint_history()
        .filter(|e| {
            e.get("sprint")
                .and_then(Value::as_str)
                .is_some_and(|s| s.to_lowercase() == id.to_lowercase())
        })
        .collect()
}

/// Whether the task joined the sprint after it started: its last history entry for it begins after the start (SR-2.5).
fn added_mid_sprint(task: &Task, sprint: &Sprint) -> bool {
    let entries = history_in(task, sprint.id());
    let start = sprint.started_at().filter(|s| !s.is_empty());
    match (entries.last(), start) {
        (Some(last), Some(start)) => last
            .get("from")
            .and_then(Value::as_str)
            .is_some_and(|from| from > start),
        _ => false,
    }
}

/// What a sprint's close did: the sprint (with its report), the sprint created for the carried tasks, where they went
/// (`None`: the backlog), and whether it was the active one.
#[derive(Debug, Clone)]
pub struct SprintClosure {
    /// The sprint, closed, with its report.
    pub sprint: Sprint,
    /// The new sprint the unfinished tasks went to, with `--carry-to new`.
    pub created: Option<Sprint>,
    /// Where the unfinished tasks went; none for the backlog.
    pub target: Option<String>,
    /// Whether the sprint was the active one.
    pub was_active: bool,
}

fn task_ids_of(tasks: &[usize], document: &ProjectRecord) -> Vec<String> {
    tasks
        .iter()
        .map(|i| document.tasks()[*i].id().unwrap_or_default().to_string())
        .collect()
}

fn indices_in_sprint(document: &ProjectRecord, id: &str) -> Vec<usize> {
    document
        .tasks()
        .iter()
        .enumerate()
        .filter(|(_, t)| in_sprint(t, id))
        .map(|(i, _)| i)
        .collect()
}

fn move_task(
    document: &mut ProjectRecord,
    at: usize,
    target: Option<&str>,
    actor: Option<&str>,
    stamp: &str,
    always_touch: bool,
) -> bool {
    let task = &mut document.tasks_mut()[at];
    let moved = set_sprint(task, target, stamp);
    if moved || always_touch {
        touch(task, actor, stamp);
    }
    moved
}

/// `atm sprint close` (SR-4.3): the unfinished tasks go to `carry_to` (a sprint, `new`, named `new_name`, or
/// `backlog`), keeping their status and history (SR-4.5); the sprint gets `end` and its report {done, carried, added,
/// to}; with `reviewed` its batch tasks are marked reviewed (SR-4.4).
///
/// # Errors
/// An unknown or closed sprint, a task in it in progress, batch tasks not reviewed, unfinished tasks and no
/// `carry_to`, a target that can't take them.
#[allow(clippy::too_many_lines)] // reason: one step per rule, in the order the Python close_sprint checks them
pub fn close_sprint(
    project: &mut Project,
    name: &str,
    carry_to: Option<&str>,
    new_sprint: Option<&str>,
    reviewed: bool,
) -> Result<SprintClosure> {
    let actor = project.actor().map(String::from);
    let when = project.now();
    let seed = project.var("ATM_SEED");
    let stamp = format_iso(when);
    project.change(|work: &mut ChangeData| {
        let vocab = Vocabulary::of_document(&work.document)?;
        let archived = work.archive()?.tasks().to_vec();
        let at = sprint_place(&vocab, name)?;
        let mut sprints = vocab.sprints.clone();
        let sprint = sprints[at].clone();
        let id = sprint_id(&sprint);
        if sprint.state() == SprintState::Closed {
            return Err(invalid(format!("the sprint {} is already closed", repr_str(&id))));
        }
        let document = &work.document;
        let kind = |t: &Task| t.kind(&vocab);
        let own = indices_in_sprint(document, &id);
        let own_archived: Vec<&Task> = archived.iter().filter(|t| in_sprint(t, &id)).collect();
        let task = |i: &usize| &document.tasks()[*i];
        let claimed: Vec<usize> = own
            .iter()
            .copied()
            .filter(|i| worked_on(task(i), kind(task(i)), &work.claims_store, when))
            .collect();
        if !claimed.is_empty() {
            let n = claimed.len();
            return Err(invalid(format!(
                "{} {} in progress: finish or release {} before closing the sprint",
                task_ids_of(&claimed, document).join(", "),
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
                task_ids_of(&pending, document).join(", "),
                one_or_many(n, "waits", "wait"),
                one_or_many(n, "it", "them")
            )));
        }
        let unfinished: Vec<usize> = own.iter().copied().filter(|i| !is_finished(kind(task(i)))).collect();
        let carry_to = carry_to.filter(|c| !c.is_empty());
        if !unfinished.is_empty() && carry_to.is_none() {
            let n = unfinished.len();
            return Err(invalid(format!(
                "{} {}n't finished: say where {} with --carry-to <sprint>, new or backlog",
                task_ids_of(&unfinished, document).join(", "),
                one_or_many(n, "is", "are"),
                one_or_many(n, "it goes", "they go")
            )));
        }
        let mut report = Map::new();
        let done: Vec<String> = own
            .iter()
            .map(task)
            .chain(own_archived.iter().copied())
            .filter(|t| kind(t) == Some(Kind::Done))
            .map(|t| t.id().unwrap_or_default().to_string())
            .collect();
        let added: Vec<String> = own
            .iter()
            .map(task)
            .chain(own_archived.iter().copied())
            .filter(|t| added_mid_sprint(t, &sprint))
            .map(|t| t.id().unwrap_or_default().to_string())
            .collect();
        report.insert("done".into(), json!(done));
        report.insert("carried".into(), json!(task_ids_of(&unfinished, document)));
        report.insert("added".into(), json!(added));
        let (mut target, mut created) = (None, None);
        if let Some(to) = carry_to.filter(|_| !unfinished.is_empty()) {
            if new_sprint.is_some_and(|n| !n.is_empty()) && to != "new" {
                return Err(invalid("--name names a new sprint: use it with --carry-to new"));
            }
            match to {
                "backlog" => {}
                "new" => {
                    let taken = taken_names(&vocab, document, &archived);
                    let fresh =
                        checked_name(&vocab, new_sprint, || taken, when, seed.as_deref())?;
                    let new = Sprint::planned(&fresh);
                    created = Some(new.clone());
                    sprints.insert(at + 1, new);
                    target = Some(fresh);
                }
                other => {
                    let to = open_sprint(&vocab, &json!(other))?;
                    if to == id {
                        return Err(invalid(format!(
                            "the tasks can't be carried to the sprint that is closing ({})",
                            repr_str(&id)
                        )));
                    }
                    target = Some(to);
                }
            }
            report.insert("to".into(), json!(target.clone().unwrap_or_else(|| "backlog".into())));
        }
        for i in &unfinished {
            move_task(&mut work.document, *i, target.as_deref(), actor.as_deref(), &stamp, true);
        }
        for i in &pending {
            let task = &mut work.tasks()[*i];
            task.pass_sprint_review();
            touch(task, actor.as_deref(), &stamp);
        }
        // The new sprint, if any, came after the closing one: its position didn't change
        let was_active = sprint.state() == SprintState::Active;
        sprints[at].close(&stamp, report);
        let closed = sprints[at].clone();
        store_sprints(work, &sprints)?;
        Ok(SprintClosure { sprint: closed, created, target, was_active })
    })
}

/// What a sprint's deletion did: the sprint, its state, the tasks moved and where (`None`: the backlog).
#[derive(Debug, Clone)]
pub struct SprintDeletion {
    /// The deleted sprint.
    pub sprint: Sprint,
    /// Its state when it was deleted.
    pub state: String,
    /// The tasks moved out of it.
    pub moved: Vec<String>,
    /// Where they went; none for the backlog.
    pub target: Option<String>,
}

/// `atm sprint delete` (T-339): a sprint created by mistake. An empty one (no task in it, none ever) goes at once,
/// whatever its state; an open one's unfinished tasks go to `move_to` (the backlog by default); one that tasks finished
/// in or moved on from needs `force` when open, and a closed one with any history stays (its record and report).
///
/// # Errors
/// An unknown sprint, a task in it in progress, a history without `force` (or a closed sprint's), a target that can't
/// take its tasks.
pub fn delete_sprint(
    project: &mut Project,
    name: &str,
    move_to: Option<&str>,
    force: bool,
) -> Result<SprintDeletion> {
    let actor = project.actor().map(String::from);
    let when = project.now();
    let stamp = format_iso(when);
    project.change(|work: &mut ChangeData| {
        let vocab = Vocabulary::of_document(&work.document)?;
        let archived = work.archive()?.tasks().to_vec();
        let at = sprint_place(&vocab, name)?;
        let mut sprints = vocab.sprints.clone();
        let sprint = sprints[at].clone();
        let id = sprint_id(&sprint);
        let state = sprint.state().name().to_string();
        let document = &work.document;
        let kind = |t: &Task| t.kind(&vocab);
        let task = |i: &usize| &document.tasks()[*i];
        let own = indices_in_sprint(document, &id);
        let claimed: Vec<usize> = own
            .iter()
            .copied()
            .filter(|i| worked_on(task(i), kind(task(i)), &work.claims_store, when))
            .collect();
        if !claimed.is_empty() {
            let n = claimed.len();
            return Err(invalid(format!(
                "{} {} in progress: finish or release {} before deleting the sprint",
                task_ids_of(&claimed, document).join(", "),
                one_or_many(n, "is", "are"),
                one_or_many(n, "it", "them")
            )));
        }
        let unfinished: Vec<usize> = own.iter().copied().filter(|i| !is_finished(kind(task(i)))).collect();
        // Its history: tasks that finished in it (archived ones too), or were in it and moved on
        let mut history: Vec<String> =
            task_ids_of(&own.iter().copied().filter(|i| !unfinished.contains(i)).collect::<Vec<_>>(), document);
        let id_text = |t: &Task| t.id().map_or_else(|| "None".into(), String::from);
        history.extend(archived.iter().filter(|t| in_sprint(t, &id)).map(id_text));
        let all = document.tasks().iter().chain(&archived);
        history.extend(
            all.filter(|t| !in_sprint(t, &id) && !history_in(t, &id).is_empty())
                .map(id_text),
        );
        if !history.is_empty() && state == "closed" {
            return Err(invalid(format!(
                "the sprint {} is closed and had tasks ({}): its record and report stay; only an empty sprint can be deleted",
                repr_str(&id),
                history.join(", ")
            )));
        }
        if !history.is_empty() && !force {
            return Err(invalid(format!(
                "tasks finished in the sprint {} or moved on from it ({}): delete it with --force to drop that record (its tasks go to --move-to, the backlog by default)",
                repr_str(&id),
                history.join(", ")
            )));
        }
        let to = move_to.filter(|m| !m.is_empty()).unwrap_or("backlog");
        let target = if to == "backlog" { None } else { Some(open_sprint(&vocab, &json!(to))?) };
        if target.as_deref().is_some_and(|t| t.to_lowercase() == id.to_lowercase()) {
            return Err(invalid(format!(
                "the tasks can't move to the sprint being deleted ({})",
                repr_str(&id)
            )));
        }
        // With --force, the finished tasks still in it move too, so no task names a sprint that is gone
        let moving = if force { own.clone() } else { unfinished };
        let moved = task_ids_of(&moving, document);
        for i in &moving {
            move_task(&mut work.document, *i, target.as_deref(), actor.as_deref(), &stamp, true);
        }
        sprints.remove(at);
        store_sprints(work, &sprints)?;
        Ok(SprintDeletion { sprint, state, moved, target })
    })
}

/// The sprint (`None`, the backlog) `atm sprint move --to` means for the task.
fn move_target(vocab: &Vocabulary, task: &Task, to: &str) -> Result<Option<String>> {
    match to {
        "backlog" => Ok(None),
        "active" => vocab
            .active_sprint()
            .map(|s| Some(sprint_id(s)))
            .ok_or_else(|| invalid("no sprint is active (atm sprint start <name>)")),
        "next" => {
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
                .map(|s| Some(sprint_id(s)))
                .ok_or_else(|| {
                    invalid(format!(
                        "{}: no planned sprint after {}; add one with atm sprint add [\"<name>\"]",
                        task.id().unwrap_or_default(),
                        current.map_or_else(|| "the active one".to_string(), sprint_id)
                    ))
                })
        }
        other => open_sprint(vocab, &json!(other)).map(Some),
    }
}

/// Whether `task` is being worked on: in progress in this copy, or with a live claim in the claims store, which every
/// worktree of the clone shares (ATM-668, audit L8: a task claimed in another worktree is still to do here).
fn worked_on(task: &Task, kind: Option<Kind>, claims_store: &Map<String, Value>, now: i64) -> bool {
    kind == Some(Kind::Active)
        || task
            .id()
            .and_then(|id| claims_store.get("claims")?.get(id))
            .is_some_and(|claim| crate::leases::holder(claim, now).is_some())
}

/// A task `atm sprint move` moved: from its sprint to another (`None`: the backlog).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskMove {
    pub id: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
}

/// `atm sprint move`: to-do, blocked or in-review tasks into a sprint, the next planned one, the active one, or the
/// backlog (claimed and finished tasks stay where they are), all or none.
///
/// # Errors
/// An unknown task, one in progress or finished, a target that can't take it.
pub fn move_tasks(project: &mut Project, ids: &[String], to: &str) -> Result<Vec<TaskMove>> {
    let actor = project.actor().map(String::from);
    let now = project.now();
    let stamp = format_iso(now);
    project.change(|work: &mut ChangeData| {
        let vocab = Vocabulary::of_document(&work.document)?;
        let mut plans: Vec<(usize, Option<String>)> = Vec::new();
        for task_id in ids {
            let at = crate::lookup::task_at(work, task_id)?;
            let task = work.document.tasks()[at].clone();
            let kind = task.kind(&vocab);
            if worked_on(&task, kind, &work.claims_store, now) {
                return Err(invalid(format!(
                    "{task_id} is in progress (claimed): it stays where the work is happening"
                )));
            }
            if let Some(Kind::Done | Kind::Skipped) = kind {
                return Err(invalid(format!(
                    "{task_id} is {}: finished work stays in the sprint it was done in",
                    task.status().unwrap_or("None")
                )));
            }
            plans.push((at, move_target(&vocab, &task, to)?));
        }
        Ok(plans
            .into_iter()
            .map(|(at, target)| {
                let from = work.document.tasks()[at].sprint().map(String::from);
                move_task(
                    &mut work.document,
                    at,
                    target.as_deref(),
                    actor.as_deref(),
                    &stamp,
                    false,
                );
                let id = work.document.tasks()[at].id().map(String::from);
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
