use atm_common::{
    ByteCount, CoordinationRecord, ProjectRecord, Result, Source, Task, TaskId, TaskReference,
};
use atm_db::working::{ChangeData, WorkLocation};
use atm_db::{ArchiveSupport, ChangeSet, HeldValue, Store, TaskPlace};

use crate::project::Project;

pub(crate) struct TaskScope {
    record: ProjectRecord,
    archive: ProjectRecord,
    here: WorkLocation,
    size: ByteCount,
    whole: bool,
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
            Source::Task(r) => task_of(r),
            Source::Item(_) => None,
        }))
}

fn add(tasks: &mut Vec<Task>, more: Vec<Task>) {
    for task in more {
        if !tasks.iter().any(|t| t.id() == task.id()) {
            tasks.push(task);
        }
    }
}

fn missing(tasks: &[Task], ids: impl IntoIterator<Item = TaskId>) -> Vec<TaskId> {
    let mut wanted: Vec<TaskId> = Vec::new();
    for id in ids {
        if !tasks.iter().any(|t| t.id() == Some(&id)) && !wanted.contains(&id) {
            wanted.push(id);
        }
    }
    wanted
}

fn first_copies(record: &ProjectRecord) -> Vec<&Task> {
    let mut seen = std::collections::HashSet::new();
    record
        .tasks()
        .iter()
        .filter(|t| t.id().is_some_and(|id| seen.insert(id)))
        .collect()
}

fn departures(
    from_before: &ProjectRecord,
    from_after: &ProjectRecord,
    other_before: &ProjectRecord,
    other_after: &ProjectRecord,
) -> Vec<(Task, Option<Task>)> {
    let mut leaving: Vec<(usize, Task, Option<Task>)> = first_copies(from_before)
        .into_iter()
        .filter_map(|before| {
            let id = before.id()?;
            if from_after.task(id).is_some() {
                return None;
            }
            let moved = other_after
                .tasks()
                .iter()
                .position(|t| t.id() == Some(id))
                .filter(|_| other_before.task(id).is_none());
            let into = moved.map(|at| other_after.tasks()[at].clone());
            Some((moved.unwrap_or(usize::MAX), before.clone(), into))
        })
        .collect();
    leaving.sort_by_key(|(at, _, _)| *at);
    leaving
        .into_iter()
        .map(|(_, before, into)| (before, into))
        .collect()
}

impl TaskScope {
    pub(crate) fn read(
        project: &Project,
        named: &[TaskId],
        local: &CoordinationRecord,
    ) -> Result<Self> {
        let store = project.store();
        let mut ids: Vec<TaskId> = named.to_vec();
        ids.extend(local.claimed());
        ids.extend(local.waiting_entries().into_iter().map(|(id, _)| id));
        ids.extend(local.resolutions().into_iter().map(|(id, _)| id));
        let ids = missing(&[], ids);
        let (Some(settings), Some(found)) = (
            store.settings_record().transpose()?,
            store.read_tasks(&ids).transpose()?,
        ) else {
            return Self::whole(store);
        };
        let mut tasks = found;
        for id in named {
            add(
                &mut tasks,
                store.tasks_naming(id).transpose()?.unwrap_or_default(),
            );
        }
        let wanted = missing(
            &tasks,
            tasks
                .iter()
                .flat_map(referenced)
                .cloned()
                .collect::<Vec<_>>(),
        );
        add(
            &mut tasks,
            store.read_tasks(&wanted).transpose()?.unwrap_or_default(),
        );
        let mut archived = Vec::new();
        for id in missing(&tasks, wanted) {
            if let Some(task) = store.get_archived_task(&id)? {
                archived.push(task.clone());
            }
        }
        for id in named {
            if !tasks.iter().any(|t| t.id() == Some(id))
                && let Some(task) = store.get_archived_task(id)?
            {
                archived.push(task.clone());
            }
        }
        Ok(Self {
            archive: store.archive_record()?.with_tasks(archived),
            record: settings.with_tasks(tasks),
            here: store.here(),
            size: store.stored_size().working,
            whole: false,
        })
    }

    pub(crate) fn with_dependencies_closed(mut self, project: &Project) -> Result<Self> {
        if self.whole {
            return Ok(self);
        }
        let store = project.store();
        let mut tried: Vec<TaskId> = Vec::new();
        loop {
            let held = self.record.tasks();
            let wanted: Vec<TaskId> = missing(
                held,
                held.iter()
                    .flat_map(Task::dependencies)
                    .filter_map(task_of)
                    .filter(|id| !tried.contains(id))
                    .cloned()
                    .collect::<Vec<_>>(),
            );
            if wanted.is_empty() {
                return Ok(self);
            }
            tried.extend(wanted.iter().cloned());
            let found = store.read_tasks(&wanted).transpose()?.unwrap_or_default();
            let mut tasks = self.record.tasks().to_vec();
            add(&mut tasks, found);
            self.record = self.record.with_tasks(tasks);
        }
    }

    pub(crate) fn with_highest_numbered(mut self, project: &Project) -> Result<Self> {
        if self.whole {
            return Ok(self);
        }
        let Some(highest) = project.store().highest_numbered().transpose()? else {
            return Self::whole(project.store());
        };
        let mut tasks = self.record.tasks().to_vec();
        add(&mut tasks, highest);
        self.record = self.record.with_tasks(tasks);
        Ok(self)
    }

    pub(crate) fn holding(project: &Project, values: &[HeldValue]) -> Result<Option<Self>> {
        let store = project.store();
        if matches!(store.archive_support(), ArchiveSupport::Kept) {
            return Ok(None);
        }
        let Some(settings) = store.settings_record().transpose()? else {
            return Ok(None);
        };
        let mut tasks = Vec::new();
        for value in values {
            let Some(holders) = store.tasks_holding(value).transpose()? else {
                return Ok(None);
            };
            add(&mut tasks, holders);
        }
        Ok(Some(Self {
            archive: settings.with_tasks(Vec::new()),
            record: settings.with_tasks(tasks),
            here: store.here(),
            size: store.stored_size().working,
            whole: false,
        }))
    }

    pub(crate) fn every_held_task(&self) -> Vec<TaskId> {
        self.record
            .tasks()
            .iter()
            .filter_map(|t| t.id().cloned())
            .collect()
    }

    pub(crate) fn every_task(project: &Project) -> Result<Self> {
        Self::whole(project.store())
    }

    fn whole(store: &dyn Store) -> Result<Self> {
        Ok(Self {
            archive: store.archive_record()?,
            record: store.record()?.clone(),
            here: store.here(),
            size: store.stored_size().working,
            whole: true,
        })
    }

    pub(super) fn is_whole(&self) -> bool {
        self.whole
    }

    pub(crate) fn change_data(&self, coordination: CoordinationRecord) -> ChangeData {
        let archive = self.archive.clone();
        let mut work = ChangeData::new(
            self.record.clone(),
            self.here.clone(),
            self.size,
            Box::new(move || Ok(archive.clone())),
        );
        work.coordination = coordination;
        work
    }

    pub(crate) fn changes(&self, after: &ProjectRecord, touched: &[TaskId]) -> ChangeSet {
        let mut changes = ChangeSet::default();
        for id in touched {
            if let (Some(before), Some(now)) = (self.record.task(id), after.task(id)) {
                changes.update(before.clone(), now.clone());
            }
        }
        changes
    }

    pub(crate) fn changes_of(&self, work: &ChangeData) -> ChangeSet {
        let mut changes = self.changes_making(&work.record, &self.every_held_task(), &[]);
        let archive_after = work.changed_archive();
        let empty = self.archive.with_tasks(Vec::new());
        let to_archive = archive_after.unwrap_or(&empty);
        for (before, moved) in departures(&self.record, &work.record, &self.archive, to_archive) {
            changes.remove(TaskPlace::Working, before, moved);
        }
        let Some(archive_after) = archive_after else {
            return changes;
        };
        changes.change_archive_settings(
            self.archive.with_tasks(Vec::new()),
            archive_after.with_tasks(Vec::new()),
        );
        for before in first_copies(&self.archive) {
            if let Some(after) = before.id().and_then(|id| archive_after.task(id)) {
                changes.update_archived(before.clone(), after.clone());
            }
        }
        for (before, moved) in departures(&self.archive, archive_after, &self.record, &work.record)
        {
            changes.remove(TaskPlace::Archive, before, moved);
        }
        changes
    }

    pub(crate) fn changes_making(
        &self,
        after: &ProjectRecord,
        touched: &[TaskId],
        created: &[TaskId],
    ) -> ChangeSet {
        let mut changes = self.changes(after, touched);
        for id in created {
            if let Some(task) = after.task(id) {
                changes.create(task.clone());
            }
        }
        if after.collection() == atm_common::Collection::Tasks {
            changes.change_settings(
                self.record.with_tasks(Vec::new()),
                after.with_tasks(Vec::new()),
            );
        }
        changes
    }
}

#[cfg(test)]
mod tests;
