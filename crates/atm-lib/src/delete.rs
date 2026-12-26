use std::collections::HashSet;

use atm_common::ids::task_key;
use atm_common::{
    Actor, Error, ForeignReference, Instant, Kind, ProjectRecord, Result, Task, TaskId,
    TaskReference, Vocabulary,
};
use atm_db::working::ChangeData;
use atm_db::{Query, TaskPlace};
use serde::Serialize;

use crate::Project;

/// One task taken out of the task file or the archive: `{id, key, name, archived}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskRemoval {
    pub id: Option<TaskId>,
    /// How it is shown: its key, or its ID in a file from before task keys.
    pub key: String,
    /// Empty for a task without one.
    pub name: String,
    /// Whether it was taken out of the archive.
    pub archived: bool,
}

impl TaskRemoval {
    fn of(task: &Task, key: &str, archived: bool) -> Self {
        Self {
            id: task.id().cloned(),
            key: key.to_string(),
            name: task.name().unwrap_or_default().to_string(),
            archived,
        }
    }
}

/// What `atm task delete` took out, in the order the tasks were named: `{deleted: […]}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeletionReport {
    pub deleted: Vec<TaskRemoval>,
}

fn history_of(task: &Task) -> Vec<&'static str> {
    [
        (task.commit().is_some(), "a commit"),
        (task.code_reviews().next().is_some(), "code reviews"),
        (task.pull_request().is_some(), "a pull request"),
        (task.notes().next().is_some(), "notes"),
    ]
    .into_iter()
    .filter(|(has, _)| *has)
    .map(|(_, words)| words)
    .collect()
}

fn waits_for(task: &Task, reference: &TaskReference) -> bool {
    task.dependencies().any(|d| d == reference)
}

fn key_of(record: &ProjectRecord, task: &Task) -> String {
    match (record.key(), task.number()) {
        (Some(prefix), Some(n)) => task_key(prefix.as_str(), n),
        _ => task.id().map(ToString::to_string).unwrap_or_default(),
    }
}

/// Delete the tasks `ids` (their IDs as stored: the CLI resolves keys first), each from the working tasks or the
/// archive. Nothing is deleted when any is refused, and every reason is given.
///
/// # Errors
/// No such task; refused (`Error::Refused`): a task in progress or claimed, one another task waits for (named), or,
/// without `force`, one with history worth keeping (said which); task data that can't be read or written.
pub fn delete_tasks(project: &mut Project, ids: &[TaskId], force: bool) -> Result<DeletionReport> {
    let mut seen = HashSet::new();
    let ids: Vec<TaskId> = ids.iter().filter(|id| seen.insert(*id)).cloned().collect();
    if ids.is_empty() {
        return Err(Error::Invalid("say which tasks to delete".into()));
    }
    let foreign = foreign_dependents(project, &ids)?;
    let by = project.review_actor();
    let now = project.now();
    crate::changes::change_every_task(project, |work: &mut ChangeData| {
        let archive = work.archive()?.clone();
        let live: Vec<Task> = work.tasks().clone();
        let found = ProjectTasks {
            live: &live,
            archived: archive.tasks(),
        };
        let gone = refused_or_gone(work, &found, &ids, &foreign, force, now)?;
        bury(work, &gone, &by, now)?;
        Ok(DeletionReport {
            deleted: gone
                .iter()
                .map(|(t, key, archived)| TaskRemoval::of(t, key, *archived))
                .collect(),
        })
    })
}

struct ProjectTasks<'a> {
    live: &'a [Task],
    archived: &'a [Task],
}

impl ProjectTasks<'_> {
    fn get(&self, id: &TaskId) -> Option<(Task, bool)> {
        let is = |t: &&Task| t.id() == Some(id);
        self.live
            .iter()
            .find(is)
            .map(|t| (t.clone(), false))
            .or_else(|| self.archived.iter().find(is).map(|t| (t.clone(), true)))
    }
}

fn foreign_dependents(project: &Project, ids: &[TaskId]) -> Result<Vec<(TaskId, String)>> {
    let own_id = project.store().settings_record()?.project_id().cloned();
    let Some(own_id) = own_id else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    let every_place = Query::new().in_places(&[TaskPlace::Working, TaskPlace::Archive]);
    let others = crate::foreign::other_projects(project);
    for (other, record) in others
        .iter()
        .filter_map(|o| Some((o, o.data().settings().ok()?)))
    {
        let tasks = other.data().tasks(&every_place).unwrap_or_default();
        for task in &tasks {
            for id in ids {
                let Some(reference) = ForeignReference::of(&own_id, id) else {
                    continue;
                };
                if waits_for(task, &TaskReference::Foreign(reference)) {
                    found.push((id.clone(), key_of(&record, task)));
                }
            }
        }
    }
    Ok(found)
}

fn refused_or_gone(
    work: &ChangeData,
    found: &ProjectTasks,
    ids: &[TaskId],
    foreign: &[(TaskId, String)],
    force: bool,
    now: Instant,
) -> Result<Vec<(Task, String, bool)>> {
    let unknown: Vec<&str> = ids
        .iter()
        .filter(|id| found.get(id).is_none())
        .map(TaskId::as_str)
        .collect();
    if !unknown.is_empty() {
        return Err(Error::NotFound(format!("no task {}", unknown.join(", "))));
    }
    let vocabulary = Vocabulary::of_record(&work.record)?;
    let mut refusals = Vec::new();
    let mut gone = Vec::new();
    for (id, (task, in_archive)) in ids.iter().filter_map(|id| Some((id, found.get(id)?))) {
        let key = key_of(&work.record, &task);
        if !in_archive && task.kind(&vocabulary) == Some(Kind::Active) {
            refusals.push(format!("{key} is in progress"));
        }
        if let Some(claim) = work.coordination.claim(id)
            && let Some(agent) = claim.holder(now)
        {
            refusals.push(format!("{key} is claimed by {agent}"));
        }
        let reference = TaskReference::Task(id.clone());
        let dependents: Vec<String> = found
            .live
            .iter()
            .chain(found.archived)
            .filter(|t| {
                !t.id().is_some_and(|other| ids.contains(other)) && waits_for(t, &reference)
            })
            .map(|t| key_of(&work.record, t))
            .chain(
                foreign
                    .iter()
                    .filter(|(of, _)| of == id)
                    .map(|(_, key)| key.clone()),
            )
            .collect();
        if !dependents.is_empty() {
            refusals.push(format!("{key} is waited for by {}", dependents.join(", ")));
        }
        let history = history_of(&task);
        if !force && !history.is_empty() {
            refusals.push(format!(
                "{key} has {} (--force deletes it anyway)",
                history.join(", ")
            ));
        }
        gone.push((task, key, in_archive));
    }
    if refusals.is_empty() {
        Ok(gone)
    } else {
        Err(Error::Refused(format!(
            "nothing deleted: {}",
            refusals.join("; ")
        )))
    }
}

fn bury(
    work: &mut ChangeData,
    gone: &[(Task, String, bool)],
    by: &Actor,
    now: Instant,
) -> Result<()> {
    let gone_ids: Vec<Option<&TaskId>> = gone.iter().map(|(t, _, _)| t.id()).collect();
    let without = |t: &Task| !gone_ids.contains(&t.id());
    work.tasks().retain(without);
    if gone.iter().any(|(_, _, archived)| *archived) {
        work.archive()?.tasks_mut().retain(without);
    }
    let highest = gone.iter().filter_map(|(t, _, _)| t.number()).max();
    if let Some(highest) = highest
        && work.record.next_number().unwrap_or(0) <= highest
    {
        work.record.set_next_number(highest + 1);
    }
    for (task, key, _) in gone {
        work.record.bury(task.id(), key, now, by);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
