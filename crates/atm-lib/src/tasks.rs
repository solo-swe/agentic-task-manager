use std::collections::HashMap;

use atm_common::rules::ForeignDependency;
use atm_common::{
    Actor, Error, ForeignReference, PriorityId, Result, StatusId, Task, TaskId, TaskReference,
    Vocabulary,
};

use crate::project::Project;

/// One of a task's dependencies, with its status where it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Dependency {
    /// The dependency as `atm task details` names it: its ID, or with task keys its key (another project's task by
    /// its key there, or the reference written when it can't be found).
    pub id: String,
    /// Its status; None when there is no such task (or it has no status, or one that isn't an ID).
    pub status: Option<StatusId>,
    /// Whether it was found in the archive.
    pub archived: bool,
}

/// A task with what `atm task show` derives for it from the rest of the project.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskDetails {
    /// The task as stored.
    pub task: Task,
    /// Whether it came from the archive.
    pub archived: bool,
    /// Its effective priority.
    pub priority: PriorityId,
    /// Who started it (`started_by`, or `agent` in older files); none when neither is a name.
    pub started_by: Option<Actor>,
    /// Its dependencies' statuses.
    pub dependencies: Vec<Dependency>,
    /// The tasks related to it, either way (`related` is stored on one side, SR-2.8): its own first, each named as
    /// [`Dependency::id`] names a dependency.
    pub related: Vec<String>,
    /// The tasks that duplicate it, named the same way.
    pub duplicated_by: Vec<String>,
    /// What it was made from (`from`: inbox items, tasks), then the tasks made from it, each named the same way.
    pub made_from: Vec<String>,
    pub made_into: Vec<String>,
    /// Where its commit is (ATM-1165): none without one, or one this repository doesn't have.
    pub commit_location: Option<crate::commit_location::CommitLocation>,
}

type Links<'a> = HashMap<&'a TaskReference, Vec<(usize, &'a TaskId)>>;

/// The links that point at a task, among `tasks` (SR-2.8, ATM-719): the tasks that depend on it, relate to it and
/// duplicate it. Worked out once for every task, as the tasks route serves each one's (`derived.required_by`,
/// `related_by`, `duplicated_by`), in the tasks' own order.
pub struct Backlinks<'a> {
    required: Links<'a>,
    related: Links<'a>,
    duplicated: Links<'a>,
    made: Links<'a>,
}

impl<'a> Backlinks<'a> {
    /// The links of `tasks`.
    #[must_use]
    pub fn of(tasks: &[&'a Task]) -> Self {
        let mut links = Backlinks {
            required: HashMap::new(),
            related: HashMap::new(),
            duplicated: HashMap::new(),
            made: HashMap::new(),
        };
        for (at, t) in tasks.iter().enumerate() {
            let Some(id) = t.id() else { continue };
            for dependency in t.dependencies() {
                links.required.entry(dependency).or_default().push((at, id));
            }
            for related in t.related() {
                links.related.entry(related).or_default().push((at, id));
            }
            if let Some(original) = t.duplicate_of() {
                links.duplicated.entry(original).or_default().push((at, id));
            }
            for source in t.sources() {
                if let atm_common::Source::Task(from) = source {
                    links.made.entry(from).or_default().push((at, id));
                }
            }
        }
        links
    }

    fn named(map: &Links<'a>, id: &TaskId) -> Vec<TaskId> {
        map.get(&TaskReference::Task(id.clone()))
            .into_iter()
            .flatten()
            .filter(|(_, from)| *from != id)
            .map(|(_, from)| (*from).clone())
            .collect()
    }

    /// The tasks whose dependencies name `task`.
    #[must_use]
    pub fn required_by(&self, task: &Task) -> Vec<TaskId> {
        task.id()
            .map_or_else(Vec::new, |id| Self::named(&self.required, id))
    }

    /// The tasks that relate to `task`, but not those it relates to itself (its own `related`, shown first).
    #[must_use]
    pub fn related_by(&self, task: &Task) -> Vec<TaskId> {
        let Some(id) = task.id() else {
            return Vec::new();
        };
        Self::named(&self.related, id)
            .into_iter()
            .filter(|from| !task.related().any(|own| own == from))
            .collect()
    }

    /// The tasks that duplicate `task`.
    #[must_use]
    pub fn duplicated_by(&self, task: &Task) -> Vec<TaskId> {
        task.id()
            .map_or_else(Vec::new, |id| Self::named(&self.duplicated, id))
    }

    /// The tasks made from `task`: those whose `from` names it (an inbox item's tasks, a split task's parts).
    #[must_use]
    pub fn made_from(&self, task: &Task) -> Vec<TaskId> {
        task.id()
            .map_or_else(Vec::new, |id| Self::named(&self.made, id))
    }
}

/// A task with its effective priority, its dependencies' statuses, the tasks related to it either way and those
/// that duplicate it. `tasks` are the working tasks, `archived` looks a task up in the archive, `foreign` another
/// project's (ADR-007 §7).
///
/// # Errors
/// When the archive has to be read for a dependency and can't be.
pub fn view_task(
    task: &Task,
    is_archived: bool,
    tasks: &[&Task],
    archived: &dyn Fn(&TaskId) -> Result<Option<Task>>,
    foreign: &dyn Fn(&ForeignReference) -> Option<ForeignDependency>,
    vocab: &Vocabulary,
) -> Result<TaskDetails> {
    let mut dependencies = Vec::new();
    for d in task.dependencies() {
        let (status, archived) = match d {
            TaskReference::Task(id) => {
                if let Some(live) = tasks.iter().rev().find(|t| t.id() == Some(id)) {
                    (live.status().cloned(), false)
                } else if let Some(old) = archived(id)?.filter(|t| !t.is_empty()) {
                    (old.status().cloned(), true)
                } else {
                    (None, false)
                }
            }
            TaskReference::Foreign(other) => (foreign(other).and_then(|f| f.status), false),
        };
        dependencies.push(Dependency {
            id: d.to_string(),
            status,
            archived,
        });
    }
    let links = Backlinks::of(tasks);
    let related = task
        .related()
        .map(ToString::to_string)
        .chain(links.related_by(task).iter().map(ToString::to_string))
        .collect();
    let named = |ids: Vec<TaskId>| ids.iter().map(ToString::to_string).collect();
    Ok(TaskDetails {
        task: task.clone(),
        archived: is_archived,
        priority: vocab.priority_of(task),
        started_by: task.worked_by().cloned(),
        dependencies,
        related,
        duplicated_by: named(links.duplicated_by(task)),
        made_from: task.sources().map(ToString::to_string).collect(),
        made_into: named(links.made_from(task)),
        commit_location: None,
    })
}

/// Task `id`'s latest `limit` revisions, newest first, who wrote each, when and which fields it changed (ATM-1245):
/// none when the project's store keeps no history (only a store that records its writes does, the items store on
/// sidedb).
///
/// # Errors
/// `NotFound` for a task the store doesn't hold; the store can't be read.
pub fn task_history(
    project: &Project,
    id: &TaskId,
    limit: std::num::NonZeroU32,
) -> Result<Option<atm_common::revision_history::TaskRevisions>> {
    project.store().task_history(id, limit).transpose()
}

/// `atm task details`: the tasks in full, archived ones too, in the order asked for.
///
/// # Errors
/// `NotFound` for an ID that is neither a working nor an archived task; any error reading the task data.
pub fn show_tasks(project: &Project, ids: &[TaskId]) -> Result<Vec<TaskDetails>> {
    let store = project.store();
    if let Some(scope) = scope_of(project, ids)? {
        let vocab = Vocabulary::of_record(&scope)?;
        let tasks: Vec<&Task> = scope.tasks().iter().collect();
        let none = |_: &TaskId| Ok(None);
        return details_of(
            project,
            ids,
            DetailsSource {
                record: &scope,
                tasks: &tasks,
                archive: &[],
                archived: &none,
                vocab: &vocab,
            },
        );
    }
    let tasks = store.list_tasks()?;
    let archive: Vec<Task> = store.list_archived()?.into_iter().cloned().collect();
    let archived = |id: &TaskId| store.get_archived_task(id).map(Option::<&Task>::cloned);
    details_of(
        project,
        ids,
        DetailsSource {
            record: store.record()?,
            tasks: &tasks,
            archive: &archive,
            archived: &archived,
            vocab: store.vocabulary()?,
        },
    )
}

#[derive(Clone, Copy)]
struct DetailsSource<'a> {
    record: &'a atm_common::ProjectRecord,
    tasks: &'a [&'a Task],
    archive: &'a [Task],
    archived: &'a dyn Fn(&TaskId) -> Result<Option<Task>>,
    vocab: &'a Vocabulary,
}

fn task_of(reference: &TaskReference) -> Option<&TaskId> {
    match reference {
        TaskReference::Task(id) => Some(id),
        TaskReference::Foreign(_) => None,
    }
}

fn referenced(task: &Task) -> impl Iterator<Item = &TaskId> {
    task.dependencies()
        .chain(task.related())
        .chain(task.duplicate_of())
        .filter_map(task_of)
        .chain(task.sources().filter_map(|s| match s {
            atm_common::Source::Task(r) => task_of(r),
            atm_common::Source::Item(_) => None,
        }))
}

fn scope_of(project: &Project, ids: &[TaskId]) -> Result<Option<atm_common::ProjectRecord>> {
    let store = project.store();
    if project.collection() != atm_common::Collection::Tasks
        || matches!(store.archive_support(), atm_db::ArchiveSupport::Kept)
    {
        return Ok(None);
    }
    let Some(settings) = store.settings_record().transpose()? else {
        return Ok(None);
    };
    let Some(mut known) = store.read_tasks(ids).transpose()? else {
        return Ok(None);
    };
    if known.len() != ids.len() {
        return Ok(None);
    }
    let wanted: Vec<TaskId> = known.iter().flat_map(referenced).cloned().collect();
    let mut more = store.read_tasks(&wanted).transpose()?.unwrap_or_default();
    for id in ids {
        more.extend(store.tasks_naming(id).transpose()?.unwrap_or_default());
    }
    for task in more {
        if !known.iter().any(|k| k.id() == task.id()) {
            known.push(task);
        }
    }
    Ok(Some(settings.with_tasks(known)))
}

fn details_of(
    project: &Project,
    ids: &[TaskId],
    source: DetailsSource,
) -> Result<Vec<TaskDetails>> {
    let DetailsSource {
        record,
        tasks,
        archive,
        archived,
        vocab,
    } = source;
    let runtime = project.runtime();
    let foreign = |other: &ForeignReference| crate::foreign::status(runtime, other);
    let mut views = Vec::new();
    for id in ids {
        let (task, is_archived) = match tasks.iter().find(|t| t.id() == Some(id)) {
            Some(task) => ((*task).clone(), false),
            None => match archived(id)? {
                Some(task) => (task, true),
                None => return Err(Error::NotFound(format!("no task {id}"))),
            },
        };
        let mut view = view_task(&task, is_archived, tasks, archived, &foreign, vocab)?;
        if atm_common::keys::keys_format(record) {
            let label = |id: &str| {
                atm_common::keys::resolve(record, archive, id).map_or_else(
                    |_| {
                        ForeignReference::parse(id)
                            .and_then(|other| crate::foreign::label(runtime, &other))
                            .unwrap_or_else(|| id.to_string())
                    },
                    |f| atm_common::keys::label_of(&atm_common::keys::with_key(record, f.task)),
                )
            };
            for d in &mut view.dependencies {
                d.id = label(&d.id);
            }
            view.related = view.related.iter().map(|r| label(r)).collect();
            view.duplicated_by = view.duplicated_by.iter().map(|r| label(r)).collect();
            view.made_from = view.made_from.iter().map(|r| label(r)).collect();
            view.made_into = view.made_into.iter().map(|r| label(r)).collect();
            view.task = atm_common::keys::with_key(record, &view.task);
        }
        views.push(view);
    }
    let shown: Vec<&Task> = views.iter().map(|v| &v.task).collect();
    let mut locations = crate::commit_location::commit_locations(project, &shown);
    for view in &mut views {
        view.commit_location = view.task.id().and_then(|id| locations.remove(id));
    }
    Ok(views)
}

#[cfg(test)]
mod tests;
