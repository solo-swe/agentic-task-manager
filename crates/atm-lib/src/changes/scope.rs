use atm_common::{
    ByteCount, CoordinationRecord, ProjectRecord, Result, Source, Task, TaskId, TaskReference,
};
use atm_db::working::{ChangeData, WorkLocation};
use atm_db::{ChangeSet, Store};

use crate::project::Project;

pub(super) struct TaskScope {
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
    pub(super) fn read(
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

    pub(super) fn every_task(project: &Project) -> Result<Self> {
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

    pub(super) fn change_data(&self, coordination: CoordinationRecord) -> ChangeData {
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

    pub(super) fn changes(&self, after: &ProjectRecord, touched: &[TaskId]) -> ChangeSet {
        let mut changes = ChangeSet::default();
        for id in touched {
            if let (Some(before), Some(now)) = (self.record.task(id), after.task(id)) {
                changes.update(before.clone(), now.clone());
            }
        }
        changes
    }
}

#[cfg(test)]
mod tests;
