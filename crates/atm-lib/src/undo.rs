//! Undo and redo of a task's changes (ATM-1244, ATM-1120): the Command pattern. Each change atm makes to a task through
//! `atm task edit` or `atm task state` is kept in its user's undo list (their state folder, by project and task) as two
//! commands: the one that makes it again and the one that takes it back. Undo runs the command that takes the task's
//! last change back, through the same call a change goes through, so atm's rules judge it as they judge any change;
//! redo runs the command that makes it again. Undo is atm's, never the store's: the same for every store.
//!
//! An edit is taken back by the edit that sets what it changed as it was: its fields' values before, what it added
//! removed and what it removed added. A field another change set since is refused, never written over; its other
//! fields' later changes are kept. A status change is taken back by the command that leads back (a start by a
//! release, a block by an unblock, a skip by a reopen); one with none (done, a review's moves) stays in the list with
//! no way back, so an undo never reaches past it to an older change.

use std::collections::BTreeMap;

use atm_common::{Actor, Error, FieldChange, Instant, Result, Task, TaskId};
use serde::{Deserialize, Serialize};

use crate::edit::TaskEdit;
use crate::project::Project;
use crate::state::{Command, SkipResolution, StatusCommand};

/// How many changes of a task its undo list keeps, each way: the oldest goes past it.
const KEPT_PER_TASK: usize = 20;
/// How many of a project's tasks its undo list keeps changes of: those changed longest ago go past it.
const KEPT_TASKS: usize = 200;

/// A status move atm can make again or take back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum StatusStep {
    Start,
    Release,
    Unblock,
    Reopen,
    Skip { resolution: SkipResolution },
}

impl StatusStep {
    /// The status command it is, with no note: an undo explains itself.
    fn command(&self) -> StatusCommand {
        match self {
            Self::Start => StatusCommand::Start,
            Self::Release => StatusCommand::Release { handoff: None },
            Self::Unblock => StatusCommand::Unblock {
                answers: Vec::new(),
                handoff: None,
            },
            Self::Reopen => StatusCommand::Reopen { reason: None },
            Self::Skip { resolution } => StatusCommand::Skip {
                resolution: resolution.clone(),
                reason: None,
            },
        }
    }
}

/// A change of one task, as a command atm can run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "change", rename_all = "snake_case")]
pub enum TaskCommand {
    Edit { edit: Box<TaskEdit> },
    Status { step: StatusStep },
}

/// Which change it was, as the commands that report an undo name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "kind", content = "command", rename_all = "snake_case")]
pub enum ChangeKind {
    Edit,
    Status(Command),
}

impl ChangeKind {
    /// As a person reads it: `edit`, or the status command's name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Edit => "edit",
            Self::Status(command) => command.name(),
        }
    }
}

/// One change of a task as its undo list keeps it: who made it, when, which it was, the command that makes it again
/// and the one that takes it back (none when no command does).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UndoEntry {
    pub by: Option<Actor>,
    pub at: Instant,
    pub kind: ChangeKind,
    pub forward: Option<TaskCommand>,
    pub back: Option<TaskCommand>,
}

/// A task's changes: those made, the latest last, and those undone, the latest undone last.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct TaskChanges {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    done: Vec<UndoEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    undone: Vec<UndoEntry>,
}

/// The user's undo list: each project's tasks' changes, by the project's address.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct UndoList {
    #[serde(default)]
    projects: BTreeMap<String, BTreeMap<TaskId, TaskChanges>>,
}

impl UndoList {
    /// The list `text` keeps: an empty one for none, or text that isn't one (read as missing, replaced by the next
    /// change).
    fn of_text(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }

    fn to_text(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    fn task(&self, project: &str, id: &TaskId) -> Option<&TaskChanges> {
        self.projects.get(project)?.get(id)
    }

    fn task_mut(&mut self, project: &str, id: &TaskId) -> &mut TaskChanges {
        self.projects
            .entry(project.to_string())
            .or_default()
            .entry(id.clone())
            .or_default()
    }
}

/// Which way an entry moves in its task's list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Undo,
    Redo,
}

/// The project's key in the undo list: its address; none for a copy of it on another working copy's data, whose
/// changes aren't kept.
fn key_of(project: &Project) -> Option<String> {
    project.address().map(|address| address.to_string())
}

/// Keep `entry` as task `id`'s latest change: what was undone can't be redone past it.
fn record(project: &Project, id: &TaskId, entry: &UndoEntry) {
    let Some(key) = key_of(project) else { return };
    // The change is made: a list that can't be written loses only its undo
    let _kept = project.runtime().undo_store().update(&mut |text| {
        let mut list = UndoList::of_text(text);
        let changes = list.task_mut(&key, id);
        changes.done.push(entry.clone());
        changes.undone.clear();
        let past = changes.done.len().saturating_sub(KEPT_PER_TASK);
        changes.done.drain(..past);
        // The tasks changed longest ago go past the project's bound
        let tasks = list.projects.entry(key.clone()).or_default();
        while tasks.len() > KEPT_TASKS {
            let oldest = tasks
                .iter()
                .min_by_key(|(_, c)| c.done.last().or(c.undone.last()).map(|e| e.at))
                .map(|(task, _)| task.clone());
            match oldest {
                Some(task) => tasks.remove(&task),
                None => break,
            };
        }
        Ok(list.to_text())
    });
}

/// Keep task `id`'s edit from `before` to `after` in its user's undo list; nothing for one that changed nothing.
pub(crate) fn record_edit(project: &Project, id: &TaskId, before: &Task, after: &Task) {
    let forward = edit_between(before, after);
    if forward == TaskEdit::default() {
        return;
    }
    let back = edit_between(after, before);
    record(
        project,
        id,
        &UndoEntry {
            by: project.actor().cloned(),
            at: project.now(),
            kind: ChangeKind::Edit,
            forward: Some(TaskCommand::Edit {
                edit: Box::new(forward),
            }),
            back: Some(TaskCommand::Edit {
                edit: Box::new(back),
            }),
        },
    );
}

/// Keep task `id`'s status change `change` in its user's undo list, with the command that takes it back where one does.
pub(crate) fn record_status(project: &Project, id: &TaskId, change: &StatusCommand) {
    let (forward, back) = match change {
        StatusCommand::Start => (Some(StatusStep::Start), Some(StatusStep::Release)),
        StatusCommand::Release { .. } | StatusCommand::Fail { .. } => {
            (Some(StatusStep::Release), Some(StatusStep::Start))
        }
        // Its questions and reason aren't kept: a block is taken back, never made again
        StatusCommand::Block { .. } => (None, Some(StatusStep::Unblock)),
        StatusCommand::Unblock { .. } => (Some(StatusStep::Unblock), None),
        StatusCommand::Skip { resolution, .. } => (
            Some(StatusStep::Skip {
                resolution: resolution.clone(),
            }),
            Some(StatusStep::Reopen),
        ),
        StatusCommand::Reopen { .. } => (Some(StatusStep::Reopen), None),
        _ => (None, None),
    };
    let status = |step: Option<StatusStep>| step.map(|step| TaskCommand::Status { step });
    record(
        project,
        id,
        &UndoEntry {
            by: project.actor().cloned(),
            at: project.now(),
            kind: ChangeKind::Status(change.command()),
            forward: status(forward),
            back: status(back),
        },
    );
}

/// The members of `to` that `from` lacks.
fn added<T: PartialEq + Clone>(from: &[T], to: &[T]) -> Vec<T> {
    to.iter().filter(|x| !from.contains(x)).cloned().collect()
}

/// The edit that makes the fields an edit changes in `from` what they are in `to`: each scalar field that differs set
/// (or removed), each list's members added and removed.
#[must_use]
pub fn edit_between(from: &Task, to: &Task) -> TaskEdit {
    fn set<T: PartialEq + Clone>(from: Option<&T>, to: Option<&T>) -> FieldChange<T> {
        match (from == to, to) {
            (true, _) => FieldChange::Keep,
            (false, Some(value)) => FieldChange::Set(value.clone()),
            (false, None) => FieldChange::Remove,
        }
    }
    fn given<T: PartialEq + Clone>(from: Option<&T>, to: Option<&T>) -> Option<T> {
        (from != to).then(|| to.cloned()).flatten()
    }
    fn text(from: Option<&str>, to: Option<&str>) -> Option<String> {
        (from != to).then(|| to.map(String::from)).flatten()
    }
    let list =
        |of: fn(&Task) -> Vec<String>| (added(&of(to), &of(from)), added(&of(from), &of(to)));
    let (remove_requirements, add_requirements) =
        list(|t| t.requirements().map(String::from).collect());
    let (remove_use_cases, add_use_cases) = list(|t| t.use_cases().map(String::from).collect());
    let files = |t: &Task| t.files();
    let deps = |t: &Task| t.dependencies().cloned().collect::<Vec<_>>();
    let labels = |t: &Task| t.labels().cloned().collect::<Vec<_>>();
    let components = |t: &Task| t.components().cloned().collect::<Vec<_>>();
    let related = |t: &Task| t.related().cloned().collect::<Vec<_>>();
    TaskEdit {
        name: text(from.name(), to.name()),
        description: text(from.description(), to.description()),
        sprint: set(from.sprint(), to.sprint()),
        type_: given(from.task_type(), to.task_type()),
        priority: given(from.priority(), to.priority()),
        release: set(from.release(), to.release()),
        review: set(from.review_mode().as_ref(), to.review_mode().as_ref()),
        with_: set(from.with().as_ref(), to.with().as_ref()),
        components_auto: false,
        add_files: added(&files(from), &files(to)),
        remove_files: added(&files(to), &files(from)),
        add_dependencies: added(&deps(from), &deps(to)),
        remove_dependencies: added(&deps(to), &deps(from)),
        add_labels: added(&labels(from), &labels(to)),
        remove_labels: added(&labels(to), &labels(from)),
        add_components: added(&components(from), &components(to)),
        remove_components: added(&components(to), &components(from)),
        add_related: added(&related(from), &related(to)),
        remove_related: added(&related(to), &related(from)),
        add_requirements,
        remove_requirements,
        add_use_cases,
        remove_use_cases,
    }
}

/// The first field `edit` set that `task` no longer has as it set it: another change set it since.
fn changed_since(task: &Task, edit: &TaskEdit) -> Option<&'static str> {
    fn differs<T: PartialEq>(change: &FieldChange<T>, now: Option<&T>) -> bool {
        match change {
            FieldChange::Keep => false,
            FieldChange::Set(value) => now != Some(value),
            FieldChange::Remove => now.is_some(),
        }
    }
    let given = |set: Option<&str>, now: Option<&str>| set.is_some_and(|set| now != Some(set));
    [
        ("name", given(edit.name.as_deref(), task.name())),
        (
            "description",
            given(edit.description.as_deref(), task.description()),
        ),
        ("sprint", differs(&edit.sprint, task.sprint())),
        (
            "type",
            edit.type_
                .as_ref()
                .is_some_and(|t| task.task_type() != Some(t)),
        ),
        (
            "priority",
            edit.priority
                .as_ref()
                .is_some_and(|p| task.priority() != Some(p)),
        ),
        ("release", differs(&edit.release, task.release())),
        ("review", differs(&edit.review, task.review_mode().as_ref())),
        ("with", differs(&edit.with_, task.with().as_ref())),
    ]
    .into_iter()
    .find_map(|(field, differs)| differs.then_some(field))
}

/// A task's history and what its undo list holds of it, as the page reads them (ATM-1246): its latest revisions (none
/// where the store keeps no history), and the change an undo would take back and a redo make again (none for none, or
/// one with no command that way).
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct TaskChangesAnswer {
    pub history: Option<atm_common::revision_history::TaskRevisions>,
    pub undo: Option<ChangeKind>,
    pub redo: Option<ChangeKind>,
}

/// The answer to an undo or a redo from the page: the task after it, and which change it took back or made again.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct UndoAnswer {
    pub task: Task,
    pub change: ChangeKind,
}

/// Task `id`'s latest `limit` revisions and what an undo and a redo of it would do now.
///
/// # Errors
/// As [`crate::tasks::task_history`].
pub fn task_changes(
    project: &Project,
    id: &TaskId,
    limit: std::num::NonZeroU32,
) -> Result<TaskChangesAnswer> {
    let history = crate::tasks::task_history(project, id, limit)?;
    let list = UndoList::of_text(&project.runtime().undo_store().text());
    let changes = key_of(project).and_then(|key| list.task(&key, id).cloned());
    let offered = |entry: Option<&UndoEntry>, way: Way| {
        entry
            .filter(|e| match way {
                Way::Undo => e.back.is_some(),
                Way::Redo => e.forward.is_some(),
            })
            .map(|e| e.kind)
    };
    Ok(TaskChangesAnswer {
        history,
        undo: offered(changes.as_ref().and_then(|c| c.done.last()), Way::Undo),
        redo: offered(changes.as_ref().and_then(|c| c.undone.last()), Way::Redo),
    })
}

/// What an undo or a redo did: which change of which task it took back or made again.
#[derive(Debug, Clone, PartialEq)]
pub struct UndoReport {
    pub task: Task,
    pub kind: ChangeKind,
}

/// `atm task undo`: take task `id`'s last change back, through atm's rules (ATM-1244).
///
/// # Errors
/// `NotFound` when its list holds no change of it; `Refused` when its last change has no way back, or a field it set
/// was set again since; what the rules refuse; the stores' errors. Nothing is written then.
pub fn undo_task(project: &mut Project, id: &TaskId) -> Result<UndoReport> {
    run(project, id, Way::Undo)
}

/// `atm task redo`: make task `id`'s last undone change again, through atm's rules.
///
/// # Errors
/// As [`undo_task`]: `NotFound` when nothing of it was undone, or a change was made since.
pub fn redo_task(project: &mut Project, id: &TaskId) -> Result<UndoReport> {
    run(project, id, Way::Redo)
}

fn run(project: &mut Project, id: &TaskId, way: Way) -> Result<UndoReport> {
    let key = key_of(project).ok_or_else(|| {
        Error::Refused(
            "this copy of the project keeps no undo list: undo in its own working copy".into(),
        )
    })?;
    let list = UndoList::of_text(&project.runtime().undo_store().text());
    let changes = list.task(&key, id);
    let entry = match way {
        Way::Undo => changes.and_then(|c| c.done.last()),
        Way::Redo => changes.and_then(|c| c.undone.last()),
    }
    .cloned()
    .ok_or_else(|| {
        Error::NotFound(match way {
            Way::Undo => format!("no change of {id} to undo"),
            Way::Redo => format!("no undone change of {id} to redo"),
        })
    })?;
    let (command, made) = match way {
        Way::Undo => (&entry.back, &entry.forward),
        Way::Redo => (&entry.forward, &entry.back),
    };
    let what = entry.kind.name();
    let command = command.as_ref().ok_or_else(|| {
        Error::Refused(match way {
            Way::Undo => {
                format!("{id}'s last change ({what}) can't be undone: no command leads back")
            }
            Way::Redo => format!("{id}'s undone change ({what}) can't be made again"),
        })
    })?;
    let task = match command {
        TaskCommand::Edit { edit } => {
            // The fields the change set must still be as it set them
            let now = project
                .store()
                .get_task(id)?
                .ok_or_else(|| Error::NotFound(format!("no task {id}")))?;
            if let Some(TaskCommand::Edit { edit: made }) = made
                && let Some(field) = changed_since(now, made)
            {
                return Err(Error::Refused(format!(
                    "{id}'s {field} was changed since: its {what} can't be {}",
                    match way {
                        Way::Undo => "undone",
                        Way::Redo => "made again",
                    }
                )));
            }
            crate::edit::apply_edit(project, id, edit)?.task
        }
        TaskCommand::Status { step } => {
            crate::changes::apply_status(project, &step.command(), id, None)?.task
        }
    };
    project.runtime().undo_store().update(&mut |text| {
        let mut list = UndoList::of_text(text);
        let changes = list.task_mut(&key, id);
        let (from, to) = match way {
            Way::Undo => (&mut changes.done, &mut changes.undone),
            Way::Redo => (&mut changes.undone, &mut changes.done),
        };
        if from.last() == Some(&entry) {
            from.pop();
            to.push(entry.clone());
        }
        Ok(list.to_text())
    })?;
    Ok(UndoReport {
        task,
        kind: entry.kind,
    })
}

#[cfg(test)]
mod tests;
