use std::collections::{BTreeMap, HashMap};
use std::num::NonZeroU32;
use std::path::Path;

use atm_common::clash::{ClashId, ClashValue, FieldClash};
use atm_common::revision_history::TaskRevisions;
use atm_common::search::SearchText;
use atm_common::sync_status::SyncStatus;
use atm_common::task_page::ListCount;
use atm_common::{
    Actor, ChangeCursor, KindCounts, MalformedValue, Project, ProjectRecord, ProjectUid, Release,
    ReleaseId, Result, Sprint, SprintId, Task, TaskId, Vocabulary,
};

use crate::change_set::ChangeSet;
use crate::page_query::{TaskIdPage, TaskPageQuery};
use crate::record_query::{ChangeBatch, Page, Query};
use crate::stamp::StoreStamp;
use crate::subscription::{OnChange, Subscription};
use crate::working::WorkLocation;

/// A project's task data, as atm-lib reads it. One store is one snapshot: the data is read once, on first use.
pub trait Store {
    /// The project's vocabularies, checked.
    ///
    /// # Errors
    /// When the task data can't be read, or its vocabularies can't work.
    fn vocabulary(&self) -> Result<&Vocabulary>;

    /// Where the project's tasks are kept, each read, written and listed on its own.
    ///
    /// # Errors
    /// When the task data can't be opened.
    fn task_dao(&self) -> Result<impl Dao<Task, Id = TaskId> + '_>
    where
        Self: Sized;

    /// # Errors
    /// When the task data can't be opened.
    fn project_dao(&self) -> Result<impl Dao<Project, Id = ProjectUid> + '_>
    where
        Self: Sized;

    /// # Errors
    /// When the task data can't be opened.
    fn sprint_dao(&self) -> Result<impl Dao<Sprint, Id = SprintId> + '_>
    where
        Self: Sized;

    /// # Errors
    /// When the task data can't be opened.
    fn release_dao(&self) -> Result<impl Dao<Release, Id = ReleaseId> + '_>
    where
        Self: Sized;

    /// The working task with this ID, if there is one.
    ///
    /// # Errors
    /// When the task data can't be read.
    fn get_task(&self, id: &TaskId) -> Result<Option<Task>>;

    /// The archived task with this ID, if there is one.
    ///
    /// # Errors
    /// When the archive exists but can't be read.
    fn get_archived_task(&self, id: &TaskId) -> Result<Option<&Task>>;

    /// The archived tasks, in the archive's order.
    ///
    /// # Errors
    /// When the archive exists but can't be read.
    fn list_archived(&self) -> Result<Vec<&Task>>;

    /// The archive as it is kept: its own settings and the archived tasks. A store that keeps none of its settings
    /// answers with no settings.
    ///
    /// # Errors
    /// When the archive exists but can't be read.
    fn archive_record(&self) -> Result<ProjectRecord> {
        Ok(ProjectRecord::of(
            atm_common::Project::default(),
            self.list_archived()?.into_iter().cloned().collect(),
        ))
    }

    /// The folder the project's files are in (its working copy), when the store has one.
    fn working_copy(&self) -> Option<&Path>;

    /// Where a change runs: its working copy and the branch checked out there, as a change's [`ChangeData::here`]
    /// says.
    fn here(&self) -> WorkLocation {
        WorkLocation {
            worktree: self
                .working_copy()
                .and_then(|root| atm_common::WorktreePath::of(root).ok()),
            branch: self.branch(),
        }
    }

    /// The project's own settings (its project entry), with no tasks.
    ///
    /// # Errors
    /// When the task data can't be read.
    fn project_record(&self) -> Result<ProjectRecord>;

    /// How much room the task data takes where this store keeps it: what the archive hint weighs and the reports
    /// show. Each store measures its own storage; one that keeps nothing measurable answers none.
    fn stored_size(&self) -> StoredSize;

    /// Write the change set `changes` gives, run under the store's isolation (ADR-021): each update and removal only
    /// while its task still holds the value it names; nothing when one doesn't, or `changes` fails. A store that reads
    /// its data whole applies it to its record in one change; one that reads an item alone reads and writes only the
    /// items it names.
    ///
    /// # Errors
    /// `Conflict` when a task changed since it was read; the data can't be read or written; `changes` fails.
    fn write_changes(&mut self, changes: &mut dyn FnMut() -> Result<ChangeSet>) -> Result<()>;

    /// Whether the project has task data yet.
    fn exists(&self) -> bool;

    /// Write the project's first task data (`atm db init`).
    ///
    /// # Errors
    /// When it has some already, or it can't be written.
    fn create(&mut self, record: &ProjectRecord) -> Result<()>;

    /// What is wrong with the storage itself, in `atm doctor`'s words; atm's own checks of the data are atm's.
    fn doctor(&self) -> StorageReport {
        StorageReport::default()
    }

    /// What a tolerant read found wrong with the task data (T-377); nothing for a strict one.
    ///
    /// # Errors
    /// When the task data can't be read.
    fn problems(&self) -> Result<Problems> {
        Ok(Problems::default())
    }

    /// The branch checked out in the working copy (a detached `HEAD`'s short SHA), for a store that has one.
    fn branch(&self) -> Option<atm_common::BranchName> {
        None
    }

    /// Whether the project's tasks can be worked on branches of their own (ADR-018 §5.1), or on the shared branch only:
    /// the store's to say, as only it knows where its data lives.
    fn task_branches(&self) -> TaskBranchSupport {
        TaskBranchSupport::Supported
    }

    /// Whether the project keeps finished tasks in an archive (`atm db archive`), or needs none: the store's to say, as
    /// only it knows how its lists are read.
    fn archive_support(&self) -> ArchiveSupport {
        ArchiveSupport::Kept
    }

    /// Whether a status's ID may change once it is made, or only its label (the items store: a task holds its status's
    /// ID, ADR-017 §2.3, so a changed ID would leave its tasks on a status that is gone): the store's to say.
    fn status_ids(&self) -> StatusIdSupport {
        StatusIdSupport::Changeable
    }

    /// Sync with the store's other replicas as `urgency` says; what it did, in the store's words.
    ///
    /// # Errors
    /// The sync failed (offline, the remote refused).
    fn sync(
        &self,
        _urgency: atm_common::sync_status::SyncUrgency,
    ) -> Result<atm_common::sync_status::SyncOutcome> {
        Ok(atm_common::sync_status::SyncOutcome::NothingToSync(
            "this store keeps nothing to sync",
        ))
    }

    /// The paths, from the project's root, of the files this store keeps its data in, in the working tree.
    fn data_files(&self) -> Vec<String> {
        Vec::new()
    }

    /// What is wrong with the configuration keys this store reads, in `atm doctor`'s words.
    fn config_problems(&self) -> Vec<String> {
        Vec::new()
    }

    /// The to-do tasks whose dependencies in this store are all done, when the store derives them itself (the items
    /// store's query, ADR-017 §3); none when the rules work them out from the tasks they read. Only a candidate list:
    /// a dependency the store doesn't hold (another project's, a missing one) is the rules' to judge.
    ///
    /// # Errors
    /// When the store can't be read.
    fn ready_tasks(&self) -> Option<Result<Vec<TaskId>>> {
        None
    }

    /// The IDs of its working tasks (not the archive) whose searched fields match `text` (ATM-1166): from the store's
    /// full-text index, best match first, where it keeps one (the items store's, ADR-017); otherwise the tasks it
    /// lists, matched in memory by the same syntax, in its order.
    ///
    /// # Errors
    /// When the store can't be read.
    fn search(&self, text: &SearchText) -> Result<Vec<TaskId>>;

    /// A page of its working tasks from its index (ATM-1252), when it keeps one that answers `query` as atm-lib would
    /// in memory: the filters, the order and the cut. None when it keeps no such index, or when one of the query's
    /// filters or its order is one it can't answer exactly; atm-lib then pages the tasks it lists.
    ///
    /// # Errors
    /// When the store can't be read.
    fn task_page(&self, _query: &TaskPageQuery) -> Option<Result<TaskIdPage>> {
        None
    }

    /// Its record without its tasks: the settings, statuses, sprints and releases. What a command about a few tasks
    /// reads instead of the whole record (ATM-1254); a store that keeps them apart reads them without its tasks.
    ///
    /// # Errors
    /// When the store can't be read.
    fn settings_record(&self) -> Result<ProjectRecord>;

    /// Its working tasks with these IDs, those it holds, in its order.
    ///
    /// # Errors
    /// When the store can't be read.
    fn read_tasks(&self, ids: &[TaskId]) -> Result<Vec<Task>>;

    /// Its working tasks that name any of the tasks `ids` as a dependency, a related task, the one they duplicate or one
    /// they were made from (in its order, each once): their backlinks.
    ///
    /// # Errors
    /// When the store can't be read.
    fn tasks_naming(&self, ids: &[TaskId]) -> Result<Vec<Task>>;

    /// Its working tasks with this number (`ATM-527`'s 527), for resolving a key.
    ///
    /// # Errors
    /// When the store can't be read.
    fn tasks_numbered(&self, number: u64) -> Result<Vec<Task>>;

    /// Its working tasks that hold `value` (their own, as written), for a change to every holder of a value (a rename).
    ///
    /// # Errors
    /// When the store can't be read.
    fn tasks_holding(&self, value: &HeldValue) -> Result<Vec<Task>>;

    /// The working task with the highest number in each collection, for the next number.
    ///
    /// # Errors
    /// When the store can't be read.
    fn highest_numbered(&self) -> Result<Vec<Task>>;

    /// Its writes from now on are by `author`, for a store that records who wrote each change in its history
    /// (ADR-017 §2). A store that doesn't keeps who did what in the data alone (`updated_by`), and ignores it.
    fn write_as(&mut self, _author: &Actor) {}

    /// Forget what it has read, so the next read is of the data as it is then: a store kept open between requests
    /// would otherwise answer with what it read for an earlier one. A store that can tell its data unchanged since
    /// may keep what it read.
    fn forget_reads(&mut self);

    /// The checks of its folder it runs when it opens, run again: a store kept open between requests may find its
    /// folder changed since (docs/security-review.md F7, F8).
    ///
    /// # Errors
    /// What its opening would refuse now.
    fn check_folder(&self) -> Result<()>;

    /// How many of each sprint's tasks have each status kind, when the store keeps the counts itself (the items
    /// store's aggregates, ADR-017 §3); none when the rules count the tasks they read.
    ///
    /// # Errors
    /// When the store can't be read.
    fn sprint_counts(&self) -> Option<Result<BTreeMap<SprintId, KindCounts>>> {
        None
    }

    /// How its syncing with other replicas has gone, for a store that syncs (the items store's replica, ADR-017 §6;
    /// ATM-1215); none for one that doesn't.
    ///
    /// # Errors
    /// When the store's record of its syncing can't be read.
    fn sync_status(&self) -> Option<Result<SyncStatus>> {
        None
    }

    /// Its tasks' fields whose writes on two replicas clashed and that no rule settled (ATM-1219), for a person to
    /// settle: none for a store that doesn't sync.
    ///
    /// # Errors
    /// When the store can't be read.
    fn clashes(&self) -> Result<Vec<FieldClash>> {
        Ok(Vec::new())
    }

    /// Task `id`'s latest `limit` revisions, newest first (ATM-1245), for a store that records its writes (the items
    /// store's history, ADR-017 §7); none for one that keeps no history.
    ///
    /// # Errors
    /// `NotFound` for a task it doesn't hold; the store can't be read.
    fn task_history(&self, _id: &TaskId, _limit: NonZeroU32) -> Option<Result<TaskRevisions>> {
        None
    }

    /// Settle the clash `clash` with `value` (none: unset the field), as the store's author.
    ///
    /// # Errors
    /// `NotFound` for a store without clashes; `Conflict` when another value came since or it was settled already
    /// (nothing written); the store can't be written.
    fn settle(&mut self, clash: &ClashId, _value: Option<&ClashValue>) -> Result<()> {
        Err(atm_common::Error::NotFound(format!(
            "no clash {}: this project's store keeps none",
            clash.as_str()
        )))
    }

    /// What the data is made of now, for the REST API's `ETag`s and the caches: per part, what changes with it. A
    /// store without files has none.
    fn stamp(&self) -> StoreStamp;

    /// Where its data stands now, read without reading the data: taken before a read, it is where the changes since
    /// that read start ([`Dao::changes`]).
    ///
    /// # Errors
    /// When the store can't be read.
    fn cursor(&self) -> Result<ChangeCursor>;

    /// Be told when the project's task data changes (its tasks, or a working copy's), until the [`Subscription`] is
    /// dropped. How is the store's own business, and every store must do one or the other: push (the JSON store
    /// watches its files; the memory store is told by its own writes) or poll (a store that can't push, with its own
    /// interval; [`crate::poll_stamp`] helps). What subscribes can't tell which. `on_change` runs on the store's own
    /// thread (a watcher's, a poller's, or the writer's), and may be called for a burst of changes once or more.
    ///
    /// # Errors
    /// When the store can't be watched (or polled).
    fn subscribe(&self, on_change: OnChange) -> Result<Subscription>;

    /// The tasks in the working copy at `folder`, as its task file has them (entries that aren't tasks, or have no
    /// ID, left out).
    fn copy_tasks(&self, folder: &str) -> Vec<Task>;

    /// The working copy at `folder` as a store of its own, read tolerantly, for its tasks' derived values.
    ///
    /// # Errors
    /// For a store without working copies, or a copy whose task folder fails its checks.
    fn copy_store(&self, folder: &str) -> Result<crate::task_store::TaskStore>;
}

/// Where a store keeps one kind of record `T` (a task, a sprint, a release, a status, the project): each record read,
/// written and listed on its own.
pub trait Dao<T> {
    /// What names one record of `T`.
    type Id;
    type Position;

    /// Keep `record`, which the store holds none like yet: the record as kept, with what the store wrote into it (its
    /// ID, its timestamps).
    ///
    /// # Errors
    /// When a record with its ID is kept already, or it can't be written.
    fn create(&mut self, record: &T) -> Result<T>;

    /// The record `id` names, if the store keeps one.
    ///
    /// # Errors
    /// When it can't be read.
    fn read(&self, id: &Self::Id) -> Result<Option<T>>;

    /// Keep `record` in place of the one with its ID: the record as kept, with what the store wrote into it (its
    /// timestamps).
    ///
    /// # Errors
    /// When the store keeps none with its ID, or it can't be written.
    fn update(&mut self, record: &T) -> Result<T>;

    /// Keep the record `id` names no more.
    ///
    /// # Errors
    /// When the store keeps none, or it can't be written.
    fn delete(&mut self, id: &Self::Id) -> Result<()>;

    /// The records `query` matches, in its order, from `after` on.
    ///
    /// # Errors
    /// When the store can't be read, or `after` isn't one of its positions.
    fn list(
        &self,
        query: &Query,
        after: Option<&Self::Position>,
    ) -> Result<Page<T, Self::Position>>;

    /// How many records `query` matches, its order and limit aside.
    ///
    /// # Errors
    /// When the store can't be read.
    fn count(&self, query: &Query) -> Result<ListCount>;

    /// What happened to its records after `since` ([`Store::cursor`]), each as it is now, and the cursor to ask from
    /// next: a [`Change::Reset`] when the store can't say.
    ///
    /// # Errors
    /// When the store can't be read.
    fn changes(&self, since: &ChangeCursor) -> Result<ChangeBatch<T, Self::Id>>;
}

/// Whether `task` names task `id` as a dependency, a related task, the one it duplicates or one it was made from.
#[must_use]
pub fn names_task(task: &Task, id: &TaskId) -> bool {
    task.dependencies()
        .chain(task.related())
        .chain(task.duplicate_of())
        .chain(task.sources().filter_map(|s| match s {
            atm_common::Source::Task(from) => Some(from),
            atm_common::Source::Item(_) => None,
        }))
        .any(|r| r == id)
}

/// A value a task holds as its own, by which a store finds every task holding it ([`Store::tasks_holding`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeldValue {
    Release(atm_common::ReleaseId),
    Label(atm_common::Label),
    Component(atm_common::ComponentId),
    Status(atm_common::StatusId),
    Type(atm_common::TypeId),
    Priority(atm_common::PriorityId),
    MadeFrom(atm_common::ItemId),
    /// A key or ID a task was known by before, in any case.
    Alias(atm_common::TaskAlias),
}

impl HeldValue {
    /// Whether `task` holds it.
    #[must_use]
    pub fn held_by(&self, task: &Task) -> bool {
        match self {
            Self::Release(id) => task.release() == Some(id),
            Self::Label(label) => task.labels().any(|l| l == label),
            Self::Component(id) => task.components().any(|c| c == id),
            Self::Status(id) => task.status() == Some(id),
            Self::Type(id) => task.task_type() == Some(id),
            Self::Priority(id) => task.priority() == Some(id),
            Self::MadeFrom(item) => task.sources().any(
                |s| matches!(s, atm_common::Source::Item(made) if made.number() == item.number()),
            ),
            Self::Alias(alias) => task.aliases().any(|a| a.is_named(alias.as_str())),
        }
    }
}

/// What the store found wrong with its data, read as far as it could be ([`Store::problems`]), in `atm doctor`'s words.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Problems {
    /// About the file as a whole: entries left out, vocabularies that fell back to their defaults.
    pub file: Vec<String>,
    /// About single tasks, by ID: each one's, in the order found.
    pub tasks: HashMap<String, Vec<String>>,
}

/// [`Store::stored_size`]: the working tasks' part and the archive's, apart, as archiving moves tasks from one to the
/// other.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StoredSize {
    pub working: atm_common::ByteCount,
    pub archive: atm_common::ByteCount,
}

/// [`Store::archive_support`]: whether a store keeps finished tasks in an archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveSupport {
    /// Finished tasks move to an archive, so the working tasks stay small.
    Kept,
    /// None is needed, and why, in words for the person who asked to archive.
    NotNeeded(&'static str),
}

/// [`Store::status_ids`]: whether a status's ID may change once made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusIdSupport {
    /// It may change (the task file: a project renames its statuses' IDs as it likes).
    Changeable,
    /// Only its label changes, and why, in words for the person whose setup file left an ID out.
    Fixed(&'static str),
}

/// [`Store::task_branches`]: whether a store can keep tasks worked on branches of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskBranchSupport {
    Supported,
    /// The shared branch only, and why, in words for the person who asked for task branches.
    SharedOnly(&'static str),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StorageReport {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub malformed: Vec<MalformedValue>,
}

#[cfg(test)]
pub(crate) mod tests;
