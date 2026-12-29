use std::cell::RefCell;
use std::sync::Arc;

use atm_common::home::write_text_atomic;
use atm_common::timings::phase;
use atm_common::{
    ChangeCursor, Collection, Error, FileStamp, PathText, ProjectRecord, Result, Task, Vocabulary,
};
use serde_json::Value;

use super::files::{
    self, TaskFile, archive_document, load_archive, load_tasks_tolerant, read_task_text,
    tasks_of_text,
};
use super::lock;
use super::paths::Paths;
use super::preserve::preserved_text;
use super::setup;
use crate::change_set::ChangeSet;
use crate::collection_parts::{inbox_part, merged, tasks_part};
use crate::git::checked_out_branch;
use crate::interface::Problems;
use crate::working::{ChangeData, WorkLocation};

/// A project's task files (ADR-020: `tasks.json`, and the inbox's `inbox.json`, with their archives), read once into
/// one record whose items say their collection, and written back each to its collection's file under the folder's
/// lock. What it read is kept until it writes, which keeps what it wrote, or until it is told to forget it with the
/// files changed since.
///
/// A malformed file is read as far as it can be, to show it (T-377), what is wrong with it in its problems; a change to
/// it is refused with what is wrong, as every write reads the files strictly.
#[derive(Debug)]
pub struct TaskFiles {
    pub paths: Paths,
    snapshot: RefCell<Option<Result<Arc<TaskSnapshot>>>>,
    archive: RefCell<Option<Result<Arc<Vec<Task>>>>>,
    read_at: RefCell<Option<ChangeCursor>>,
    held_writes: RefCell<Option<Vec<ChangeSet>>>,
    held_archive: RefCell<Option<ProjectRecord>>,
    as_read: RefCell<Option<Arc<TaskSnapshot>>>,
}

#[derive(Debug)]
pub struct TaskSnapshot {
    pub file: TaskFile,
    pub inbox: ProjectRecord,
    pub problems: Problems,
    pub(super) text: Option<StoredTexts>,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct StoredTexts {
    tasks: Option<String>,
    inbox: Option<String>,
}

struct CollectionWrites {
    inbox: Option<ProjectRecord>,
    tasks_archive: Option<ProjectRecord>,
    inbox_archive: Option<ProjectRecord>,
}

impl TaskFiles {
    pub fn new(paths: Paths) -> Self {
        Self {
            paths,
            snapshot: RefCell::new(None),
            archive: RefCell::new(None),
            read_at: RefCell::new(None),
            held_writes: RefCell::new(None),
            held_archive: RefCell::new(None),
            as_read: RefCell::new(None),
        }
    }

    pub fn inbox_paths(&self) -> Paths {
        self.paths.of_collection(Collection::Inbox)
    }

    pub fn exists(&self) -> bool {
        self.paths.tasks.is_file()
    }

    pub fn cursor(&self) -> ChangeCursor {
        let stamp = |file: &std::path::Path| {
            FileStamp::of(file).map_or_else(String::new, |s| format!("{}-{}", s.size, s.modified))
        };
        ChangeCursor::of_text(format!(
            "{}:{}:{}",
            stamp(&self.paths.tasks),
            stamp(&self.paths.inbox()),
            stamp(&self.paths.archive())
        ))
    }

    /// Forgets what it read when the files changed since it first read them, and says whether it did.
    pub fn forget_reads(&self) -> bool {
        if self
            .read_at
            .borrow()
            .as_ref()
            .is_some_and(|read_at| *read_at == self.cursor())
        {
            return false;
        }
        *self.snapshot.borrow_mut() = None;
        *self.archive.borrow_mut() = None;
        *self.read_at.borrow_mut() = None;
        true
    }

    fn reading(&self) {
        if self.read_at.borrow().is_none() {
            *self.read_at.borrow_mut() = Some(self.cursor());
        }
    }

    pub fn snapshot(&self) -> Result<Arc<TaskSnapshot>> {
        if let Some(kept) = self.snapshot.borrow().as_ref() {
            return kept.clone();
        }
        self.reading();
        let read = self
            .read_strictly()
            .or_else(|refusal| self.read_as_far_as_it_can_be(&refusal))
            .map(Arc::new);
        *self.snapshot.borrow_mut() = Some(read.clone());
        read
    }

    pub fn archive(&self) -> Result<Arc<Vec<Task>>> {
        if let Some(kept) = self.archive.borrow().as_ref() {
            return kept.clone();
        }
        self.reading();
        let read = self.read_archive().map(Arc::new);
        *self.archive.borrow_mut() = Some(read.clone());
        read
    }

    fn read_archive(&self) -> Result<Vec<Task>> {
        let mut archive = load_archive(&self.paths)?;
        archive.extend(
            load_archive(&self.inbox_paths())?
                .into_iter()
                .map(|mut item| {
                    item.set_collection(Collection::Inbox);
                    item
                }),
        );
        Ok(archive)
    }

    fn read_strictly(&self) -> Result<TaskSnapshot> {
        let text = StoredTexts {
            tasks: read_task_text(&self.paths)?,
            inbox: read_task_text(&self.inbox_paths())?,
        };
        let (tasks, inbox) = self.parsed(&text)?;
        Ok(TaskSnapshot {
            file: TaskFile {
                record: merged(tasks.record, &inbox),
                vocabulary: tasks.vocabulary,
            },
            inbox,
            problems: Problems::default(),
            text: Some(text),
        })
    }

    fn parsed(&self, text: &StoredTexts) -> Result<(TaskFile, ProjectRecord)> {
        let _every = phase(atm_common::timings::EVERY_ITEM_READ);
        let tasks = tasks_of_text(text.tasks.as_deref(), &self.paths)?;
        let inbox = tasks_of_text(text.inbox.as_deref(), &self.inbox_paths())?;
        Ok((tasks, inbox.record))
    }

    pub(super) fn read_as_far_as_it_can_be(&self, refusal: &Error) -> Result<TaskSnapshot> {
        let _every = phase(atm_common::timings::EVERY_ITEM_READ);
        let inbox_paths = self.inbox_paths();
        let (tasks, mut problems) = load_tasks_tolerant(&self.paths)?;
        let (inbox, inbox_problems) = load_tasks_tolerant(&inbox_paths)?;
        problems.file.extend(
            inbox_problems
                .file
                .into_iter()
                .map(|problem| format!("{}: {problem}", inbox_paths.tasks.shown())),
        );
        problems.tasks.extend(inbox_problems.tasks);
        if problems.file.is_empty() && problems.tasks.is_empty() {
            problems.file.push(refusal.to_string());
        }
        Ok(TaskSnapshot {
            file: TaskFile {
                record: merged(tasks.record, &inbox.record),
                vocabulary: tasks.vocabulary,
            },
            inbox: inbox.record,
            problems,
            text: None,
        })
    }

    pub fn write_change_set(&self, changes: ChangeSet) -> Result<()> {
        if self.held_writes.borrow().is_some() {
            self.hold(changes)
        } else {
            self.write_all(vec![changes])
        }
    }

    /// `work`, its writes held and written when it ends, each file once: those made before a write failed, too.
    pub fn batch<T>(&self, work: impl FnOnce() -> Result<T>) -> Result<T> {
        if self.held_writes.borrow().is_some() {
            return work();
        }
        *self.held_writes.borrow_mut() = Some(Vec::new());
        let done = work();
        let held = self.held_writes.borrow_mut().take().unwrap_or_default();
        if held.is_empty() {
            return done;
        }
        *self.snapshot.borrow_mut() = self.as_read.borrow_mut().take().map(Ok);
        if self.held_archive.borrow_mut().take().is_some() {
            *self.archive.borrow_mut() = None;
        }
        let written = self.write_all(held);
        let value = done?;
        written.map(|()| value)
    }

    fn hold(&self, changes: ChangeSet) -> Result<()> {
        let read = self.snapshot()?;
        if read.text.is_some() && self.as_read.borrow().is_none() {
            *self.as_read.borrow_mut() = Some(Arc::clone(&read));
        }
        let archive_held = self.held_archive.borrow().clone();
        let paths = self.paths.clone();
        let mut work = ChangeData::new(
            read.file.record.clone(),
            WorkLocation::default(),
            atm_common::ByteCount::of_file(&self.paths.tasks),
            Box::new(move || {
                archive_held
                    .clone()
                    .map_or_else(|| merged_archive(&paths), Ok)
            }),
        );
        changes.apply_to_data(&mut work)?;
        if let Some(archive) = work.changed_archive() {
            *self.archive.borrow_mut() = Some(Ok(Arc::new(archive.tasks().to_vec())));
            *self.held_archive.borrow_mut() = Some(archive.clone());
        }
        let record = std::mem::take(&mut work.record);
        let vocabulary = Vocabulary::of_record(&record)?;
        let inbox = inbox_part(&record, &read.inbox);
        *self.snapshot.borrow_mut() = Some(Ok(Arc::new(TaskSnapshot {
            file: TaskFile { record, vocabulary },
            inbox,
            problems: Problems::default(),
            text: None,
        })));
        if let Some(held) = self.held_writes.borrow_mut().as_mut() {
            held.push(changes);
        }
        Ok(())
    }

    fn write_all(&self, sets: Vec<ChangeSet>) -> Result<()> {
        let mut once = Some(sets);
        self.apply(&mut |work: &mut ChangeData| {
            let sets = once
                .take()
                .ok_or_else(|| Error::failed("the change ran twice"))?;
            sets.iter().try_for_each(|set| set.apply_to_data(work))
        })
    }

    pub fn create(&self, record: &ProjectRecord) -> Result<()> {
        let folder = &self.paths.dir;
        let _lock = if folder.is_dir() {
            Some(lock::lock(folder, None)?)
        } else {
            None
        };
        if self.exists() {
            return Err(Error::failed(format!(
                "{} exists already",
                self.paths.tasks.shown()
            )));
        }
        std::fs::create_dir_all(folder)
            .map_err(|e| Error::failed(format!("{}: {e}", folder.shown())))?;
        write_text_atomic(
            &self.paths.tasks,
            &(atm_common::json_text::to_json(record) + "\n"),
        )
        .map_err(|e| Error::failed(format!("{}: {e}", self.paths.tasks.shown())))?;
        *self.snapshot.borrow_mut() = None;
        *self.read_at.borrow_mut() = None;
        Ok(())
    }

    pub fn relative_tasks(&self) -> std::path::PathBuf {
        self.paths
            .tasks
            .strip_prefix(&self.paths.root)
            .map_or_else(|_| self.paths.tasks.clone(), std::path::Path::to_path_buf)
    }

    fn write_tasks(
        &self,
        record: &ProjectRecord,
        read: &ProjectRecord,
        stored: Option<&str>,
    ) -> Result<String> {
        let serializing = phase("write: serialize tasks.json");
        let text = preserved_text(stored, read, record);
        drop(serializing);
        if stored == Some(text.as_str()) || record == read {
            return Ok(stored.map_or(text, String::from));
        }
        let _writing = phase("write: tasks.json to disk");
        write_text_atomic(&self.paths.tasks, &text)
            .map_err(|e| Error::failed(format!("{}: {e}", self.paths.tasks.shown())))?;
        Ok(text)
    }

    fn write_archives(
        &self,
        tasks: Option<&ProjectRecord>,
        inbox: Option<&ProjectRecord>,
    ) -> Result<()> {
        if let Some(archive) = tasks {
            write_archive(&self.paths, archive)?;
            setup::ensure_archive_merge(&self.paths)?;
        }
        if let Some(archive) = inbox {
            write_archive(&self.inbox_paths(), archive)?;
        }
        Ok(())
    }

    fn collection_writes(
        &self,
        read: &ProjectRecord,
        inbox_read: &ProjectRecord,
        work: &ChangeData,
    ) -> Result<CollectionWrites> {
        let inbox_paths = self.inbox_paths();
        let mut inbox = inbox_part(&work.record, inbox_read);
        let (tasks_archive, inbox_archive) = match work.changed_archive() {
            Some(archive) => {
                let inbox_archive = archive_record(&inbox_paths)?;
                let tasks_archive = tasks_part(archive);
                let items = inbox_part(archive, &inbox_archive);
                (
                    (tasks_archive != archive_record(&self.paths)?).then_some(tasks_archive),
                    (items != inbox_archive).then_some(items),
                )
            }
            None => (None, None),
        };
        let inbox_changed = inbox != inbox_part(read, inbox_read);
        if (inbox_changed || inbox_archive.is_some()) && files::in_inbox_shape(&inbox_paths) {
            return Err(Error::failed(format!(
                "{} is still the inbox's own file: atm db migrate rewrites it as a task file first",
                inbox_paths.tasks.shown()
            )));
        }
        if inbox_changed {
            let kept = inbox_archive.as_ref().map_or_else(
                || load_archive(&inbox_paths),
                |archive| Ok(archive.tasks().to_vec()),
            )?;
            let next = atm_common::keys::next_task_number(&inbox, &kept)?;
            inbox.set_next_number(next);
        }
        Ok(CollectionWrites {
            inbox: inbox_changed.then_some(inbox),
            tasks_archive,
            inbox_archive,
        })
    }

    pub fn apply(&self, change: &mut dyn FnMut(&mut ChangeData) -> Result<()>) -> Result<()> {
        let _applied = phase("store: the whole change");
        let locking = phase("store: lock");
        let _lock = lock::lock(&self.paths.dir, None)?;
        drop(locking);
        let loading = phase("store: tasks.json under the lock");
        let inbox_paths = self.inbox_paths();
        let stored = StoredTexts {
            tasks: read_task_text(&self.paths)?,
            inbox: read_task_text(&inbox_paths)?,
        };
        let kept = self.snapshot.borrow_mut().take().and_then(Result::ok);
        let (read, inbox_read) = match kept {
            Some(snapshot) if snapshot.text.as_ref() == Some(&stored) => {
                (snapshot.file.record.clone(), snapshot.inbox.clone())
            }
            _ => {
                let (tasks, inbox) = self.parsed(&stored)?;
                (merged(tasks.record, &inbox), inbox)
            }
        };
        let record = read.clone();
        drop(loading);
        let reading = phase("store: the working copy");
        let size = atm_common::ByteCount::of_file(&self.paths.tasks);
        let root = self.paths.root.clone();
        let here = WorkLocation {
            worktree: atm_common::WorktreePath::of(&root).ok(),
            branch: checked_out_branch(&root),
        };
        let paths = self.paths.clone();
        let mut work =
            ChangeData::new(record, here, size, Box::new(move || merged_archive(&paths)));
        drop(reading);
        let changing = phase("store: the change's rules");
        change(&mut work)?;
        drop(changing);
        for task in work.record.tasks_mut() {
            task.forget_heartbeat();
        }
        let CollectionWrites {
            inbox,
            tasks_archive,
            inbox_archive,
        } = self.collection_writes(&read, &inbox_read, &work)?;
        let inbox_changed = inbox.is_some();
        let first = work.archive_first();
        if first {
            self.write_archives(tasks_archive.as_ref(), inbox_archive.as_ref())?;
        }
        let text = self.write_tasks(
            &tasks_part(&work.record),
            &tasks_part(&read),
            stored.tasks.as_deref(),
        )?;
        let inbox_text = if let Some(inbox) = &inbox {
            let text = preserved_text(stored.inbox.as_deref(), &inbox_read, inbox);
            write_text_atomic(&inbox_paths.tasks, &text)
                .map_err(|e| Error::failed(format!("{}: {e}", inbox_paths.tasks.shown())))?;
            Some(text)
        } else {
            stored.inbox.clone()
        };
        if !first {
            self.write_archives(tasks_archive.as_ref(), inbox_archive.as_ref())?;
        }
        if inbox_changed || inbox_archive.is_some() {
            setup::ensure_inbox_merge(&inbox_paths)?;
        }
        let record = std::mem::take(&mut work.record);
        *self.snapshot.borrow_mut() = Vocabulary::of_record(&record).ok().map(|vocabulary| {
            Ok(Arc::new(TaskSnapshot {
                file: TaskFile { record, vocabulary },
                inbox: inbox.unwrap_or(inbox_read),
                problems: Problems::default(),
                text: Some(StoredTexts {
                    tasks: Some(text),
                    inbox: inbox_text,
                }),
            }))
        });
        *self.archive.borrow_mut() = None;
        *self.read_at.borrow_mut() = Some(self.cursor());
        work.take_deferred().map_or(Ok(()), Err)
    }
}

fn write_archive(paths: &Paths, archive: &ProjectRecord) -> Result<()> {
    let file = paths.archive();
    let stored = std::fs::read_to_string(&file).ok();
    let read = archive_record(paths).unwrap_or_default();
    write_text_atomic(&file, &preserved_text(stored.as_deref(), &read, archive))
        .map_err(|e| Error::failed(format!("{}: {e}", file.shown())))
}

pub fn merged_archive(paths: &Paths) -> Result<ProjectRecord> {
    serde_json::from_value(merged_archive_document(paths)?).map_err(|_| {
        Error::failed("the archive is not valid (expected an object with a 'tasks' list)")
    })
}

fn merged_archive_document(paths: &Paths) -> Result<Value> {
    let mut document = archive_document(paths)?;
    let inbox = archive_document(&paths.of_collection(Collection::Inbox))?;
    if let Some(tasks) = document.get_mut("tasks").and_then(Value::as_array_mut) {
        for mut item in inbox["tasks"].as_array().cloned().unwrap_or_default() {
            if let Some(fields) = item.as_object_mut() {
                fields.insert("collection".into(), Value::from(Collection::Inbox.name()));
            }
            tasks.push(item);
        }
    }
    Ok(document)
}

fn archive_record(paths: &Paths) -> Result<ProjectRecord> {
    serde_json::from_value(archive_document(paths)?).map_err(|_| {
        Error::failed(format!(
            "{} is not a valid archive (expected an object with a 'tasks' list)",
            paths.archive().shown()
        ))
    })
}
