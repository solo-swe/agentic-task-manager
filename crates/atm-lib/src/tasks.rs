//! Reading tasks (docs/layered-architecture.md §5.1): the Python atm's `lib/tasks.py`.

use std::collections::HashMap;

use atm_common::rules::ForeignDependency;
use atm_common::{Error, ForeignReference, Result, Task, TaskId, Vocabulary};

use crate::project::Project;

/// One of a task's dependencies, with its status where it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Dependency {
    /// The dependency's ID.
    pub id: String,
    /// Its status; None when there is no such task (or it has no status, or one that isn't text).
    pub status: Option<String>,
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
    pub priority: String,
    /// Who started it (`started_by`, or `agent` in older files); none when neither is a text.
    pub started_by: Option<String>,
    /// Its dependencies' statuses.
    pub dependencies: Vec<Dependency>,
    /// The tasks related to it, either way (`related` is stored on one side, SR-2.8): its own first.
    pub related: Vec<String>,
    /// The tasks that duplicate it.
    pub duplicated_by: Vec<String>,
}

use atm_common::task_id as id_of;

/// The links that point at a task, among `tasks` (SR-2.8, ATM-719): the tasks that depend on it, relate to it and
/// duplicate it. Worked out once for every task, as the tasks route serves each one's (`derived.required_by`,
/// `related_by`, `duplicated_by`), in the tasks' own order.
pub struct Backlinks<'a> {
    required: HashMap<&'a str, Vec<(usize, &'a str)>>,
    related: HashMap<&'a str, Vec<(usize, &'a str)>>,
    duplicated: HashMap<&'a str, Vec<(usize, &'a str)>>,
}

impl<'a> Backlinks<'a> {
    /// The links of `tasks`.
    #[must_use]
    pub fn of(tasks: &[&'a Task]) -> Self {
        let mut links = Backlinks {
            required: HashMap::new(),
            related: HashMap::new(),
            duplicated: HashMap::new(),
        };
        for (at, t) in tasks.iter().enumerate() {
            let Some(id) = id_of(t) else { continue };
            for dependency in t.dependencies() {
                links.required.entry(dependency).or_default().push((at, id));
            }
            for related in t.related() {
                links.related.entry(related).or_default().push((at, id));
            }
            if let Some(original) = t.duplicate_of() {
                links.duplicated.entry(original).or_default().push((at, id));
            }
        }
        links
    }

    fn named(map: &HashMap<&'a str, Vec<(usize, &'a str)>>, id: &str) -> Vec<String> {
        map.get(id)
            .into_iter()
            .flatten()
            .filter(|(_, from)| *from != id)
            .map(|(_, from)| (*from).to_string())
            .collect()
    }

    /// The tasks whose dependencies name `task`.
    #[must_use]
    pub fn required_by(&self, task: &Task) -> Vec<String> {
        id_of(task).map_or_else(Vec::new, |id| Self::named(&self.required, id))
    }

    /// The tasks that relate to `task`, but not those it relates to itself (its own `related`, shown first).
    #[must_use]
    pub fn related_by(&self, task: &Task) -> Vec<String> {
        let Some(id) = id_of(task) else {
            return Vec::new();
        };
        let own: Vec<&str> = task.related().collect();
        self.related
            .get(id)
            .into_iter()
            .flatten()
            .copied()
            .filter(|(_, from)| *from != id && !own.contains(from))
            .map(|(_, from)| from.to_string())
            .collect()
    }

    /// The tasks that duplicate `task`.
    #[must_use]
    pub fn duplicated_by(&self, task: &Task) -> Vec<String> {
        id_of(task).map_or_else(Vec::new, |id| Self::named(&self.duplicated, id))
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
    archived: &dyn Fn(&str) -> Result<Option<Task>>,
    foreign: &dyn Fn(&ForeignReference) -> Option<ForeignDependency>,
    vocab: &Vocabulary,
) -> Result<TaskDetails> {
    let mut dependencies = Vec::new();
    for d in task.dependencies() {
        // The last task with the ID, as a dict of the tasks by ID has it
        let dependency = if let Some(live) = tasks.iter().rev().find(|t| id_of(t) == Some(d)) {
            Dependency {
                id: d.into(),
                status: live.status().map(String::from),
                archived: false,
            }
        } else if let Some(old) = archived(d)?.filter(|t| !t.is_empty()) {
            Dependency {
                id: d.into(),
                status: old.status().map(String::from),
                archived: true,
            }
        } else if let Some(ForeignDependency { status, .. }) =
            ForeignReference::parse(d).and_then(|other| foreign(&other))
        {
            // Another project's task, its status there (ADR-007 §7)
            Dependency {
                id: d.into(),
                status,
                archived: false,
            }
        } else {
            Dependency {
                id: d.into(),
                status: None,
                archived: false,
            }
        };
        dependencies.push(dependency);
    }
    let own: Vec<String> = task.related().map(String::from).collect();
    // The links pointing at it: the one rule the tasks route serves too (ATM-719)
    let links = Backlinks::of(tasks);
    let others = links.related_by(task);
    let duplicated_by = links.duplicated_by(task);
    Ok(TaskDetails {
        task: task.clone(),
        archived: is_archived,
        priority: vocab.priority_of(task),
        started_by: task.worker().map(String::from),
        dependencies,
        related: own.into_iter().chain(others).collect(),
        duplicated_by,
    })
}

/// `atm task details`: the tasks in full, archived ones too, in the order asked for.
///
/// # Errors
/// `NotFound` for an ID that is neither a working nor an archived task; any error reading the task data.
pub fn show_tasks(project: &Project, ids: &[TaskId]) -> Result<Vec<TaskDetails>> {
    let store = project.store();
    let tasks = store.list_tasks()?;
    let vocab = store.vocabulary()?;
    let archived = |id: &str| store.get_archived_task(id).map(Option::<&Task>::cloned);
    let runtime = crate::AtmRuntime::of_project(project);
    let foreign = |other: &ForeignReference| crate::foreign::status(&runtime, other);
    let mut views = Vec::new();
    for id in ids {
        // The store's own task, not a copy: a task is never related to itself
        let (task, is_archived) = match store.get_task(id.as_str())? {
            Some(task) => (task, false),
            None => match store.get_archived_task(id.as_str())? {
                Some(task) => (task, true),
                None => return Err(Error::NotFound(format!("no task {id}"))),
            },
        };
        let mut view = view_task(task, is_archived, &tasks, &archived, &foreign, vocab)?;
        // With task keys (ADR-007 §1): its key beside its UUID, and the tasks it names by their labels
        let record = store.record()?;
        if atm_common::keys::keys_format(record) {
            let archive: Vec<Task> = store.list_archived()?.into_iter().cloned().collect();
            let label = |id: &str| {
                atm_common::keys::resolve(record, &archive, id).map_or_else(
                    // Another project's task by its key there (ADR-007 §7)
                    |_| {
                        ForeignReference::parse(id)
                            .and_then(|other| crate::foreign::label(&runtime, &other))
                            .unwrap_or_else(|| id.to_string())
                    },
                    |f| {
                        atm_common::keys::label_of(
                            &atm_common::keys::with_key(record, f.task).into_value(),
                        )
                    },
                )
            };
            for d in &mut view.dependencies {
                d.id = label(&d.id);
            }
            view.related = view.related.iter().map(|r| label(r)).collect();
            view.duplicated_by = view.duplicated_by.iter().map(|r| label(r)).collect();
            view.task = atm_common::keys::with_key(record, &view.task);
        }
        views.push(view);
    }
    Ok(views)
}

#[cfg(test)]
mod tests;
