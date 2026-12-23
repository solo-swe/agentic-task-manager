//! A store's working copy for one change (docs/layered-architecture.md §3.3):
//! what atm-lib reads and changes inside a store's `change`, and what the store then writes. Until the code that
//! still takes the whole project record has moved, the copy is the whole record.

use std::rc::Rc;

use atm_common::{
    BranchName, Collection, CoordinationRecord, Error, ProjectRecord, Result, Task, WorktreePath,
};
use serde_json::Value;

/// Where a change runs: its working copy and the branch checked out there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkLocation {
    /// The working copy's folder, for a store that has them.
    pub worktree: Option<WorktreePath>,
    /// The branch checked out there (a detached `HEAD`'s short SHA), outside git none.
    pub branch: Option<BranchName>,
}

/// One of a clone's working copies (a git worktree, for the JSON-in-git store), served as `{path, branch, main}`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct WorkingCopy {
    /// Its folder.
    pub path: String,
    /// The branch checked out there (a detached `HEAD`'s short SHA); none when git's `HEAD` can't be read.
    pub branch: Option<BranchName>,
    /// Whether it is the clone's main working copy, whose task file is the project's.
    pub main: bool,
}

/// The data one change works on, to read and change in place.
pub struct ChangeData {
    /// The project's record: its settings and its working tasks.
    pub record: ProjectRecord,
    /// The project's local record ([`crate::LocalRecord`]), to read and change in place: the project holds it for the
    /// change and writes it after the store; empty until then.
    pub coordination: CoordinationRecord,
    here: WorkLocation,
    size: atm_common::ByteCount,
    load_archive: Rc<dyn Fn() -> Result<Value>>,
    archive: Option<ProjectRecord>,
    before_archive: Option<ProjectRecord>,
    archive_first: bool,
    deferred: Option<Error>,
}

impl ChangeData {
    /// The working copy of a change: the record as read, where it runs, the task data's size, and how to read the
    /// archive's record (only when the change asks for it).
    #[must_use]
    pub fn new(
        record: ProjectRecord,
        here: WorkLocation,
        size: atm_common::ByteCount,
        archive: Box<dyn Fn() -> Result<Value>>,
    ) -> Self {
        Self {
            record,
            coordination: CoordinationRecord::default(),
            here,
            size,
            load_archive: Rc::from(archive),
            archive: None,
            before_archive: None,
            archive_first: false,
            deferred: None,
        }
    }

    /// The working tasks, to read and change in place.
    pub fn tasks(&mut self) -> &mut Vec<Task> {
        self.record.tasks_mut()
    }

    /// Where the change runs.
    #[must_use]
    pub fn here(&self) -> &WorkLocation {
        &self.here
    }

    /// How big the working task data was when it was read (the archive hint).
    #[must_use]
    pub fn size(&self) -> atm_common::ByteCount {
        self.size
    }

    /// The archive (its settings and the archived tasks), to read and change in place; read on first use.
    ///
    /// # Errors
    /// When the archive exists but can't be read.
    pub fn archive(&mut self) -> Result<&mut ProjectRecord> {
        let archive = if let Some(archive) = self.archive.take() {
            archive
        } else {
            let archive: ProjectRecord =
                serde_json::from_value((self.load_archive)()?).map_err(|_| {
                    Error::failed(
                        "the archive is not valid (expected an object with a 'tasks' list)",
                    )
                })?;
            self.before_archive = Some(archive.clone());
            archive
        };
        Ok(self.archive.insert(archive))
    }

    /// This change moves tasks from the working tasks into the archive: the archive is written first, so a crash
    /// between the two writes leaves a task in both, never in neither (DM-5.2).
    pub fn moving_into_archive(&mut self) {
        self.archive_first = true;
    }

    /// Whether the archive goes first.
    #[must_use]
    pub fn archive_first(&self) -> bool {
        self.archive_first
    }

    /// The archive, when it was asked for and changed: the store writes it then, and only then.
    #[must_use]
    pub fn changed_archive(&self) -> Option<&ProjectRecord> {
        self.archive
            .as_ref()
            .filter(|a| Some(*a) != self.before_archive.as_ref())
    }

    /// Report `error` once the change is written (a lease that expired is written as expired, then reported).
    pub fn defer(&mut self, error: Error) {
        self.deferred = Some(error);
    }

    /// The error a change deferred, if any.
    #[must_use]
    pub fn take_deferred(&mut self) -> Option<Error> {
        self.deferred.take()
    }

    /// The part of this change's data that holds `collection`'s tasks (ADR-020), for a [`crate::StoreView`]'s change
    /// to run on: its record as [`collection_record`] gives it, its archive read through this one's, filtered the
    /// same way, and the local record moved over. [`ChangeData::absorb`] puts it back.
    #[must_use]
    pub fn part(&mut self, collection: Collection) -> ChangeData {
        let load = Rc::clone(&self.load_archive);
        let mut part = ChangeData::new(
            collection_record(&self.record, collection),
            self.here.clone(),
            self.size,
            Box::new(move || {
                let mut document = load()?;
                if let Some(tasks) = document.get_mut("tasks").and_then(Value::as_array_mut) {
                    tasks.retain(|task| collection_of_stored(task) == collection);
                }
                Ok(document)
            }),
        );
        part.coordination = std::mem::take(&mut self.coordination);
        part
    }

    /// `part` (from [`ChangeData::part`] on `collection`) back in this change's data: its tasks in place of the
    /// collection's, each new one of the collection, and the other collections' as they were; its archived tasks in
    /// place of the collection's, when it changed them; its local record and the error it deferred. Settings change
    /// only in a view of the tasks: another collection has none of its own.
    ///
    /// # Errors
    /// `Refused` when `part` moved a task into another collection, or a view of another collection than the tasks
    /// changed the settings; the archive can't be read.
    pub fn absorb(&mut self, mut part: ChangeData, collection: Collection) -> Result<()> {
        self.coordination = std::mem::take(&mut part.coordination);
        if let Some(error) = part.take_deferred() {
            self.defer(error);
        }
        if collection != Collection::Tasks
            && settings_of(&collection_record(&self.record, collection))
                != settings_of(&part.record)
        {
            return Err(Error::Refused(format!(
                "the {} collection has no settings of its own: change them on the tasks",
                collection.name()
            )));
        }
        let own = of_collection(std::mem::take(part.record.tasks_mut()), collection)?;
        let others = self
            .record
            .tasks()
            .iter()
            .filter(|task| task.collection() != collection)
            .cloned();
        let tasks = if collection == Collection::Tasks {
            own.into_iter().chain(others).collect()
        } else {
            others.chain(own).collect()
        };
        self.record = if collection == Collection::Tasks {
            part.record.with_tasks(tasks)
        } else {
            let mut record = self.record.with_tasks(tasks);
            // The IDs of a file from before task keys are the whole store's, the next one too
            if let Some(next) = part.record.next_id()
                && record.next_id() != Some(next)
            {
                record.set_next_id(next);
            }
            record
        };
        if let Some(changed) = part.changed_archive().cloned() {
            let first = part.archive_first();
            let archive = self.archive()?;
            let own = of_collection(changed.tasks().to_vec(), collection)?;
            let kept: Vec<Task> = archive
                .tasks()
                .iter()
                .filter(|task| task.collection() != collection)
                .cloned()
                .collect();
            let tasks = kept.into_iter().chain(own).collect();
            *archive = if collection == Collection::Tasks {
                changed.with_tasks(tasks)
            } else {
                archive.with_tasks(tasks)
            };
            if first {
                self.moving_into_archive();
            }
        }
        Ok(())
    }
}

/// `record` as a view of `collection` reads it (ADR-020): the collection's tasks in the record as stored. Another
/// collection than the tasks has the record's settings saying it, and numbers its own (no `meta.next_number`).
#[must_use]
pub fn collection_record(record: &ProjectRecord, collection: Collection) -> ProjectRecord {
    let tasks = record
        .tasks()
        .iter()
        .filter(|task| task.collection() == collection)
        .cloned()
        .collect();
    let mut part = record.with_tasks(tasks);
    if collection != Collection::Tasks {
        part.set_info(record.info().clone().of_collection(collection));
        part.clear_next_number();
    }
    part
}

/// `record`'s settings, without its counters: the next number and the archive's count, which its store keeps for each
/// collection itself, and the next ID of a file from before task keys, the whole store's.
fn settings_of(record: &ProjectRecord) -> atm_common::ProjectInfo {
    let mut settings = ProjectRecord::of(record.info().clone(), Vec::new());
    settings.clear_next_number();
    settings.clear_archived_count();
    settings.clear_next_id();
    settings.info().clone()
}

/// The collection a stored task belongs to: its `collection`, `tasks` when it says none or one atm can't read.
fn collection_of_stored(task: &Value) -> Collection {
    task.get("collection")
        .and_then(|c| serde_json::from_value(c.clone()).ok())
        .unwrap_or_default()
}

/// `tasks`, each of `collection`: a new one (none said) takes it.
///
/// # Errors
/// `Refused` for a task that says another collection: a task never moves.
fn of_collection(mut tasks: Vec<Task>, collection: Collection) -> Result<Vec<Task>> {
    for task in &mut tasks {
        if task.collection() != collection && task.collection() != Collection::Tasks {
            return Err(moved(collection));
        }
        if task.collection() == Collection::Tasks && collection != Collection::Tasks {
            task.set_collection(collection);
        }
    }
    Ok(tasks)
}

fn moved(collection: Collection) -> Error {
    Error::Refused(format!(
        "a task stays in its collection: the change moved one out of {}",
        collection.name()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn working() -> ChangeData {
        ChangeData::new(
            serde_json::from_value(json!({"meta": {}, "tasks": [{"id": "T-1"}]})).unwrap(),
            WorkLocation {
                worktree: None,
                branch: None,
            },
            atm_common::ByteCount::new(10),
            Box::new(|| Ok(json!({"meta": {}, "tasks": []}))),
        )
    }

    #[test]
    fn the_archive_is_read_only_when_asked_and_written_only_when_changed() {
        let mut w = working();
        assert!(w.changed_archive().is_none());
        w.archive().unwrap();
        assert!(w.changed_archive().is_none());
        w.archive()
            .unwrap()
            .tasks_mut()
            .push(serde_json::from_value::<Task>(json!({"id": "T-0"})).unwrap());
        w.moving_into_archive();
        assert!(w.changed_archive().is_some() && w.archive_first());
        // An archive that isn't task data, or can't be read, is refused
        let mut refused = working();
        refused.load_archive = Rc::new(|| Ok(json!([1])));
        assert!(
            refused
                .archive()
                .unwrap_err()
                .to_string()
                .contains("the archive is not valid")
        );
        refused.load_archive = Rc::new(|| Err(Error::failed("unreadable")));
        assert_eq!(refused.archive().unwrap_err(), Error::failed("unreadable"));
    }

    #[test]
    fn tasks_are_changed_in_place_and_errors_wait_for_the_write() {
        let mut w = working();
        w.tasks()
            .push(serde_json::from_value::<Task>(json!({"id": "T-2"})).unwrap());
        assert_eq!(w.record.tasks().len(), 2);
        w.defer(Error::failed("later"));
        assert_eq!(w.take_deferred(), Some(Error::failed("later")));
        assert_eq!(
            (w.size(), w.here().branch.clone()),
            (atm_common::ByteCount::new(10), None)
        );
    }
}
