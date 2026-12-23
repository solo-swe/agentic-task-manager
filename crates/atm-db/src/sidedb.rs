//! The sidedb store (ADR-017, ATM-1081): a project's tasks as sidedb items, in a database of the clone
//! (`store = sidedb`, `store.database`), synced through a ref of its own (`refs/sidedb/db/<name>`), never in the working
//! tree. One status per task, the same in every working copy and branch.
//!
//! The store keeps each item as what it is (a task, a sprint, a release, a status, the project's settings:
//! [`record::ProjectItem`]). The rules read the record they always have, assembled from those
//! ([`record::ProjectItems::record`]). A changed record is written back item by item, in one import: only the items
//! whose value changed ([`record::ProjectItems::plan`]). The items are read once from the change feed, and again only
//! from where it was left (its cursor), which is also the store's revision and what its subscription follows. Its
//! schema is built from atm's JSON Schemas ([`schema`]).
//!
//! Each write is recorded by atm's actor ([`Store::write_as`]), or the clone's git user when there is none.
//!
//! It syncs on sidedb's own schedule (every interval, soon after a write), whose interval `store.sync_interval` sets;
//! keys two clones gave alike while apart are settled before the next change ([`renumber`]).
//!
//! Both collections (ADR-019) are in the one database, a store opened on each: an item's `collection` field says whose
//! it is, and a store writes only its own. A task's `from` is a link, which may reach the other collection (an inbox
//! item's tasks are read from its other end). No archive (ATM-1083): finished tasks and decided items stay.

pub mod record;
pub mod renumber;
pub mod schema;

use atm_fs::sidedb_scalar as scalar;

use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{TryRecvError, channel};
use std::time::Duration;

use atm_common::project_config::{STORE_DATABASE_KEY, STORE_SYNC_INTERVAL_KEY};
use atm_common::search::SearchText;
use atm_common::{
    Collection, Error, Kind, KindCounts, ProjectConfig, ProjectRecord, Result, Revision, TASK_DIR,
    Task, Vocabulary,
};
use sidedb::{
    Author, ChangesQuery, Cursor, Database, GitRepository, Items, LoroSqliteDatabase, Query,
    Repository, RepositoryOptions, Scalar, SearchQuery, Settings, Update,
};

use crate::collection_parts::{inbox_part, merged, tasks_part};
use crate::folder::check_task_folder;
use crate::interface::{Store, StoredSize};
use crate::jsongit::lock;
use crate::stamp::StoreStamp;
use crate::subscription::{OnChange, Subscription};
use crate::working::{ChangeData, WorkLocation};
use record::{ProjectItems, RecordContext};

/// The database a project's items are kept in when its configuration names none (ADR-017 §2).
pub const DEFAULT_DATABASE: &str = "atm";

/// Why a project on sidedb has no archive, as the archive's commands say it.
const NO_ARCHIVE: &str = "a project whose tasks are on sidedb needs no archive: finished tasks stay where they are, \
    and its lists come from sidedb's index";

/// How long the subscription's feed waits for a change before it looks whether it was dropped.
const FOLLOW_TIMEOUT: Duration = Duration::from_millis(250);

/// The name of a sidedb database, in a clone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatabaseName(String);

impl DatabaseName {
    /// The database `name` names; the default one for none or an empty name.
    #[must_use]
    pub fn of(name: Option<&str>) -> Self {
        Self(
            name.filter(|n| !n.trim().is_empty())
                .unwrap_or(DEFAULT_DATABASE)
                .trim()
                .to_string(),
        )
    }

    /// Its text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// How often a sidedb store syncs on this machine (`store.sync_interval`, ADR-017 §6): the replica's schedule, kept by
/// sidedb per replica and never synced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncInterval(Duration);

impl SyncInterval {
    /// The interval `text` gives, in whole seconds.
    ///
    /// # Errors
    /// `Invalid` for text that isn't a whole number of seconds, or one shorter than sidedb's shortest interval.
    pub fn parse(text: &str) -> Result<Self> {
        let shortest = sidedb::SyncPolicy::MIN_INTERVAL;
        let interval = text
            .trim()
            .parse::<u64>()
            .map(Duration::from_secs)
            .map_err(|_| Error::Invalid(format!("{text:?} isn't a whole number of seconds")))?;
        if interval < shortest {
            return Err(Error::Invalid(format!(
                "{text:?} is shorter than sidedb's shortest interval, {} s",
                shortest.as_secs()
            )));
        }
        Ok(Self(interval))
    }

    /// Its length.
    #[must_use]
    pub fn duration(self) -> Duration {
        self.0
    }
}

/// sidedb's error as atm's.
fn failed(e: &sidedb::Error) -> Error {
    Error::failed(format!("the sidedb store: {e}"))
}

/// One collection's items as the store last read them, the record they make and its vocabulary: each collection keeps
/// its own settings and statuses in the database (ADR-019), so each part is written back by its own plan.
#[derive(Debug, Default)]
struct CollectionItems {
    items: ProjectItems,
    record: ProjectRecord,
    vocabulary: Vocabulary,
}

impl CollectionItems {
    /// The record it holds, with its vocabulary.
    fn context(&self) -> RecordContext<'_> {
        RecordContext {
            record: &self.record,
            vocabulary: &self.vocabulary,
        }
    }
}

/// Every item as the store last read them from the change feed, each collection's apart, the one record of them all
/// (ADR-020: each item saying its collection), and where the feed was left.
#[derive(Debug, Default)]
struct ItemSnapshot {
    tasks: CollectionItems,
    inbox: CollectionItems,
    cursor: Option<Cursor>,
    record: ProjectRecord,
}

impl ItemSnapshot {
    /// The part of `collection`'s items.
    fn part(&self, collection: Collection) -> &CollectionItems {
        match collection {
            Collection::Tasks => &self.tasks,
            Collection::Inbox => &self.inbox,
        }
    }

    fn part_mut(&mut self, collection: Collection) -> &mut ProjectItems {
        match collection {
            Collection::Tasks => &mut self.tasks.items,
            Collection::Inbox => &mut self.inbox.items,
        }
    }

    /// The record the inbox's items hold. Without settings of its own yet (before its first write) it has the tasks'
    /// format and key, as the JSON store's empty collection has (ADR-019).
    fn inbox_record(&self) -> ProjectRecord {
        let record = self.inbox.items.record();
        if self.inbox.items.settings().is_some() {
            return record;
        }
        let info = self
            .tasks
            .items
            .settings()
            .cloned()
            .unwrap_or_default()
            .for_collection(Collection::Inbox);
        ProjectRecord::of(info, record.tasks().to_vec())
    }

    /// Read what the feed has after the cursor into the items, and the records again if any changed.
    fn refresh(&mut self, db: &LoroSqliteDatabase) -> Result<()> {
        let query = match self.cursor {
            Some(cursor) => ChangesQuery::new().since(cursor),
            None => ChangesQuery::new(),
        };
        let mut changed = self.cursor.is_none();
        for update in db.changes(&query).map_err(|e| failed(&e))? {
            let update = update.map_err(|e| failed(&e))?;
            self.cursor = Some(update.cursor());
            match update {
                Update::Item { item, .. } => {
                    changed = true;
                    self.tasks.items.remove(&item.id());
                    self.inbox.items.remove(&item.id());
                    if !item.is_deleted() {
                        let (collection, decoded) = record::decode_item(&item);
                        self.part_mut(collection).put(item.id(), decoded);
                    }
                }
                Update::Removed { id, .. } => {
                    changed = true;
                    self.tasks.items.remove(&id);
                    self.inbox.items.remove(&id);
                }
                Update::Reset { .. } => {
                    changed = true;
                    self.tasks.items.clear();
                    self.inbox.items.clear();
                }
                _ => {}
            }
        }
        if changed {
            self.tasks.record = self.tasks.items.record();
            self.tasks.vocabulary = Vocabulary::of_record(&self.tasks.record)?;
            self.inbox.record = self.inbox_record();
            self.inbox.vocabulary = Vocabulary::of_record(&self.inbox.record)?;
            self.record = merged(self.tasks.record.clone(), &self.inbox.record);
        }
        Ok(())
    }
}

/// The lines of one import, in sidedb's line format.
fn import(db: &LoroSqliteDatabase, lines: &[record::ImportLine]) -> Result<Vec<sidedb::ItemId>> {
    if lines.is_empty() {
        return Ok(Vec::new());
    }
    let text: String = lines
        .iter()
        .map(atm_common::json_text::to_json_line)
        .collect();
    db.items()
        .import(&mut text.as_bytes())
        .map_err(|e| failed(&e))
}

/// A project's task data of one collection (ADR-019) as items of one database in a sidedb repository (a clone's, or one
/// in memory for tests): both collections in the one database, as links don't cross databases.
pub struct SidedbStore<R: Repository<Database = LoroSqliteDatabase>> {
    repo: R,
    database: DatabaseName,
    /// The project's root, its task folder in it: none for a store in memory
    root: Option<PathBuf>,
    /// Who its writes are by, once atm's actor is known: the repository's own author until then (the clone's git user)
    author: Option<Author>,
    /// The replica's schedule the project's configuration sets: sidedb's own when none
    interval: Option<SyncInterval>,
    /// The database's handle, writing as `author`
    db: OnceCell<Option<LoroSqliteDatabase>>,
    loaded: OnceCell<Result<ItemSnapshot>>,
}

impl<R: Repository<Database = LoroSqliteDatabase>> std::fmt::Debug for SidedbStore<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SidedbStore")
            .field("database", &self.database)
            .finish_non_exhaustive()
    }
}

impl SidedbStore<GitRepository> {
    /// The key a project's configuration names this store by (its `store`), and the [`crate::StoreRegistry`] opens it
    /// under.
    pub const KEY: &'static str = "sidedb";

    /// The sidedb store of the project `config` says, in its clone's database (`store.database`), its replica syncing on
    /// the interval it sets (`store.sync_interval`). Nothing is read until something is asked for.
    ///
    /// # Errors
    /// A configuration that says no root; the task folder's checks; the clone's sidedb repository can't be opened.
    pub fn open(config: &ProjectConfig) -> Result<Self> {
        let root = config.root().ok_or_else(|| {
            Error::Invalid("the configuration of a store `sidedb` says no root".into())
        })?;
        check_task_folder(&root, &root.join(TASK_DIR))?;
        let repo = GitRepository::open(&RepositoryOptions::new(&root)).map_err(|e| failed(&e))?;
        let database = DatabaseName::of(config.get(STORE_DATABASE_KEY));
        Ok(Self::of(repo, database, Some(root)).syncing_every(sync_interval(config)))
    }
}

/// The sync interval `config` sets (`store.sync_interval`): none when it sets none, or a value that isn't one, read as
/// missing (`atm doctor` names it, [`sync_interval_problem`]).
#[must_use]
pub fn sync_interval(config: &ProjectConfig) -> Option<SyncInterval> {
    SyncInterval::parse(config.get(STORE_SYNC_INTERVAL_KEY)?).ok()
}

/// What is wrong with the sync interval `config` sets, in `atm doctor`'s words; none when it sets none or a good one.
#[must_use]
pub fn sync_interval_problem(config: &ProjectConfig) -> Option<String> {
    let text = config.get(STORE_SYNC_INTERVAL_KEY)?;
    SyncInterval::parse(text)
        .err()
        .map(|e| format!("{STORE_SYNC_INTERVAL_KEY}: {e}"))
}

impl<R: Repository<Database = LoroSqliteDatabase>> SidedbStore<R> {
    /// The store of `database` in `repo`, for the project at `root` (none: in no working copy).
    #[must_use]
    pub fn of(repo: R, database: DatabaseName, root: Option<PathBuf>) -> Self {
        Self {
            repo,
            database,
            root,
            author: None,
            interval: None,
            db: OnceCell::new(),
            loaded: OnceCell::new(),
        }
    }

    /// The same, its replica syncing every `interval` (sidedb's own schedule with none).
    #[must_use]
    pub fn syncing_every(mut self, interval: Option<SyncInterval>) -> Self {
        self.interval = interval;
        self
    }

    /// The database, when it exists, writing as the store's author, its replica on the configured schedule.
    fn db(&self) -> Option<&LoroSqliteDatabase> {
        self.db
            .get_or_init(|| {
                let db = self.repo.database(Some(self.database.as_str())).ok()?;
                self.schedule(&db);
                Some(match &self.author {
                    Some(author) => db.with_author(author.clone()),
                    None => db,
                })
            })
            .as_ref()
    }

    /// Put the replica of `db` on the configured schedule. A replica that can't take it (read-only) keeps its own:
    /// the schedule only says when syncs run, and never stops a command.
    fn schedule(&self, db: &LoroSqliteDatabase) {
        if let Some(interval) = self.interval {
            let _ = db.update(&Settings::new().sync_every(interval.duration()));
        }
    }

    fn no_data(&self) -> Error {
        Error::failed(format!(
            "no task data: the sidedb store has no database {:?} yet (atm db init creates it)",
            self.database.as_str()
        ))
    }

    fn read(&self) -> Result<&ItemSnapshot> {
        self.loaded
            .get_or_init(|| {
                let db = self.db().ok_or_else(|| self.no_data())?;
                let mut snapshot = ItemSnapshot::default();
                snapshot.refresh(db)?;
                Ok(snapshot)
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    /// The cursor after the latest change the database holds: the snapshot's, or a later one's.
    fn latest_cursor(&self) -> Option<Cursor> {
        let db = self.db()?;
        let since = self.read().ok()?.cursor;
        let query = since.map_or_else(ChangesQuery::new, |c| ChangesQuery::new().since(c));
        let mut latest = since;
        for update in db.changes(&query).ok()? {
            latest = Some(update.ok()?.cursor());
        }
        latest
    }

    /// Make the items hold `record`, each collection's part by its own plan (the tasks' first, which the inbox's links
    /// may reach), when it changed.
    fn write(
        db: &LoroSqliteDatabase,
        snapshot: &ItemSnapshot,
        record: &ProjectRecord,
    ) -> Result<()> {
        let tasks = tasks_part(record);
        if tasks != snapshot.tasks.record {
            Self::write_part(db, snapshot, Collection::Tasks, &tasks)?;
        }
        let inbox = inbox_part(record, &snapshot.inbox.record);
        if inbox != snapshot.inbox.record {
            Self::write_part(db, snapshot, Collection::Inbox, &inbox)?;
        }
        Ok(())
    }

    /// Make `collection`'s items hold `record`: one import of the writes it needs, then the links to the items it
    /// created. A link may reach the other collection's items.
    fn write_part(
        db: &LoroSqliteDatabase,
        snapshot: &ItemSnapshot,
        collection: Collection,
        record: &ProjectRecord,
    ) -> Result<()> {
        let part = snapshot.part(collection);
        let other = snapshot.part(match collection {
            Collection::Tasks => Collection::Inbox,
            Collection::Inbox => Collection::Tasks,
        });
        let vocabulary = Vocabulary::of_record(record)?;
        let after = RecordContext {
            record,
            vocabulary: &vocabulary,
        };
        let plan = part
            .items
            .plan(part.context(), after, &other.items.names())?;
        // A plan of no writes imports nothing
        let ids = import(db, &plan.lines)?;
        let mut names = part.items.names();
        for (line, name) in &plan.created {
            if let Some(id) = ids.get(*line) {
                names.insert(name.clone(), *id);
            }
        }
        import(db, &record::link_lines(&plan.later_links, &names))?;
        Ok(())
    }

    /// The tasks sidedb derives ready, of either collection, by the IDs atm knows them by.
    fn ready_ids(&self) -> Result<Vec<atm_common::TaskId>> {
        let snapshot = self.read()?;
        let db = self.db().ok_or_else(|| self.no_data())?;
        let ids = db
            .items()
            .ids(&Query::kind(schema::TASK).eq("ready", true))
            .map_err(|e| failed(&e))?;
        // No limit: the whole list on one page
        Ok(ids
            .entries
            .iter()
            .filter_map(|id| {
                snapshot
                    .tasks
                    .items
                    .task(id)
                    .or_else(|| snapshot.inbox.items.task(id))?
                    .id()
                    .cloned()
            })
            .collect())
    }

    /// The tasks of either collection whose searched fields match `text`, from sidedb's full-text index, best match
    /// first: every page of matches read (sidedb counts none without reading them), a task met twice (a page moved by
    /// a write between two reads) listed once.
    fn searched_ids(&self, text: &SearchText) -> Result<Vec<atm_common::TaskId>> {
        let snapshot = self.read()?;
        let db = self.db().ok_or_else(|| self.no_data())?;
        let mut query = SearchQuery::new(text.as_str());
        let mut met = std::collections::HashSet::new();
        let mut ids = Vec::new();
        loop {
            let page = db.items().search(&query).map_err(|e| failed(&e))?;
            for item in page
                .entries
                .iter()
                .filter(|i| i.kind().as_str() == schema::TASK)
            {
                let task = snapshot
                    .tasks
                    .items
                    .task(&item.id())
                    .or_else(|| snapshot.inbox.items.task(&item.id()));
                if let Some(id) = task
                    .and_then(Task::id)
                    .filter(|id| met.insert((*id).clone()))
                {
                    ids.push(id.clone());
                }
            }
            match page.next {
                Some(next) => query = SearchQuery::new(text.as_str()).after(next),
                None => return Ok(ids),
            }
        }
    }

    /// Each sprint's counts by status kind, from its aggregates.
    fn counts(&self) -> Result<BTreeMap<atm_common::SprintId, KindCounts>> {
        let db = self.db().ok_or_else(|| self.no_data())?;
        let mut counts = BTreeMap::new();
        for item in db
            .items()
            .list(&Query::kind(schema::SPRINT))
            .map_err(|e| failed(&e))?
        {
            let Some(id) = item
                .field("id")
                .and_then(|v| scalar::from_scalar::<String>(&scalar::field_scalar(v)).ok())
                .and_then(|id| atm_common::SprintId::parse(&id).ok())
            else {
                continue;
            };
            let mut by_kind = KindCounts::default();
            for kind in Kind::ALL {
                if let Some(Scalar::Int(n)) = item.derived_field(kind.as_str()) {
                    by_kind.add_count(kind, usize::try_from(*n).unwrap_or(0));
                }
            }
            counts.insert(id, by_kind);
        }
        Ok(counts)
    }

    fn here(&self) -> WorkLocation {
        let root = self.root.clone();
        WorkLocation {
            worktree: root
                .as_ref()
                .and_then(|r| atm_common::WorktreePath::of(r).ok()),
            branch: root.as_deref().and_then(crate::git::checked_out_branch),
        }
    }

    fn apply(&mut self, change: &mut dyn FnMut(&mut ChangeData) -> Result<()>) -> Result<()> {
        // atm's read, change and write of the record, one at a time across processes, as the JSON store's
        let dir = self.root.as_ref().map(|root| root.join(TASK_DIR));
        let _lock = match dir {
            Some(dir) if dir.is_dir() => Some(lock::lock(&dir, None)?),
            _ => None,
        };
        let mut snapshot = match self.loaded.take() {
            Some(Ok(snapshot)) => snapshot,
            _ => ItemSnapshot::default(),
        };
        let db = self.db().ok_or_else(|| self.no_data())?;
        snapshot.refresh(db)?;
        // Keys two clones gave alike while apart, settled before the change reads them (ADR-009), in each collection
        for collection in Collection::ALL {
            if let Some((settled, _)) = renumber::renumbered(&snapshot.part(collection).record) {
                Self::write_part(db, &snapshot, collection, &settled)?;
                snapshot.refresh(db)?;
            }
        }
        let mut work = ChangeData::new(
            snapshot.record.clone(),
            self.here(),
            atm_common::ByteCount::default(),
            Box::new(|| Ok(ProjectRecord::new())),
        );
        change(&mut work)?;
        if work.changed_archive().is_some() {
            return Err(Error::failed(NO_ARCHIVE));
        }
        first_beats(&mut work.record);
        if work.record != snapshot.record {
            Self::write(db, &snapshot, &work.record)?;
        }
        snapshot.refresh(db)?;
        let _ = self.loaded.set(Ok(snapshot));
        work.take_deferred().map_or(Ok(()), Err)
    }
}

/// A heartbeat for each worker taken without one, at its take (ATM-1085): this store carries a worker's heartbeat to
/// the other clones, so a loop there skips its task while it lives. Its worker's commands and its review watch renew it
/// from then.
fn first_beats(record: &mut ProjectRecord) {
    for task in record.tasks_mut() {
        if task.heartbeat().is_none()
            && let Some(since) = task.worker().map(atm_common::task::Assignment::since)
        {
            task.beat(atm_common::task::Heartbeat::new(
                since,
                atm_common::task::HeartbeatSource::Command,
            ));
        }
    }
}

impl<R: Repository<Database = LoroSqliteDatabase>> Store for SidedbStore<R> {
    fn vocabulary(&self) -> Result<&Vocabulary> {
        Ok(&self.read()?.tasks.vocabulary)
    }

    fn list_tasks(&self) -> Result<Vec<&Task>> {
        Ok(self.read()?.record.tasks().iter().collect())
    }

    fn get_task(&self, id: &atm_common::TaskId) -> Result<Option<&Task>> {
        Ok(self.read()?.record.task(id))
    }

    /// Not needed: finished tasks stay, and its lists come from sidedb's index (ADR-017 §2, ATM-1083).
    fn archive_support(&self) -> crate::ArchiveSupport {
        crate::ArchiveSupport::NotNeeded(NO_ARCHIVE)
    }

    /// None: a project on sidedb keeps no archive (ADR-017 §2).
    fn get_archived_task(&self, _id: &atm_common::TaskId) -> Result<Option<&Task>> {
        Ok(None)
    }

    fn list_archived(&self) -> Result<Vec<&Task>> {
        Ok(Vec::new())
    }

    fn working_copy(&self) -> Option<&std::path::Path> {
        self.root.as_deref()
    }

    fn record(&self) -> Result<&ProjectRecord> {
        Ok(&self.read()?.record)
    }

    /// Nothing measured: the database's size is sidedb's, and no archive hint applies.
    fn stored_size(&self) -> StoredSize {
        StoredSize::default()
    }

    fn change(&mut self, change: &mut dyn FnMut(&mut ChangeData) -> Result<()>) -> Result<()> {
        self.apply(change)
    }

    fn exists(&self) -> bool {
        self.db().is_some()
    }

    fn create(&mut self, record: &ProjectRecord) -> Result<()> {
        if self.exists() {
            return Err(Error::failed(format!(
                "the sidedb store has a database {:?} already",
                self.database.as_str()
            )));
        }
        let db = self
            .repo
            .create(self.database.as_str(), Some(&schema::schema()))
            .map_err(|e| failed(&e))?;
        let db = match &self.author {
            Some(author) => db.with_author(author.clone()),
            None => db,
        };
        Self::write(&db, &ItemSnapshot::default(), record)?;
        self.db = OnceCell::from(Some(db));
        self.loaded = OnceCell::new();
        Ok(())
    }

    fn branch(&self) -> Option<atm_common::BranchName> {
        self.root
            .as_deref()
            .and_then(crate::git::checked_out_branch)
    }

    /// Supported: a task's status is the same on every branch (ADR-017 §2).
    fn task_branches(&self) -> crate::TaskBranchSupport {
        crate::TaskBranchSupport::Supported
    }

    /// sidedb's query of its derived `ready`: no task loaded to answer it.
    fn ready_tasks(&self) -> Option<Result<Vec<atm_common::TaskId>>> {
        Some(self.ready_ids())
    }

    /// sidedb's full-text index (ATM-1166): no task matched in memory.
    fn search(&self, text: &SearchText) -> Result<Vec<atm_common::TaskId>> {
        self.searched_ids(text)
    }

    /// Each change sidedb records is by `author`, by name (ADR-017 §2): the handle is opened again as that author,
    /// what was read kept.
    fn write_as(&mut self, author: &atm_common::Actor) {
        self.author = Some(Author::new(author.to_string()));
        self.db = OnceCell::new();
    }

    /// Each sprint item's aggregates, one by status kind, kept by sidedb as its tasks change: of the tasks alone (an
    /// inbox item is in no sprint, ADR-019's policy).
    fn sprint_counts(&self) -> Option<Result<BTreeMap<atm_common::SprintId, KindCounts>>> {
        Some(self.counts())
    }

    /// The task data's revision is the change feed's cursor after its latest change.
    fn stamp(&self) -> StoreStamp {
        StoreStamp {
            tasks: self
                .latest_cursor()
                .map(|c| Revision::of_text(&c.to_string())),
            ..StoreStamp::default()
        }
    }

    /// The change feed followed on a handle of its own, on a thread of its own, from its latest change on.
    fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        let Some(db) = self.repo.database(Some(self.database.as_str())).ok() else {
            return Err(self.no_data());
        };
        let start = self.latest_cursor();
        let (stop, stopped) = channel::<()>();
        std::thread::Builder::new()
            .name("atm-sidedb-feed".into())
            .spawn(move || follow(&db, start, &on_change, &stopped))
            .map_err(|e| Error::failed(format!("following the items' changes: {e}")))?;
        Ok(Subscription::new(stop))
    }

    /// The store's own tasks: every working copy has the same.
    fn copy_tasks(&self, _folder: &str) -> Vec<Task> {
        self.list_tasks()
            .map(|tasks| tasks.into_iter().cloned().collect())
            .unwrap_or_default()
    }

    fn copy_store(&self, folder: &str) -> Result<Box<dyn Store>> {
        Err(Error::failed(format!(
            "{folder}: a project whose tasks are in sidedb has one task list for every working copy"
        )))
    }
}

/// Tell `on_change` of each change after `start` until the subscription is dropped (`stopped` disconnects).
fn follow(
    db: &LoroSqliteDatabase,
    start: Option<Cursor>,
    on_change: &OnChange,
    stopped: &std::sync::mpsc::Receiver<()>,
) {
    let mut cursor = start;
    while let Err(TryRecvError::Empty) = stopped.try_recv() {
        let query = cursor
            .map_or_else(ChangesQuery::new, |c| ChangesQuery::new().since(c))
            .follow()
            .timeout(FOLLOW_TIMEOUT);
        let Ok(updates) = db.changes(&query) else {
            std::thread::sleep(FOLLOW_TIMEOUT);
            continue;
        };
        for update in updates {
            let Ok(update) = update else { break };
            cursor = Some(update.cursor());
            on_change();
            if matches!(stopped.try_recv(), Err(TryRecvError::Disconnected)) {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests;
