//! The sidedb store (ADR-017, ATM-1081): a project's tasks as sidedb items, in a database of the clone
//! (`store = sidedb`, `store.database`), synced by sidedb through a ref of its own (its name sidedb's, never read
//! here), never in the working tree. One status per task, the same in every working copy and branch.
//!
//! The store keeps each item as what it is (a task, a sprint, a release, a status, the project's settings:
//! [`record::ProjectItem`]). The rules read the record they always have, assembled from those
//! ([`record::ProjectItems::record`]). A changed record is written back item by item, in one import: only the items
//! whose value changed ([`record::ProjectItems::plan`]). The items are read once from the change feed, and again only
//! from where it was left (its cursor), which is also the store's revision and what its subscription follows (atm-fs's
//! [`feed`], as the review store's). Its schema is built from atm's JSON Schemas ([`schema`]).
//!
//! Each write is recorded by atm's actor ([`Store::write_as`]), or the clone's git user when there is none.
//!
//! It syncs on sidedb's own schedule (every interval, soon after a write), whose interval `store.sync_interval` sets;
//! keys two clones gave alike while apart are settled before the next change ([`renumber`]).
//!
//! Both collections (ADR-019) are in the one database, a store opened on each: an item's `collection` field says whose
//! it is, and a store writes only its own. A task's `from` is a link, which may reach the other collection (an inbox
//! item's tasks are read from its other end). No archive (ATM-1083): finished tasks and decided items stay.

pub mod clash;
pub mod history;
mod lazy;
mod page;
pub mod record;
pub mod renumber;
pub mod schema;

use atm_fs::sidedb::lines::{ImportLine, import};
use atm_fs::sidedb::{DatabaseName, SyncInterval, feed, scalar};

use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::path::PathBuf;

use atm_common::project_config::{STORE_DATABASE_KEY, STORE_SYNC_INTERVAL_KEY};
use atm_common::search::SearchText;
use atm_common::sync_status::{SyncStatus, SyncTime, WriteQueue};
use atm_common::{
    Collection, Error, Kind, KindCounts, ProjectConfig, ProjectRecord, Result, Revision, TASK_DIR,
    Task, Vocabulary,
};
use sidedb::{
    Author, ChangesQuery, ClashQuery, Clashes, Cursor, Database, GitRepository, HistoryQuery,
    Items, LoroSqliteDatabase, Query, Repository, RepositoryOptions, Scalar, SearchQuery, Update,
};

/// The lines of one import, written whole or not at all.
fn write_lines(db: &LoroSqliteDatabase, lines: &[ImportLine]) -> Result<Vec<sidedb::ItemId>> {
    import(db, lines).map_err(|e| failed(&e))
}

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
        let database = DatabaseName::or(config.get(STORE_DATABASE_KEY), DEFAULT_DATABASE);
        let interval = SyncInterval::of(config, STORE_SYNC_INTERVAL_KEY);
        Ok(Self::of(repo, database, Some(root)).syncing_every(interval))
    }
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
                let db = self.repo.database(self.database.as_str()).ok()?;
                // atm's latest schema (ATM-1229); a database that refuses it (one a later sidedb wrote, read and never
                // written) stays at its version, readable, its search finding less
                let _ = schema::upgrade(&db);
                SyncInterval::schedule(self.interval, &db);
                Some(match &self.author {
                    Some(author) => db.with_author(author.clone()),
                    None => db,
                })
            })
            .as_ref()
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
                // Said with ATM_TIMINGS: the benchmark checks a page is served without it (ATM-1257)
                let _reading = atm_common::timings::phase("sidedb: every item read");
                let db = self.db().ok_or_else(|| self.no_data())?;
                let mut snapshot = ItemSnapshot::default();
                snapshot.refresh(db)?;
                Ok(snapshot)
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    /// The cursor after the latest change the database holds, asked of sidedb without reading an item (0.7's
    /// `Database::cursor`, ATM-1257): a request's stamp costs microseconds, not a read of every task.
    fn latest_cursor(&self) -> Option<Cursor> {
        self.db()?.cursor().ok()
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
        let ids = write_lines(db, &plan.lines)?;
        let mut names = part.items.names();
        for (line, name) in &plan.created {
            if let Some(id) = ids.get(*line) {
                names.insert(name.clone(), *id);
            }
        }
        write_lines(db, &record::link_lines(&plan.later_links, &names))?;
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
    /// first: only tasks searched (`SearchQuery::kind`, ATM-1229, so a page holds its limit of them), every page of
    /// matches read (sidedb counts none without reading them), a task met twice (a page moved by a write between two
    /// reads) listed once.
    fn searched_ids(&self, text: &SearchText) -> Result<Vec<atm_common::TaskId>> {
        let snapshot = self.read()?;
        let db = self.db().ok_or_else(|| self.no_data())?;
        let tasks = || SearchQuery::new(text.as_str()).kind(schema::TASK);
        let mut query = tasks();
        let mut met = std::collections::HashSet::new();
        let mut ids = Vec::new();
        loop {
            let page = db.items().search(&query).map_err(|e| failed(&e))?;
            for item in &page.entries {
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
                Some(next) => query = tasks().after(next),
                None => return Ok(ids),
            }
        }
    }

    /// Every unsettled clash on a task of either collection, every page of them, by the task's ID.
    fn task_clashes(&self) -> Result<Vec<atm_common::clash::FieldClash>> {
        let snapshot = self.read()?;
        let db = self.db().ok_or_else(|| self.no_data())?;
        let mut query = ClashQuery::new().kind(schema::TASK);
        let mut clashes = Vec::new();
        loop {
            let page = db.clashes().list(&query).map_err(|e| failed(&e))?;
            for c in &page.entries {
                let task = snapshot
                    .tasks
                    .items
                    .task(&c.item)
                    .or_else(|| snapshot.inbox.items.task(&c.item));
                if let Some(id) = task.and_then(Task::id) {
                    clashes.push(clash::field_clash(c, id.clone()));
                }
            }
            match page.next {
                Some(next) => query = ClashQuery::new().kind(schema::TASK).after(next),
                None => return Ok(clashes),
            }
        }
    }

    /// Task `id`'s latest `limit` revisions, of either collection, newest first: one page of its item's history, a
    /// revision more asked to tell whether there are older ones.
    fn revisions(
        &self,
        id: &atm_common::TaskId,
        limit: std::num::NonZeroU32,
    ) -> Result<atm_common::revision_history::TaskRevisions> {
        let snapshot = self.read()?;
        let item = snapshot
            .tasks
            .items
            .item_of(id)
            .or_else(|| snapshot.inbox.items.item_of(id))
            .ok_or_else(|| Error::NotFound(format!("no task {id}")))?;
        let db = self.db().ok_or_else(|| self.no_data())?;
        let history = db
            .items()
            .history(
                item,
                &HistoryQuery::new()
                    .newest_first()
                    .limit(limit.get().saturating_add(1)),
            )
            .map_err(|e| failed(&e))?;
        Ok(atm_common::revision_history::TaskRevisions::newest(
            history
                .revisions
                .entries
                .iter()
                .map(history::task_revision)
                .collect(),
            limit,
            history.trimmed,
        ))
    }

    /// Settle `id` with `value`: sidedb's own settle, as the store's author; the items read again after it.
    fn settle_clash(
        &mut self,
        id: &atm_common::clash::ClashId,
        value: Option<&atm_common::clash::ClashValue>,
    ) -> Result<()> {
        let clash: sidedb::ClashId = id
            .as_str()
            .parse()
            .map_err(|_| Error::Invalid(format!("{} names no clash", id.as_str())))?;
        let db = self.db().ok_or_else(|| self.no_data())?;
        let settled = db
            .clashes()
            .settle(&clash, value.map(clash::scalar_of))
            .map_err(|e| match e {
                sidedb::Error::ClashChanged(_) => Error::Conflict(format!(
                    "the clash {} changed or was settled since: look at it again",
                    id.as_str()
                )),
                e => failed(&e),
            });
        self.loaded = OnceCell::new();
        settled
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

    fn status_ids(&self) -> crate::StatusIdSupport {
        crate::StatusIdSupport::Fixed(
            "on sidedb a status's ID is fixed once made: each task holds it (give every status its ID, and change its label to rename it)",
        )
    }

    /// A sync now (sidedb's `sync_with` and `now`), when the database exists: none to sync without one.
    fn sync(&self) -> Result<()> {
        let Some(db) = self.db() else {
            return Ok(());
        };
        db.sync_with(&sidedb::SyncOptions::new().now())
            .map(|_| ())
            .map_err(|e| failed(&e))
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
            .create_with(self.database.as_str())
            .schema(&schema::schema())
            .build()
            .map_err(|e| failed(&e))?;
        schema::upgrade(&db).map_err(|e| failed(&e))?;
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

    /// sidedb's index, on the page lens's fields (ATM-1252), where it answers the page exactly.
    fn task_page(
        &self,
        query: &crate::page_query::TaskPageQuery,
    ) -> Option<Result<crate::page_query::TaskIdPage>> {
        let db = self.db()?;
        // The collection's vocabulary, from its settings alone (ATM-1254), as a view of the collection has it
        let vocabulary = lazy::settings_record(db).and_then(|record| {
            Vocabulary::of_record(&crate::working::collection_record(
                &record,
                query.collection,
            ))
        });
        match vocabulary {
            Ok(vocabulary) => page::task_page(db, &vocabulary, query),
            Err(e) => Some(Err(e)),
        }
    }

    /// The settings' items alone (ATM-1254).
    fn settings_record(&self) -> Option<Result<ProjectRecord>> {
        Some(lazy::settings_record(self.db()?))
    }

    /// By their indexed IDs (ATM-1254).
    fn read_tasks(&self, ids: &[atm_common::TaskId]) -> Option<Result<Vec<Task>>> {
        Some(lazy::read_tasks(self.db()?, ids))
    }

    /// By the fields naming a task, indexed by their elements (ATM-1254).
    fn tasks_naming(&self, id: &atm_common::TaskId) -> Option<Result<Vec<Task>>> {
        Some(lazy::tasks_naming(self.db()?, id))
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

    /// The replica's record of its syncing, as sidedb keeps it in the database's file (read, never synced): none until
    /// the database exists.
    fn sync_status(&self) -> Option<Result<SyncStatus>> {
        let db = self.db()?;
        Some(db.status().map_err(|e| failed(&e)).map(|shown| {
            let status = shown.status;
            SyncStatus::of(
                status.last_success.map(SyncTime::from_unix_millis),
                status
                    .last_failure
                    .map(|f| (SyncTime::from_unix_millis(f.time), f.message)),
                if status.pending_writes {
                    WriteQueue::Waiting
                } else {
                    WriteQueue::Empty
                },
            )
        }))
    }

    /// sidedb's unsettled clashes on tasks (its ADR-010): those atm's rules settle (the status, the worker) are never
    /// listed.
    fn clashes(&self) -> Result<Vec<atm_common::clash::FieldClash>> {
        self.task_clashes()
    }

    /// sidedb's item history: one writer's changes close together may be one revision (the sidedb 0.4 spike)
    fn task_history(
        &self,
        id: &atm_common::TaskId,
        limit: std::num::NonZeroU32,
    ) -> Option<Result<atm_common::revision_history::TaskRevisions>> {
        Some(self.revisions(id, limit))
    }

    fn settle(
        &mut self,
        clash: &atm_common::clash::ClashId,
        value: Option<&atm_common::clash::ClashValue>,
    ) -> Result<()> {
        self.settle_clash(clash, value)
    }

    /// A task file left in the task folder (ATM-1086): a clone that hadn't pulled the project's move to sidedb, its
    /// changes in that file read by no one until it is carried over. Every command is refused until it is.
    fn problems(&self) -> Result<crate::interface::Problems> {
        use atm_common::PathText as _;
        let left = self
            .root
            .as_ref()
            .map(|root| root.join(TASK_DIR).join(atm_common::TASKS_FILE))
            .filter(|file| file.is_file());
        Ok(crate::interface::Problems {
            file: left
                .map(|file| {
                    vec![format!(
                        "{} is left from before this project moved to sidedb (atm db convert): its changes aren't read; atm db convert --to sidedb carries them over and removes it",
                        file.shown()
                    )]
                })
                .unwrap_or_default(),
            tasks: std::collections::HashMap::new(),
        })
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
        let Some(db) = self.repo.database(self.database.as_str()).ok() else {
            return Err(self.no_data());
        };
        feed::subscribe(db, self.latest_cursor(), on_change, "atm-sidedb-feed")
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

#[cfg(test)]
mod tests;
