//! The JSON-in-git store (docs/layered-architecture.md §3): the task files in the project's `.agentic-task-manager/`
//! folder, committed with the code, and the claims store.

pub mod claims;
pub mod files;
pub mod hooks;
pub mod inbox_merge;
// atm-fs's, shared with the review store (ATM-563)
pub use atm_fs::lock;
pub mod maintenance;
pub mod merge;
pub mod migrate;
pub mod paths;
pub mod setup;
pub mod worktrees;

use std::cell::OnceCell;

use atm_common::PathText;

use atm_common::home::write_text_atomic;
use atm_common::inbox::Inbox;
use atm_common::json_text::to_json;
use atm_common::timings::phase;
use atm_common::{Error, FileStamp, ProjectRecord, Result, Revision, Task, Vocabulary};
use serde_json::Value;

use crate::git::checked_out_branch;
use crate::interface::{Problems, Store, StoredData, StoredSize};
use crate::stamp::{CopyStamp, StoreStamp};
use crate::subscription::{OnChange, Subscription};
use crate::working::{ChangeData, WorkLocation, WorkingCopy};
use claims::{claims_store_path, locked_with_claims, read_store, write_store};
use files::{
    TaskFile, archive_document, last_with_id, load_archive, load_tasks_tolerant, read_json,
    read_task_text, tasks_of_text,
};
use paths::Paths;

/// The task files of one project, read once (one atm command works on one snapshot of them).
#[derive(Debug)]
pub struct JsonGitStore {
    paths: Paths,
    tolerant: bool,
    loaded: OnceCell<Result<TaskSnapshot>>,
    archive: OnceCell<Result<Vec<Task>>>,
}

/// `tasks.json` as the store's command read it: the file, what is wrong with it (read tolerantly), and, read strictly,
/// the text it was parsed from. A change finding that text still in the file works on this snapshot rather than
/// parsing and checking the file again (ATM-986: a 10,000-task file takes about 200 ms to load).
#[derive(Debug)]
struct TaskSnapshot {
    file: TaskFile,
    problems: Problems,
    text: Option<String>,
}

impl JsonGitStore {
    /// The store of the task files at `paths`; nothing is read until something is asked for.
    #[must_use]
    pub fn new(paths: Paths) -> Self {
        Self {
            paths,
            tolerant: false,
            loaded: OnceCell::new(),
            archive: OnceCell::new(),
        }
    }

    /// The same, reading a malformed task file as far as it can be read and saying what is wrong
    /// ([`Store::problems`]), instead of refusing it: for showing it (the REST API's reads, T-377). Writes are strict
    /// either way.
    #[must_use]
    pub fn tolerant(paths: Paths) -> Self {
        Self {
            tolerant: true,
            ..Self::new(paths)
        }
    }

    /// Where its files are.
    #[must_use]
    pub fn paths(&self) -> &Paths {
        &self.paths
    }

    fn read(&self) -> Result<&TaskSnapshot> {
        self.loaded
            .get_or_init(|| {
                if self.tolerant {
                    load_tasks_tolerant(&self.paths).map(|(file, problems)| TaskSnapshot {
                        file,
                        problems,
                        text: None,
                    })
                } else {
                    let text = read_task_text(&self.paths)?;
                    tasks_of_text(text.as_deref(), &self.paths).map(|file| TaskSnapshot {
                        file,
                        problems: Problems::default(),
                        text,
                    })
                }
            })
            .as_ref()
            .map_err(Clone::clone)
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
            .get_or_init(|| load_archive(&self.paths))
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
        let text = to_json(record) + "\n";
        drop(serializing);
        if stored == Some(text.as_str()) || record == read {
            return Ok(stored.map_or(text, String::from));
        }
        let _writing = phase("write: tasks.json to disk");
        write_text_atomic(&self.paths.tasks, &text)
            .map_err(|e| Error::failed(format!("{}: {e}", self.paths.tasks.shown())))?;
        Ok(text)
    }

    fn write_archive(&self, archive: &ProjectRecord) -> Result<()> {
        let file = self.paths.archive();
        write_text_atomic(&file, &(to_json(archive) + "\n"))
            .map_err(|e| Error::failed(format!("{}: {e}", file.shown())))
    }

    /// The inbox and its archive, those that changed (ATM-759): the archive first when items move into it, so a
    /// crash between the two writes leaves an item in both, never in neither; the inbox first otherwise. Once there
    /// is an inbox, atm's merge driver merges it item by item.
    fn write_inbox(&self, work: &ChangeData) -> Result<()> {
        let write = |file: std::path::PathBuf, inbox: &Inbox| {
            write_text_atomic(&file, &(to_json(inbox) + "\n"))
                .map_err(|e| Error::failed(format!("{}: {e}", file.shown())))
        };
        let mut files = [
            (self.paths.inbox(), work.changed_inbox()),
            (self.paths.inbox_archive(), work.changed_inbox_archive()),
        ];
        if files.iter().all(|(_, changed)| changed.is_none()) {
            return Ok(());
        }
        if work.inbox_archive_first() {
            files.reverse();
        }
        for (file, changed) in files {
            changed.map_or(Ok(()), |inbox| write(file, inbox))?;
        }
        setup::ensure_inbox_merge(&self.paths)?;
        Ok(())
    }
}

impl JsonGitStore {
    /// Run `change` on the task data under the task folder's lock (and the claims store's), as every atm write
    /// always has: read `tasks.json` and the claims store, let `change` change them, write what changed. If `change`
    /// fails, nothing is written. A move into the archive writes the archive first; anything else `tasks.json` first
    /// (DM-5.2). An error the change deferred is returned after the writes.
    ///
    /// # Errors
    /// The lock can't be taken, the files can't be read or written, or `change` fails.
    pub fn apply(&mut self, change: &mut dyn FnMut(&mut ChangeData) -> Result<()>) -> Result<()> {
        let _applied = phase("store: the whole change");
        let locking = phase("store: lock");
        let _locks = locked_with_claims(&self.paths)?;
        drop(locking);
        // The file as it is under the lock: the command's snapshot when nothing changed it since, else read again
        let loading = phase("store: tasks.json under the lock");
        let stored = read_task_text(&self.paths)?;
        let read = match self.loaded.take().and_then(Result::ok) {
            Some(snapshot) if snapshot.text.is_some() && snapshot.text == stored => {
                snapshot.file.record
            }
            _ => tasks_of_text(stored.as_deref(), &self.paths)?.record,
        };
        let record = read.clone();
        drop(loading);
        let reading = phase("store: claims and the working copy");
        let size = atm_common::ByteCount::of_file(&self.paths.tasks);
        let root = self.paths.root.clone();
        let here = WorkLocation {
            worktree: atm_common::WorktreePath::of(&root).ok(),
            branch: checked_out_branch(&root),
        };
        let paths = self.paths.clone();
        let (inbox, inbox_archive) = (self.paths.inbox(), self.paths.inbox_archive());
        // Strictly (ATM-674, R9): a store that can't be read would be written back empty, its claims lost
        let mut work = ChangeData::new(
            record,
            claims::load_store(&self.paths)?,
            here,
            size,
            Box::new(move || archive_document(&paths)),
        )
        .with_inbox(
            Box::new(move || files::stored_inbox(&inbox)),
            Box::new(move || files::stored_inbox(&inbox_archive)),
        );
        drop(reading);
        let changing = phase("store: the change's rules");
        change(&mut work)?;
        drop(changing);
        // The inbox's own file, until it is migrated: read as empty, never written over (ADR-019)
        if (work.record != read || work.changed_archive().is_some())
            && files::in_inbox_shape(&self.paths)
        {
            return Err(Error::failed(format!(
                "{} is still the inbox's own file: atm db migrate rewrites it as a task file first",
                self.paths.tasks.shown()
            )));
        }
        let archive = work.changed_archive().cloned();
        let first = work.archive_first();
        if first && let Some(archive) = &archive {
            self.write_archive(archive)?;
            // Tasks moved in: the archive merges task by task too
            setup::ensure_archive_merge(&self.paths)?;
        }
        let text = self.write_tasks(&work.record, &read, stored.as_deref())?;
        if !first && let Some(archive) = &archive {
            self.write_archive(archive)?;
        }
        self.write_inbox(&work)?;
        if work.coordination_changed() {
            write_store(&self.paths, &work.coordination)?;
        }
        // The store's snapshot is what it wrote, which what the command shows next reads without reading the file
        // again; a tolerant store reads it again, to say what is wrong with it
        self.loaded = OnceCell::new();
        if !self.tolerant {
            let record = std::mem::take(&mut work.record);
            if let Ok(vocabulary) = Vocabulary::of_record(&record) {
                let _ = self.loaded.set(Ok(TaskSnapshot {
                    file: TaskFile { record, vocabulary },
                    problems: Problems::default(),
                    text: Some(text),
                }));
            }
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

    fn read_coordination(&self) -> atm_common::CoordinationRecord {
        read_store(&self.paths)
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

    fn inbox(&self, archived: bool) -> Result<Inbox> {
        files::stored_inbox(&if archived {
            self.paths.inbox_archive()
        } else {
            self.paths.inbox()
        })
    }

    fn exists(&self) -> bool {
        self.paths.tasks.is_file()
    }

    fn create(&mut self, document: &Value) -> Result<()> {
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
        write_text_atomic(&self.paths.tasks, &(to_json(document) + "\n"))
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
        let (archive, archive_error) = match load_archive(&self.paths) {
            Ok(archive) => (archive, None),
            Err(e) => (Vec::new(), Some(e.to_string())),
        };
        Ok(StoredData {
            document,
            archive,
            archive_error,
        })
    }

    fn problems(&self) -> Result<Problems> {
        self.read().map(|snapshot| snapshot.problems.clone())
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
            claims: revision(&claims_store_path(&self.paths)),
            head: revision(&self.paths.root.join(".git").join("HEAD")),
            copies,
            inbox: revision(&self.paths.inbox()),
            size: atm_common::ByteCount::new(tasks.map_or(0, |t| t.size)),
        }
    }

    fn working_copies(&self) -> Vec<WorkingCopy> {
        worktrees::worktrees(&self.paths.root)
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
        let paths = paths::find_paths(std::path::Path::new(folder), &self.paths.git)?;
        Ok(Box::new(JsonGitStore::tolerant(paths)))
    }
}

impl JsonGitStore {
    /// The folders whose files change when the project's data does: the task folder, the claims store's, and each
    /// working copy's task folder (those that are there; watched without their subfolders).
    fn watched_folders(&self) -> Vec<std::path::PathBuf> {
        let relative = self.relative_tasks();
        let mut folders = vec![
            self.paths.dir.clone(),
            crate::jsongit::claims::claims_dir(&self.paths),
        ];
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
