use std::collections::HashMap;
use std::num::NonZeroU32;
use std::path::Path;

use atm_common::clash::{ClashId, ClashValue, FieldClash};
use atm_common::revision_history::TaskRevisions;
use atm_common::search::SearchText;
use atm_common::sync_status::{SyncOutcome, SyncStatus, SyncUrgency};
use atm_common::{
    Actor, ChangeCursor, MalformedValue, Project, ProjectRecord, ProjectUid, Release, ReleaseId,
    Result, Sprint, SprintId, Task, TaskId, Vocabulary,
};

use crate::change_set::ChangeSet;
use crate::record_query::{ChangeBatch, Field, FieldCounts, Page, Query};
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

    /// The archive as it is kept, for a change that writes it: its own settings and the archived tasks. A store that
    /// keeps none of its settings answers with no settings, and one that keeps no archive with no tasks.
    ///
    /// # Errors
    /// When the archive exists but can't be read.
    fn archive_record(&self) -> Result<ProjectRecord>;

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

    /// What is wrong with the storage itself and the configuration keys it reads, in `atm doctor`'s words; atm's own
    /// checks of the data are atm's.
    fn doctor(&self) -> StorageReport;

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

    /// What it can do: task branches, an archive, statuses' IDs changed.
    fn capabilities(&self) -> StoreCapabilities;

    /// Its replica, for a store whose data is kept on several that sync with each other (the items store's, ADR-017
    /// §6), or why it has none, in the store's words.
    fn replica(&self) -> ReplicaSupport<'_>;

    /// The paths, from the project's root, of the files this store keeps its data in, in the working tree.
    fn data_files(&self) -> Vec<String> {
        Vec::new()
    }

    /// The IDs of its working tasks (not the archive) whose searched fields match `text` (ATM-1166): from the store's
    /// full-text index, best match first, where it keeps one (the items store's, ADR-017); otherwise the tasks it
    /// lists, matched in memory by the same syntax, in its order.
    ///
    /// # Errors
    /// When the store can't be read.
    fn search(&self, text: &SearchText) -> Result<Vec<TaskId>>;

    /// Its writes from now on are by `author`, for a store that records who wrote each change in its history
    /// (ADR-017 §2). A store that doesn't keeps who did what in the data alone (`updated_by`), and ignores it.
    fn write_as(&mut self, _author: &Actor) {}

    /// Ready it for another request, as a store kept open between requests must be: forget what it has read, so the
    /// next read is of the data as it is then (a store that can tell its data unchanged since may keep it), and run
    /// the checks of its folder it runs when it opens again, as the folder may have changed since
    /// (docs/security-review.md F7, F8).
    ///
    /// # Errors
    /// What its opening would refuse now.
    fn refresh(&mut self) -> Result<()>;

    /// Task `id`'s latest `limit` revisions, newest first (ATM-1245), for a store that records its writes (the items
    /// store's history, ADR-017 §7); none for one that keeps no history.
    ///
    /// # Errors
    /// `NotFound` for a task it doesn't hold; the store can't be read.
    fn task_history(&self, id: &TaskId, limit: NonZeroU32) -> Option<Result<TaskRevisions>>;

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

    /// How many records `query` matches, its order and limit aside, and, `by` a field, how many hold each of its
    /// values (a list field: each of its elements).
    ///
    /// # Errors
    /// When the store can't be read.
    fn count(&self, query: &Query, by: Option<Field>) -> Result<FieldCounts>;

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

/// A store's replica: its copy of data kept on several that sync with each other (ADR-017 §6).
pub trait Replica {
    /// Sync with the other replicas as `urgency` says; what it did, in the store's words.
    ///
    /// # Errors
    /// The sync failed (offline, the remote refused).
    fn sync(&self, urgency: SyncUrgency) -> Result<SyncOutcome>;

    /// How its syncing with the others has gone (ATM-1215).
    ///
    /// # Errors
    /// When its record of its syncing can't be read.
    fn sync_status(&self) -> Result<SyncStatus>;

    /// Its tasks' fields whose writes on two replicas clashed and that no rule settled (ATM-1219), for a person to
    /// settle.
    ///
    /// # Errors
    /// When the store can't be read.
    fn clashes(&self) -> Result<Vec<FieldClash>>;

    /// Settle the clash `clash` with `value` (none: unset the field), as the store's author. What the store read
    /// before is stale then: refresh it ([`Store::refresh`]).
    ///
    /// # Errors
    /// `Conflict` when another value came since or it was settled already (nothing written); `Invalid` for an ID
    /// that names no clash; the store can't be written.
    fn settle(&self, clash: &ClashId, value: Option<&ClashValue>) -> Result<()>;
}

/// [`Store::replica`]: a store's replica, or why it has none.
#[derive(Clone, Copy)]
pub enum ReplicaSupport<'a> {
    Kept(&'a dyn Replica),
    /// No replica, and why, in words for the person who asked to sync.
    NotKept(&'static str),
}

impl ReplicaSupport<'_> {
    /// Sync as `urgency` says; nothing, and why, without a replica.
    ///
    /// # Errors
    /// The replica's sync failed.
    pub fn sync(&self, urgency: SyncUrgency) -> Result<SyncOutcome> {
        match self {
            Self::Kept(replica) => replica.sync(urgency),
            Self::NotKept(why) => Ok(SyncOutcome::NothingToSync(why)),
        }
    }

    /// The replica's clashes; none without a replica.
    ///
    /// # Errors
    /// The replica can't be read.
    pub fn clashes(&self) -> Result<Vec<FieldClash>> {
        match self {
            Self::Kept(replica) => replica.clashes(),
            Self::NotKept(_) => Ok(Vec::new()),
        }
    }
}

/// [`Store::capabilities`]: what a store can do, which only it knows, as only it knows where and how its data lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoreCapabilities {
    /// Whether the project's tasks can be worked on branches of their own (ADR-018 §5.1), or on the shared branch only.
    pub task_branches: TaskBranchSupport,
    /// Whether the project keeps finished tasks in an archive (`atm db archive`), or needs none.
    pub archive: ArchiveSupport,
    /// Whether a status's ID may change once it is made, or only its label (the items store: a task holds its
    /// status's ID, ADR-017 §2.3, so a changed ID would leave its tasks on a status that is gone).
    pub status_ids: StatusIdSupport,
}

/// Whether a store keeps finished tasks in an archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveSupport {
    /// Finished tasks move to an archive, so the working tasks stay small.
    Kept,
    /// None is needed, and why, in words for the person who asked to archive.
    NotNeeded(&'static str),
}

/// Whether a status's ID may change once made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusIdSupport {
    /// It may change (the task file: a project renames its statuses' IDs as it likes).
    Changeable,
    /// Only its label changes, and why, in words for the person whose setup file left an ID out.
    Fixed(&'static str),
}

/// Whether a store can keep tasks worked on branches of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskBranchSupport {
    Supported,
    /// The shared branch only, and why, in words for the person who asked for task branches.
    SharedOnly(&'static str),
}

/// [`Store::doctor`]: what is wrong with the storage itself and the configuration it reads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StorageReport {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub malformed: Vec<MalformedValue>,
    /// What is wrong with the configuration keys the store reads.
    pub config: Vec<String>,
}

#[cfg(test)]
pub(crate) mod tests;
