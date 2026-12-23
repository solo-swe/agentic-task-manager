//! The JSON-in-git store (docs/layered-architecture.md §3): the task files in the project's `.agentic-task-manager/`
//! folder, committed with the code; and its local record, the claims store ([`local`]).

pub mod claims;
pub mod files;
pub mod hooks;
pub mod local;
// atm-fs's, shared with the review store (ATM-563)
pub use atm_fs::lock;
pub mod maintenance;
mod malformed;
pub mod merge;
pub mod migrate;
pub mod paths;
pub mod phases;
mod preserve;
pub mod setup;
pub mod stored;
pub mod worktrees;

use std::cell::OnceCell;

use atm_common::PathText;

use atm_common::home::write_text_atomic;
use atm_common::json_text::to_json;
use atm_common::timings::phase;
use atm_common::{
    Collection, Error, FileStamp, ProjectConfig, ProjectRecord, Result, Revision, Task, Vocabulary,
};
use serde_json::Value;

use crate::collection_parts::{inbox_part, merged, tasks_part};
use crate::git::{Git, checked_out_branch};
use crate::interface::{Problems, Store, StoredData, StoredSize};
use crate::stamp::{CopyStamp, StoreStamp};
use crate::subscription::{OnChange, Subscription};
use crate::working::{ChangeData, WorkLocation};
use files::{
    TaskFile, archive_document, last_with_id, load_archive, load_tasks_tolerant, read_json,
    read_task_text, tasks_of_text,
};
use paths::Paths;
use preserve::preserved_text;

/// A stored value as a message names it: a text quoted as [`atm_common::quote::quoted`] quotes it, anything else as
/// its JSON (`5`, `null`, `{"number":"x"}`).
fn quoted_value(value: &Value) -> String {
    match value {
        Value::String(text) => atm_common::quote::quoted(text),
        other => other.to_string(),
    }
}

/// The project's root `config` says.
///
/// # Errors
/// `Invalid` when it says none.
fn root_of(config: &ProjectConfig) -> Result<std::path::PathBuf> {
    config.root().ok_or_else(|| {
        Error::Invalid("the configuration of a store `json-git` says no root".into())
    })
}

/// The task files of one project, read once (one atm command works on one snapshot of them): every item of the
/// project, each collection's in a file of its own (ADR-020: `tasks.json`, and the inbox's `inbox.json`), read into
/// one record whose items say their collection, and written back each to its collection's file.
///
/// A malformed file is read as far as it can be, to show it (T-377), what is wrong with it said by
/// [`Store::problems`]; a change to it is refused with what is wrong, as every write reads the files strictly.
#[derive(Debug)]
pub struct JsonGitStore {
    /// The tasks' files; the inbox's are [`Paths::of_collection`]'s
    paths: Paths,
    loaded: OnceCell<Result<TaskSnapshot>>,
    archive: OnceCell<Result<Vec<Task>>>,
}

/// The task files as the store's command read them: the record of both, what is wrong with them, and, when they had
/// nothing wrong, the text each was parsed from. A change finding those texts still in the files works on this
/// snapshot rather than parsing and checking the files again (ATM-986: a 10,000-task file takes about 200 ms to load).
#[derive(Debug)]
struct TaskSnapshot {
    file: TaskFile,
    problems: Problems,
    text: Option<StoredTexts>,
}

/// Each collection's file's text, as stored (none: unreadable, or not UTF-8).
#[derive(Debug, Clone, PartialEq)]
struct StoredTexts {
    tasks: Option<String>,
    inbox: Option<String>,
}

impl JsonGitStore {
    /// The store of the task files at `paths`; nothing is read until something is asked for.
    #[must_use]
    pub fn new(paths: Paths) -> Self {
        Self {
            paths,
            loaded: OnceCell::new(),
            archive: OnceCell::new(),
        }
    }

    /// The key a project's configuration names this store by (its `store`), and the [`crate::StoreRegistry`] opens it
    /// under: the default.
    pub const KEY: &'static str = "json-git";

    /// The store of the task files of the project `config` says, its working copy running `git` (the one its factory
    /// was registered with: the runtime's). Nothing is read until something is asked for.
    ///
    /// # Errors
    /// A configuration that says no root; the task folder's checks and the store's own (run on every open, so a file
    /// linked after the configuration was read is refused too).
    pub fn open(config: &ProjectConfig, git: &Git) -> Result<Self> {
        Ok(Self::new(paths::paths_at(&root_of(config)?, git)?))
    }

    /// Where its files are.
    #[must_use]
    pub fn paths(&self) -> &Paths {
        &self.paths
    }

    /// The inbox's files: `inbox.json` and its archive.
    fn inbox_paths(&self) -> Paths {
        self.paths.of_collection(Collection::Inbox)
    }

    fn read(&self) -> Result<&TaskSnapshot> {
        self.loaded
            .get_or_init(|| {
                self.read_strictly()
                    .or_else(|refusal| self.read_as_far_as_it_can_be(&refusal))
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    /// Both files, with nothing wrong in them, and the texts they were parsed from.
    fn read_strictly(&self) -> Result<TaskSnapshot> {
        let inbox_paths = self.inbox_paths();
        let text = StoredTexts {
            tasks: read_task_text(&self.paths)?,
            inbox: read_task_text(&inbox_paths)?,
        };
        let tasks = tasks_of_text(text.tasks.as_deref(), &self.paths)?;
        let inbox = tasks_of_text(text.inbox.as_deref(), &inbox_paths)?;
        Ok(TaskSnapshot {
            file: TaskFile {
                record: merged(tasks.record, &inbox.record),
                vocabulary: tasks.vocabulary,
            },
            problems: Problems::default(),
            text: Some(text),
        })
    }

    /// Both files read as far as they can be (T-377), the strict read having refused them with `refusal`: what is wrong
    /// with them in the problems, the inbox's named by its file; `refusal` itself when they name nothing.
    ///
    /// # Errors
    /// A file that can't be read at all: no task file, or one that isn't one.
    fn read_as_far_as_it_can_be(&self, refusal: &Error) -> Result<TaskSnapshot> {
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
            problems,
            text: None,
        })
    }

    fn loaded(&self) -> Result<&TaskFile> {
        self.read().map(|snapshot| &snapshot.file)
    }

    /// The task file's path relative to the project's root (the same in every working copy).
    fn relative_tasks(&self) -> std::path::PathBuf {
        self.paths
            .tasks
            .strip_prefix(&self.paths.root)
            .map_or_else(|_| self.paths.tasks.clone(), std::path::Path::to_path_buf)
    }

    fn archive(&self) -> Result<&[Task]> {
        self.archive
            .get_or_init(|| {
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
            })
            .as_deref()
            .map_err(Clone::clone)
    }

    /// `tasks.json`, written only when its data changed: a change that changed nothing (`loop next`, a heartbeat)
    /// leaves the file and its time alone, so open dashboards don't reload for nothing. The same data in another
    /// layout (a file edited by hand) is unchanged too: `record` is still the one read from `stored`, the file's text
    /// under the lock. The text it is stored as now.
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

    /// The archives that changed: the tasks', which then merges task by task too (tasks moved in), and the inbox's.
    fn write_archives(
        &self,
        tasks: Option<&ProjectRecord>,
        inbox: Option<&ProjectRecord>,
    ) -> Result<()> {
        if let Some(archive) = tasks {
            Self::write_archive(&self.paths, archive)?;
            setup::ensure_archive_merge(&self.paths)?;
        }
        if let Some(archive) = inbox {
            Self::write_archive(&self.inbox_paths(), archive)?;
        }
        Ok(())
    }

    /// The archive, keeping what its file holds that atm doesn't read (an archive that isn't one is written whole).
    fn write_archive(paths: &Paths, archive: &ProjectRecord) -> Result<()> {
        let file = paths.archive();
        let stored = std::fs::read_to_string(&file).ok();
        let read = archive_record(paths).unwrap_or_default();
        write_text_atomic(&file, &preserved_text(stored.as_deref(), &read, archive))
            .map_err(|e| Error::failed(format!("{}: {e}", file.shown())))
    }
}

/// Both archives as one record: the tasks' settings, its tasks, then the inbox's items, each saying it is the inbox's.
///
/// # Errors
/// When an archive exists but isn't one.
fn merged_archive(paths: &Paths) -> Result<ProjectRecord> {
    serde_json::from_value(merged_archive_document(paths)?).map_err(|_| {
        Error::failed("the archive is not valid (expected an object with a 'tasks' list)")
    })
}

/// Both archives as one document, as [`merged_archive`] reads it.
///
/// # Errors
/// When an archive exists but isn't one.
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

/// An archive's record as stored (an empty one, without an archive).
///
/// # Errors
/// When it exists but isn't one.
fn archive_record(paths: &Paths) -> Result<ProjectRecord> {
    serde_json::from_value(archive_document(paths)?).map_err(|_| {
        Error::failed(format!(
            "{} is not a valid archive (expected an object with a 'tasks' list)",
            paths.archive().shown()
        ))
    })
}

/// What a change writes to the files beside `tasks.json`, each only when it changed: the inbox's items (`inbox.json`)
/// and each collection's archive.
struct CollectionWrites {
    inbox: Option<ProjectRecord>,
    tasks_archive: Option<ProjectRecord>,
    inbox_archive: Option<ProjectRecord>,
}

impl JsonGitStore {
    /// What `work`, a change of `read` (`inbox.json` holding `inbox_read`), writes to each collection's files.
    ///
    /// # Errors
    /// The archives can't be read; the inbox's items or archive changed while `inbox.json` is still the inbox's own
    /// file, which is never written over (ADR-019) until `atm db migrate` rewrites it.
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
            // An older atm numbers the inbox's items by its file's own next number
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

    /// Run `change` on the task data under the task folder's lock, as every atm write always has: read `tasks.json`,
    /// let `change` change it, write what changed. If `change` fails, nothing is written. A move into the archive
    /// writes the archive first; anything else `tasks.json` first (DM-5.2). An error the change deferred is returned
    /// after the writes.
    ///
    /// # Errors
    /// The lock can't be taken, the files can't be read or written, or `change` fails.
    pub fn apply(&mut self, change: &mut dyn FnMut(&mut ChangeData) -> Result<()>) -> Result<()> {
        let _applied = phase("store: the whole change");
        let locking = phase("store: lock");
        let _lock = lock::lock(&self.paths.dir, None)?;
        drop(locking);
        // The files as they are under the lock: the command's snapshot when nothing changed them since, else read again
        let loading = phase("store: tasks.json under the lock");
        let inbox_paths = self.inbox_paths();
        let stored = StoredTexts {
            tasks: read_task_text(&self.paths)?,
            inbox: read_task_text(&inbox_paths)?,
        };
        let inbox_read = tasks_of_text(stored.inbox.as_deref(), &inbox_paths)?.record;
        let read = match self.loaded.take().and_then(Result::ok) {
            Some(snapshot) if snapshot.text.as_ref() == Some(&stored) => snapshot.file.record,
            _ => merged(
                tasks_of_text(stored.tasks.as_deref(), &self.paths)?.record,
                &inbox_read,
            ),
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
        // A worker's heartbeat stays on the machine, in its claim's lease: never in a file git carries (ATM-1085)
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
        // The inbox's files merge task by task, as the tasks' do, by atm's driver: set up when they are first written,
        // so projects without an inbox see no change
        if inbox_changed || inbox_archive.is_some() {
            setup::ensure_inbox_merge(&inbox_paths)?;
        }
        // The store's snapshot is what it wrote (from files read strictly, so with nothing wrong), which what the
        // command shows next reads without reading the files again
        self.loaded = OnceCell::new();
        let record = std::mem::take(&mut work.record);
        if let Ok(vocabulary) = Vocabulary::of_record(&record) {
            let _ = self.loaded.set(Ok(TaskSnapshot {
                file: TaskFile { record, vocabulary },
                problems: Problems::default(),
                text: Some(StoredTexts {
                    tasks: Some(text),
                    inbox: inbox_text,
                }),
            }));
        }
        self.archive = OnceCell::new();
        work.take_deferred().map_or(Ok(()), Err)
    }
}

impl Store for JsonGitStore {
    fn vocabulary(&self) -> Result<&Vocabulary> {
        Ok(&self.loaded()?.vocabulary)
    }

    fn list_tasks(&self) -> Result<Vec<&Task>> {
        Ok(self.loaded()?.tasks().collect())
    }

    fn get_task(&self, id: &atm_common::TaskId) -> Result<Option<&Task>> {
        Ok(self.loaded()?.tasks().find(|t| t.id() == Some(id)))
    }

    fn get_archived_task(&self, id: &atm_common::TaskId) -> Result<Option<&Task>> {
        Ok(last_with_id(self.archive()?, id))
    }

    fn list_archived(&self) -> Result<Vec<&Task>> {
        Ok(self.archive()?.iter().collect())
    }

    fn working_copy(&self) -> Option<&std::path::Path> {
        Some(&self.paths.root)
    }

    fn record(&self) -> Result<&ProjectRecord> {
        Ok(&self.loaded()?.record)
    }

    /// Its two files' sizes: `tasks.json` and the archive (a missing one, nothing).
    fn stored_size(&self) -> StoredSize {
        StoredSize {
            working: atm_common::ByteCount::of_file(&self.paths.tasks),
            archive: atm_common::ByteCount::of_file(&self.paths.archive()),
        }
    }

    fn change(&mut self, change: &mut dyn FnMut(&mut ChangeData) -> Result<()>) -> Result<()> {
        self.apply(change)
    }

    fn exists(&self) -> bool {
        self.paths.tasks.is_file()
    }

    fn create(&mut self, record: &ProjectRecord) -> Result<()> {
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
        write_text_atomic(&self.paths.tasks, &(to_json(record) + "\n"))
            .map_err(|e| Error::failed(format!("{}: {e}", self.paths.tasks.shown())))?;
        self.loaded = OnceCell::new();
        Ok(())
    }

    fn raw(&self) -> Result<StoredData> {
        if !self.exists() {
            return Err(Error::failed(format!(
                "no tasks.json in {}. Run /atm-create-tasks first.",
                self.paths.dir.shown()
            )));
        }
        let document = files::read_json(&self.paths.tasks)
            .filter(|d| d.is_object() && d.get("tasks").is_some_and(Value::is_array));
        let record = document
            .clone()
            .and_then(|document| serde_json::from_value::<ProjectRecord>(document).ok());
        let mut found = match (&document, &record) {
            (Some(stored), Some(record)) => {
                malformed::of_task_file(stored, &serde_json::to_value(record).unwrap_or_default())
            }
            _ => Vec::new(),
        };
        let (archive, archive_error) = match load_archive(&self.paths) {
            Ok(archive) => (archive, None),
            Err(e) => (Vec::new(), Some(e.to_string())),
        };
        if let Ok(stored) = files::archive_document(&self.paths) {
            found.extend(malformed::of_archive(&stored, &archive));
        }
        Ok(StoredData {
            record,
            archive,
            archive_error,
            malformed: found,
        })
    }

    /// What its read left out, and an inbox file still in the inbox's own shape, which it reads as empty until `atm db
    /// migrate` rewrites it (ADR-019).
    fn problems(&self) -> Result<Problems> {
        let mut problems = self.read().map(|snapshot| snapshot.problems.clone())?;
        let inbox = self.inbox_paths();
        if files::in_inbox_shape(&inbox) {
            problems.file.insert(
                0,
                format!(
                    "{} is still the inbox's own file (items): atm db migrate rewrites it as the inbox collection's \
                     tasks, and atm reads none of it until then",
                    inbox.tasks.shown()
                ),
            );
        }
        Ok(problems)
    }

    fn branch(&self) -> Option<atm_common::BranchName> {
        checked_out_branch(&self.paths.root)
    }

    // Its statuses are files committed with the work: a branch per task would give each task branch statuses of its
    // own, and a claim switching branches would meet a task file that differs (ATM-1132, Hakan: jsongit's limit)
    fn task_branches(&self) -> crate::TaskBranchSupport {
        crate::TaskBranchSupport::SharedOnly(
            "this project's tasks are kept in .agentic-task-manager/ and committed with the work, so every branch would \
             carry statuses of its own: its tasks are worked on one shared branch",
        )
    }

    fn stamp(&self) -> StoreStamp {
        let relative = self.relative_tasks();
        let revision = |file: &std::path::Path| FileStamp::of(file).map(Revision::of_file);
        let copies = worktrees::worktrees(&self.paths.root)
            .into_iter()
            .map(|tree| {
                let stamp = revision(&std::path::Path::new(&tree.path).join(&relative));
                CopyStamp(tree, stamp)
            })
            .collect();
        let tasks = FileStamp::of(&self.paths.tasks);
        StoreStamp {
            tasks: tasks.map(Revision::of_file),
            archive: revision(&self.paths.archive()),
            claims: None,
            head: revision(&self.paths.root.join(".git").join("HEAD")),
            copies,
            inbox: revision(&self.paths.inbox()),
            size: atm_common::ByteCount::new(tasks.map_or(0, |t| t.size)),
        }
    }

    fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        crate::subscription::watch(&self.watched_folders(), on_change)
    }

    fn copy_tasks(&self, folder: &str) -> Vec<Task> {
        let data = read_json(&std::path::Path::new(folder).join(self.relative_tasks()));
        data.as_ref()
            .and_then(|d| d.get("tasks"))
            .and_then(Value::as_array)
            .map(|tasks| {
                tasks
                    .iter()
                    .filter_map(|t| serde_json::from_value::<Task>(t.clone()).ok())
                    .filter(|t| t.id().is_some())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn copy_store(&self, folder: &str) -> Result<Box<dyn Store>> {
        let paths = paths::paths_at(std::path::Path::new(folder), &self.paths.git)?;
        Ok(Box::new(JsonGitStore::new(paths)))
    }
}

impl JsonGitStore {
    /// The folders whose files change when the project's task data does: the task folder and each working copy's
    /// (those that are there; watched without their subfolders). The claims store is its local record's to watch.
    fn watched_folders(&self) -> Vec<std::path::PathBuf> {
        let relative = self.relative_tasks();
        let mut folders = vec![self.paths.dir.clone()];
        for tree in worktrees::worktrees(&self.paths.root) {
            if let Some(dir) = std::path::Path::new(&tree.path).join(&relative).parent() {
                folders.push(dir.to_path_buf());
            }
        }
        folders.sort();
        folders.dedup();
        folders.retain(|f| f.is_dir());
        folders
    }
}

#[cfg(test)]
mod tests;

/// The store's files watched in a git repository, for real
#[cfg(test)]
mod integration_tests;
