pub mod claims;
mod doctor;
mod entry_dao;
pub mod files;
pub mod hooks;
pub mod local;
pub use atm_fs::lock;
pub mod maintenance;
mod malformed;
pub mod merge;
pub mod migrate;
pub mod paths;
pub mod phases;
mod preserve;
mod project_dao;
pub mod setup;
pub mod stored;
mod task_dao;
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
use crate::held_tasks;
use crate::interface::{Problems, StorageReport, Store, StoredSize};
use crate::stamp::{CopyStamp, StoreStamp};
use crate::subscription::{OnChange, Subscription};
use crate::working::{ChangeData, WorkLocation};
use atm_common::search::SearchText;
use files::{
    TaskFile, archive_document, last_with_id, load_archive, load_tasks_tolerant, read_json,
    read_task_text, tasks_of_text,
};
use paths::Paths;
use preserve::preserved_text;

fn quoted_value(value: &Value) -> String {
    match value {
        Value::String(text) => atm_common::quote::quoted(text),
        other => other.to_string(),
    }
}

pub(crate) fn register(registry: &mut crate::StoreRegistry, git: &Git) {
    let store_git = git.clone();
    registry.register(
        JsonGitStore::KEY,
        std::sync::Arc::new(move |config: &ProjectConfig| {
            Ok(crate::task_store::TaskStore::JsonGit(Box::new(
                JsonGitStore::open(config, &store_git)?,
            )))
        }),
    );
    let record_git = git.clone();
    registry.register_local_record(std::sync::Arc::new(move |config: &ProjectConfig| {
        Ok(
            std::sync::Arc::new(local::JsonGitLocalRecord::open(config, &record_git)?)
                as std::sync::Arc<dyn crate::LocalRecord>,
        )
    }));
}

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
    paths: Paths,
    loaded: OnceCell<Result<TaskSnapshot>>,
    archive: OnceCell<Result<Vec<Task>>>,
}

#[derive(Debug)]
struct TaskSnapshot {
    file: TaskFile,
    inbox: ProjectRecord,
    problems: Problems,
    text: Option<StoredTexts>,
}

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

    fn read_as_far_as_it_can_be(&self, refusal: &Error) -> Result<TaskSnapshot> {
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

    fn loaded(&self) -> Result<&TaskFile> {
        self.read().map(|snapshot| &snapshot.file)
    }

    fn write_change_set(&mut self, changes: crate::change_set::ChangeSet) -> Result<()> {
        let mut once = Some(changes);
        self.write_changes(&mut || {
            once.take()
                .ok_or_else(|| Error::failed("the change ran twice"))
        })?;
        *self = Self::new(self.paths.clone());
        Ok(())
    }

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
            Self::write_archive(&self.paths, archive)?;
            setup::ensure_archive_merge(&self.paths)?;
        }
        if let Some(archive) = inbox {
            Self::write_archive(&self.inbox_paths(), archive)?;
        }
        Ok(())
    }

    fn write_archive(paths: &Paths, archive: &ProjectRecord) -> Result<()> {
        let file = paths.archive();
        let stored = std::fs::read_to_string(&file).ok();
        let read = archive_record(paths).unwrap_or_default();
        write_text_atomic(&file, &preserved_text(stored.as_deref(), &read, archive))
            .map_err(|e| Error::failed(format!("{}: {e}", file.shown())))
    }
}

fn merged_archive(paths: &Paths) -> Result<ProjectRecord> {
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

struct CollectionWrites {
    inbox: Option<ProjectRecord>,
    tasks_archive: Option<ProjectRecord>,
    inbox_archive: Option<ProjectRecord>,
}

impl JsonGitStore {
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

    fn apply(&mut self, change: &mut dyn FnMut(&mut ChangeData) -> Result<()>) -> Result<()> {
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
        let (read, inbox_read) = match self.loaded.take().and_then(Result::ok) {
            Some(snapshot) if snapshot.text.as_ref() == Some(&stored) => {
                (snapshot.file.record, snapshot.inbox)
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
        self.loaded = OnceCell::new();
        let record = std::mem::take(&mut work.record);
        if let Ok(vocabulary) = Vocabulary::of_record(&record) {
            let _ = self.loaded.set(Ok(TaskSnapshot {
                file: TaskFile { record, vocabulary },
                inbox: inbox.unwrap_or(inbox_read),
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

    fn sync(&self) -> Result<atm_common::sync_status::SyncOutcome> {
        Ok(atm_common::sync_status::SyncOutcome::NothingToSync(
            "its task files go with the project's git pushes and pulls",
        ))
    }

    fn data_files(&self) -> Vec<String> {
        [
            atm_common::TASKS_FILE,
            atm_common::ARCHIVE_FILE,
            atm_common::inbox::INBOX_FILE,
            atm_common::inbox::INBOX_ARCHIVE_FILE,
        ]
        .iter()
        .map(|name| format!("{}/{name}", atm_common::TASK_DIR))
        .collect()
    }

    fn task_dao(&self) -> Result<impl crate::interface::Dao<Task, Id = atm_common::TaskId> + '_> {
        Ok(task_dao::JsonGitTaskDao::new(self.paths.clone()))
    }

    fn project_dao(
        &self,
    ) -> Result<impl crate::interface::Dao<atm_common::Project, Id = atm_common::ProjectUid> + '_>
    {
        Ok(project_dao::JsonGitProjectDao::new(self.paths.clone()))
    }

    fn sprint_dao(
        &self,
    ) -> Result<impl crate::interface::Dao<atm_common::Sprint, Id = atm_common::SprintId> + '_>
    {
        Ok(entry_dao::JsonGitEntryDao::new(self.paths.clone()))
    }

    fn release_dao(
        &self,
    ) -> Result<impl crate::interface::Dao<atm_common::Release, Id = atm_common::ReleaseId> + '_>
    {
        Ok(entry_dao::JsonGitEntryDao::new(self.paths.clone()))
    }

    fn get_task(&self, id: &atm_common::TaskId) -> Result<Option<Task>> {
        Ok(self.loaded()?.tasks().find(|t| t.id() == Some(id)).cloned())
    }

    fn search(&self, text: &SearchText) -> Result<Vec<atm_common::TaskId>> {
        Ok(held_tasks::matching(self.loaded()?.record.tasks(), text))
    }

    fn settings_record(&self) -> Result<ProjectRecord> {
        Ok(self.loaded()?.record.with_tasks(Vec::new()))
    }

    fn read_tasks(&self, ids: &[atm_common::TaskId]) -> Result<Vec<Task>> {
        Ok(held_tasks::with_ids(self.loaded()?.record.tasks(), ids))
    }

    fn tasks_naming(&self, ids: &[atm_common::TaskId]) -> Result<Vec<Task>> {
        Ok(held_tasks::naming(self.loaded()?.record.tasks(), ids))
    }

    fn tasks_numbered(&self, number: u64) -> Result<Vec<Task>> {
        Ok(held_tasks::numbered(self.loaded()?.record.tasks(), number))
    }

    fn tasks_holding(&self, value: &crate::HeldValue) -> Result<Vec<Task>> {
        Ok(held_tasks::holding(self.loaded()?.record.tasks(), value))
    }

    fn highest_numbered(&self) -> Result<Vec<Task>> {
        Ok(held_tasks::highest_numbered(self.loaded()?.record.tasks()))
    }

    fn get_archived_task(&self, id: &atm_common::TaskId) -> Result<Option<&Task>> {
        Ok(last_with_id(self.archive()?, id))
    }

    fn list_archived(&self) -> Result<Vec<&Task>> {
        Ok(self.archive()?.iter().collect())
    }

    fn archive_record(&self) -> Result<ProjectRecord> {
        merged_archive(&self.paths)
    }

    fn working_copy(&self) -> Option<&std::path::Path> {
        Some(&self.paths.root)
    }

    fn project_record(&self) -> Result<ProjectRecord> {
        Ok(ProjectRecord::of(
            self.loaded()?.record.info().clone(),
            Vec::new(),
        ))
    }

    fn stored_size(&self) -> StoredSize {
        StoredSize {
            working: atm_common::ByteCount::of_file(&self.paths.tasks),
            archive: atm_common::ByteCount::of_file(&self.paths.archive()),
        }
    }

    fn write_changes(
        &mut self,
        changes: &mut dyn FnMut() -> Result<crate::ChangeSet>,
    ) -> Result<()> {
        self.apply(&mut |work: &mut ChangeData| changes()?.apply_to_data(work))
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

    fn doctor(&self) -> StorageReport {
        doctor::report(&self.paths)
    }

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

    fn copy_store(&self, folder: &str) -> Result<crate::task_store::TaskStore> {
        let paths = paths::paths_at(std::path::Path::new(folder), &self.paths.git)?;
        Ok(crate::task_store::TaskStore::JsonGit(Box::new(
            JsonGitStore::new(paths),
        )))
    }
}

impl JsonGitStore {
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

#[cfg(test)]
mod integration_tests;
