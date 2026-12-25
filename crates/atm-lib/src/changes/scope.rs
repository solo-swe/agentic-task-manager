use atm_common::{
    ByteCount, CoordinationRecord, ProjectRecord, Result, Source, Task, TaskId, TaskReference,
};
use atm_db::working::{ChangeData, WorkLocation};
use atm_db::{ArchiveSupport, ChangeSet, HeldValue, Store};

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
            archive: settings.with_tasks(archived),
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
        let record = store.record()?.clone();
        let archived = store.list_archived()?.into_iter().cloned().collect();
        Ok(Self {
            archive: record.with_tasks(archived),
            record,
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
        for after in work
            .changed_archive()
            .map(ProjectRecord::tasks)
            .unwrap_or_default()
        {
            if let Some(before) = after.id().and_then(|id| self.archive.task(id)) {
                changes.update_archived(before.clone(), after.clone());
            }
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
