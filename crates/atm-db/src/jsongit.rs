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
mod task_files;
pub mod worktrees;

use std::cell::OnceCell;
use std::sync::Arc;

use task_files::{TaskFiles, TaskSnapshot};

use atm_common::PathText;

use atm_common::{
    Error, FileStamp, ProjectConfig, ProjectRecord, Result, Revision, Task, Vocabulary,
};
use serde_json::Value;

use crate::git::{Git, checked_out_branch};
use crate::held_tasks;
use crate::interface::{Problems, StorageReport, Store, StoredSize};
use crate::stamp::{CopyStamp, StoreStamp};
use crate::subscription::{OnChange, Subscription};
use crate::working::ChangeData;
use atm_common::search::SearchText;
use files::{TaskFile, last_with_id, read_json};
use paths::Paths;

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
/// one record whose items say their collection, and written back each to its collection's file. Its DAOs work on the
/// files themselves ([`TaskFiles`]), never on the store.
///
/// A malformed file is read as far as it can be, to show it (T-377), what is wrong with it said by
/// [`Store::problems`]; a change to it is refused with what is wrong, as every write reads the files strictly.
#[derive(Debug)]
pub struct JsonGitStore {
    files: TaskFiles,
    kept: OnceCell<Arc<TaskSnapshot>>,
    kept_archive: OnceCell<Arc<Vec<Task>>>,
}

impl JsonGitStore {
    /// The store of the task files at `paths`; nothing is read until something is asked for.
    #[must_use]
    pub fn new(paths: Paths) -> Self {
        Self {
            files: TaskFiles::new(paths),
            kept: OnceCell::new(),
            kept_archive: OnceCell::new(),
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
        &self.files.paths
    }

    fn loaded(&self) -> Result<&TaskFile> {
        if let Some(kept) = self.kept.get() {
            return Ok(&kept.file);
        }
        let read = self.files.snapshot()?;
        Ok(&self.kept.get_or_init(|| read).file)
    }

    fn archive(&self) -> Result<&[Task]> {
        if let Some(kept) = self.kept_archive.get() {
            return Ok(kept);
        }
        let read = self.files.archive()?;
        Ok(self.kept_archive.get_or_init(|| read))
    }

    fn forget_own_reads(&mut self) {
        self.kept = OnceCell::new();
        self.kept_archive = OnceCell::new();
    }
}

impl Store for JsonGitStore {
    fn check_folder(&self) -> Result<()> {
        paths::check_store_folder(&self.paths().root)
    }

    fn forget_reads(&mut self) {
        if self.files.forget_reads() {
            self.forget_own_reads();
        }
    }

    fn vocabulary(&self) -> Result<&Vocabulary> {
        Ok(&self.loaded()?.vocabulary)
    }

    fn sync(
        &self,
        _urgency: atm_common::sync_status::SyncUrgency,
    ) -> Result<atm_common::sync_status::SyncOutcome> {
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
        Ok(task_dao::JsonGitTaskDao::new(&self.files))
    }

    fn project_dao(
        &self,
    ) -> Result<impl crate::interface::Dao<atm_common::Project, Id = atm_common::ProjectUid> + '_>
    {
        Ok(project_dao::JsonGitProjectDao::new(&self.files))
    }

    fn sprint_dao(
        &self,
    ) -> Result<impl crate::interface::Dao<atm_common::Sprint, Id = atm_common::SprintId> + '_>
    {
        Ok(entry_dao::JsonGitEntryDao::new(&self.files))
    }

    fn release_dao(
        &self,
    ) -> Result<impl crate::interface::Dao<atm_common::Release, Id = atm_common::ReleaseId> + '_>
    {
        Ok(entry_dao::JsonGitEntryDao::new(&self.files))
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
        task_files::merged_archive(&self.files.paths)
    }

    fn working_copy(&self) -> Option<&std::path::Path> {
        Some(&self.files.paths.root)
    }

    fn project_record(&self) -> Result<ProjectRecord> {
        Ok(ProjectRecord::of(
            self.loaded()?.record.info().clone(),
            Vec::new(),
        ))
    }

    fn stored_size(&self) -> StoredSize {
        StoredSize {
            working: atm_common::ByteCount::of_file(&self.files.paths.tasks),
            archive: atm_common::ByteCount::of_file(&self.files.paths.archive()),
        }
    }

    fn write_changes(
        &mut self,
        changes: &mut dyn FnMut() -> Result<crate::ChangeSet>,
    ) -> Result<()> {
        let applied = self
            .files
            .apply(&mut |work: &mut ChangeData| changes()?.apply_to_data(work));
        self.forget_own_reads();
        applied
    }

    fn exists(&self) -> bool {
        self.files.exists()
    }

    fn create(&mut self, record: &ProjectRecord) -> Result<()> {
        let created = self.files.create(record);
        self.forget_own_reads();
        created
    }

    fn doctor(&self) -> StorageReport {
        doctor::report(&self.files.paths)
    }

    fn problems(&self) -> Result<Problems> {
        let mut problems = self.files.snapshot()?.problems.clone();
        let inbox = self.files.inbox_paths();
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
        checked_out_branch(&self.files.paths.root)
    }

    fn task_branches(&self) -> crate::TaskBranchSupport {
        crate::TaskBranchSupport::SharedOnly(
            "this project's tasks are kept in .agentic-task-manager/ and committed with the work, so every branch would \
             carry statuses of its own: its tasks are worked on one shared branch",
        )
    }

    fn stamp(&self) -> StoreStamp {
        let relative = self.files.relative_tasks();
        let revision = |file: &std::path::Path| FileStamp::of(file).map(Revision::of_file);
        let copies = worktrees::worktrees(&self.files.paths.root)
            .into_iter()
            .map(|tree| {
                let stamp = revision(&std::path::Path::new(&tree.path).join(&relative));
                CopyStamp(tree, stamp)
            })
            .collect();
        let tasks = FileStamp::of(&self.files.paths.tasks);
        StoreStamp {
            tasks: tasks.map(Revision::of_file),
            archive: revision(&self.files.paths.archive()),
            claims: None,
            head: revision(&self.files.paths.root.join(".git").join("HEAD")),
            copies,
            inbox: revision(&self.files.paths.inbox()),
            size: atm_common::ByteCount::new(tasks.map_or(0, |t| t.size)),
        }
    }

    fn cursor(&self) -> Result<atm_common::ChangeCursor> {
        Ok(self.files.cursor())
    }

    fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        crate::subscription::watch(&self.watched_folders(), on_change)
    }

    fn copy_tasks(&self, folder: &str) -> Vec<Task> {
        let data = read_json(&std::path::Path::new(folder).join(self.files.relative_tasks()));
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
        let paths = paths::paths_at(std::path::Path::new(folder), &self.files.paths.git)?;
        Ok(crate::task_store::TaskStore::JsonGit(Box::new(
            JsonGitStore::new(paths),
        )))
    }
}

impl JsonGitStore {
    fn watched_folders(&self) -> Vec<std::path::PathBuf> {
        let relative = self.files.relative_tasks();
        let mut folders = vec![self.files.paths.dir.clone()];
        for tree in worktrees::worktrees(&self.files.paths.root) {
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
