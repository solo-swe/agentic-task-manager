mod changes;
pub mod clash;
mod doctor;
mod entry_dao;
pub mod history;
mod lazy;
mod page;
mod project_dao;
pub mod record;
pub mod renumber;
pub mod schema;
mod task_dao;
mod updates;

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
    Items, Query, Repository, RepositoryOptions, Scalar, SearchQuery, Update,
};

use atm_common::timings::phase;

const LINES_PER_IMPORT: usize = 1_000;

fn write_lines(db: &impl Database, lines: &[ImportLine]) -> Result<Vec<sidedb::ItemId>> {
    let mut ids = Vec::with_capacity(lines.len());
    for batch in lines.chunks(LINES_PER_IMPORT) {
        ids.extend(import(db, batch).map_err(|e| failed(&e))?);
    }
    Ok(ids)
}

use crate::collection_parts::{inbox_part, merged, tasks_part};
use crate::folder::check_task_folder;
use crate::interface::{StorageReport, Store, StoredSize};
use crate::jsongit::lock;
use crate::stamp::StoreStamp;
use crate::subscription::{OnChange, Subscription};
use record::{ProjectItems, RecordContext};

/// The database a project's items are kept in when its configuration names none (ADR-017 §2).
pub const DEFAULT_DATABASE: &str = "atm";

const FULL_SCAN_PAGE: u32 = 10_000;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct DatabaseKey {
    root: PathBuf,
    database: String,
}

const KEPT_PER_DATABASE: usize = 16;

#[derive(Default)]
struct KeptDatabases {
    kept: std::sync::Mutex<
        std::collections::HashMap<DatabaseKey, Vec<Box<dyn std::any::Any + Send>>>,
    >,
}

impl KeptDatabases {
    fn take<D: Database + Send + 'static>(&self, key: &DatabaseKey) -> Option<D> {
        let mut kept = self.kept.lock().ok()?;
        let idle = kept.get_mut(key)?;
        let at = idle.iter().rposition(|db| db.is::<D>())?;
        idle.swap_remove(at).downcast::<D>().ok().map(|db| *db)
    }

    fn give_back<D: Database + Send + 'static>(&self, key: DatabaseKey, db: D) {
        if let Ok(mut kept) = self.kept.lock() {
            let idle = kept.entry(key).or_default();
            if idle.len() < KEPT_PER_DATABASE {
                idle.push(Box::new(db));
            }
        }
    }

    #[cfg(test)]
    fn idle(&self, key: &DatabaseKey) -> usize {
        self.kept
            .lock()
            .map_or(0, |kept| kept.get(key).map_or(0, Vec::len))
    }
}

static KEPT: std::sync::LazyLock<KeptDatabases> = std::sync::LazyLock::new(KeptDatabases::default);

struct LentDatabase<D: Database + Send + 'static> {
    db: Option<D>,
    back_to: Option<DatabaseKey>,
}

impl<D: Database + Send + 'static> LentDatabase<D> {
    fn new(db: D, back_to: Option<DatabaseKey>) -> Self {
        Self {
            db: Some(db),
            back_to,
        }
    }

    fn get(&self) -> Option<&D> {
        self.db.as_ref()
    }

    fn returned_to(mut self) -> Option<DatabaseKey> {
        self.db = None;
        self.back_to.take()
    }

    fn writing_as(mut self, author: Author) -> Self {
        Self {
            db: self.db.take().map(|db| db.with_author(author)),
            back_to: self.back_to.take(),
        }
    }
}

impl<D: Database + Send + 'static> Drop for LentDatabase<D> {
    fn drop(&mut self) {
        if let (Some(key), Some(db)) = (self.back_to.take(), self.db.take()) {
            KEPT.give_back(key, db);
        }
    }
}

const NO_ARCHIVE: &str = "a project whose tasks are on sidedb needs no archive: finished tasks stay where they are, \
    and its lists come from sidedb's index";

fn failed(e: &sidedb::Error) -> Error {
    Error::failed(format!("the sidedb store: {e}"))
}

fn in_one_batch<D: Database, T>(db: &D, work: impl FnOnce(&D) -> Result<T>) -> Result<T> {
    atm_fs::sidedb::lines::in_one_batch(db, failed, work)
}

#[derive(Debug, Default)]
struct CollectionItems {
    items: ProjectItems,
    record: ProjectRecord,
    vocabulary: Vocabulary,
}

impl CollectionItems {
    fn context(&self) -> RecordContext<'_> {
        RecordContext {
            record: &self.record,
            vocabulary: &self.vocabulary,
        }
    }
}

#[derive(Debug, Default)]
struct ItemSnapshot {
    tasks: CollectionItems,
    inbox: CollectionItems,
    cursor: Option<Cursor>,
    record: ProjectRecord,
}

impl ItemSnapshot {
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

    fn refresh(&mut self, db: &impl Database) -> Result<()> {
        let query = match self.cursor {
            Some(cursor) => ChangesQuery::new().since(cursor),
            None => ChangesQuery::new(),
        };
        let mut changed = self.cursor.is_none();
        let feed = phase("sidedb read: the feed's changes, decoded");
        let mut decoding = std::time::Duration::ZERO;
        for update in db.changes(&query).map_err(|e| failed(&e))? {
            let update = update.map_err(|e| failed(&e))?;
            self.cursor = Some(update.cursor());
            match update {
                Update::Item { item, .. } => {
                    changed = true;
                    self.tasks.items.remove(&item.id());
                    self.inbox.items.remove(&item.id());
                    if !item.is_deleted() {
                        let started = std::time::Instant::now();
                        let (collection, decoded) = record::decode_item(&item);
                        decoding += started.elapsed();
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
        drop(feed);
        atm_common::timings::summed("sidedb read: of it, decoded by atm", decoding);
        let _records = phase("sidedb read: the records and vocabularies made");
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
pub struct SidedbStore<R: Repository<Database: Send + 'static>> {
    repo: R,
    database: DatabaseName,
    root: Option<PathBuf>,
    author: Option<Author>,
    interval: Option<SyncInterval>,
    config_problems: Vec<String>,
    db: OnceCell<Option<LentDatabase<R::Database>>>,
    loaded: OnceCell<Result<ItemSnapshot>>,
    settings: std::cell::RefCell<Option<SettingsAtCursor>>,
    vocabulary: OnceCell<Result<Vocabulary>>,
}

struct SettingsAtCursor {
    cursor: Cursor,
    settings: ProjectRecord,
}

impl<R: Repository<Database: Send + 'static>> std::fmt::Debug for SidedbStore<R> {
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
        let _t = phase("sidedb open: the repository");
        let repo = GitRepository::open(&RepositoryOptions::new(&root)).map_err(|e| failed(&e))?;
        let database = DatabaseName::or(config.get(STORE_DATABASE_KEY), DEFAULT_DATABASE);
        let interval = SyncInterval::of(config, STORE_SYNC_INTERVAL_KEY);
        let mut store = Self::of(repo, database, Some(root)).syncing_every(interval);
        store.config_problems = SyncInterval::problem(config, STORE_SYNC_INTERVAL_KEY)
            .into_iter()
            .collect();
        Ok(store)
    }
}

pub(crate) fn register(registry: &mut crate::StoreRegistry) {
    registry.register(
        SidedbStore::KEY,
        std::sync::Arc::new(|config: &ProjectConfig| {
            Ok(crate::task_store::TaskStore::Sidedb(Box::new(
                SidedbStore::open(config)?,
            )))
        }),
    );
}

impl<R: Repository<Database: Send + 'static>> SidedbStore<R> {
    /// The store of `database` in `repo`, for the project at `root` (none: in no working copy).
    #[must_use]
    pub fn of(repo: R, database: DatabaseName, root: Option<PathBuf>) -> Self {
        Self {
            repo,
            database,
            root,
            author: None,
            interval: None,
            config_problems: Vec::new(),
            db: OnceCell::new(),
            loaded: OnceCell::new(),
            settings: std::cell::RefCell::new(None),
            vocabulary: OnceCell::new(),
        }
    }

    /// The same, its replica syncing every `interval` (sidedb's own schedule with none).
    #[must_use]
    pub fn syncing_every(mut self, interval: Option<SyncInterval>) -> Self {
        self.interval = interval;
        self
    }

    fn open_database(&self) -> Option<R::Database> {
        let db = {
            let _t = phase("sidedb open: the database");
            self.repo.database(self.database.as_str()).ok()?
        };
        {
            let _t = phase("sidedb open: the schema upgraded");
            let _ = schema::upgrade(&db);
        }
        let _t = phase("sidedb open: the schedule attached");
        SyncInterval::schedule(self.interval, &db);
        Some(db)
    }

    fn key(&self) -> Option<DatabaseKey> {
        Some(DatabaseKey {
            root: self.root.clone()?,
            database: self.database.as_str().to_owned(),
        })
    }

    fn db(&self) -> Option<&R::Database> {
        self.db
            .get_or_init(|| {
                let key = self.key();
                let db = match key.as_ref().and_then(|key| KEPT.take(key)) {
                    Some(db) => db,
                    None => self.open_database()?,
                };
                let db = match &self.author {
                    Some(author) => db.with_author(author.clone()),
                    None => db,
                };
                Some(LentDatabase::new(db, key))
            })
            .as_ref()
            .and_then(LentDatabase::get)
    }

    fn data(&self) -> Result<&R::Database> {
        self.db().ok_or_else(|| self.no_data())
    }

    fn forget_reads(&mut self) {
        self.loaded = OnceCell::new();
        self.vocabulary = OnceCell::new();
    }

    fn no_data(&self) -> Error {
        Error::failed(format!(
            "no task data: the sidedb store has no database {:?} yet (atm db init creates it)",
            self.database.as_str()
        ))
    }

    fn latest_cursor(&self) -> Option<Cursor> {
        self.db()?.cursor().ok()
    }

    fn write(db: &impl Database, snapshot: &ItemSnapshot, record: &ProjectRecord) -> Result<()> {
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

    fn write_part(
        db: &impl Database,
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
        let plan = {
            let _t = phase("sidedb write: planned");
            part.items
                .plan(part.context(), after, &other.items.names())?
        };
        let ids = {
            let _t = phase("sidedb write: imported");
            write_lines(db, &plan.lines)?
        };
        let mut names = part.items.names();
        for (line, name) in &plan.created {
            if let Some(id) = ids.get(*line) {
                names.insert(name.clone(), *id);
            }
        }
        let _t = phase("sidedb write: links imported");
        write_lines(db, &record::link_lines(&plan.later_links, &names))?;
        Ok(())
    }

    fn ready_ids(&self) -> Result<Vec<atm_common::TaskId>> {
        let db = self.data()?;
        let items = db
            .items()
            .ids(&Query::kind(schema::TASK).eq("ready", true))
            .map_err(|e| failed(&e))?
            .entries;
        let mut ids = lazy::task_ids_of(db, &items)?;
        Ok(items.iter().filter_map(|item| ids.remove(item)).collect())
    }

    fn searched_ids(&self, text: &SearchText) -> Result<Vec<atm_common::TaskId>> {
        let db = self.data()?;
        let tasks = || {
            SearchQuery::new(text.as_str())
                .kind(schema::TASK)
                .limit(FULL_SCAN_PAGE)
        };
        let mut query = tasks();
        let mut met = std::collections::HashSet::new();
        let mut ids = Vec::new();
        loop {
            let page = db.items().search(&query).map_err(|e| failed(&e))?;
            for id in page::task_ids(&page.entries) {
                if met.insert(id.clone()) {
                    ids.push(id);
                }
            }
            match page.next {
                Some(next) => query = tasks().after(next),
                None => return Ok(ids),
            }
        }
    }

    fn task_clashes(&self) -> Result<Vec<atm_common::clash::FieldClash>> {
        let db = self.data()?;
        let tasks = || ClashQuery::new().kind(schema::TASK).limit(FULL_SCAN_PAGE);
        let mut query = tasks();
        let mut clashes = Vec::new();
        loop {
            let page = db.clashes().list(&query).map_err(|e| failed(&e))?;
            let items: Vec<sidedb::ItemId> = page.entries.iter().map(|c| c.item).collect();
            let ids = lazy::task_ids_of(db, &items)?;
            for c in &page.entries {
                if let Some(id) = ids.get(&c.item) {
                    clashes.push(clash::field_clash(c, id.clone()));
                }
            }
            match page.next {
                Some(next) => query = tasks().after(next),
                None => return Ok(clashes),
            }
        }
    }

    fn revisions(
        &self,
        id: &atm_common::TaskId,
        limit: std::num::NonZeroU32,
    ) -> Result<atm_common::revision_history::TaskRevisions> {
        let db = self.data()?;
        let item =
            lazy::stored_id_of(db, id)?.ok_or_else(|| Error::NotFound(format!("no task {id}")))?;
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

    fn settle_clash(
        &mut self,
        id: &atm_common::clash::ClashId,
        value: Option<&atm_common::clash::ClashValue>,
    ) -> Result<()> {
        let clash: sidedb::ClashId = id
            .as_str()
            .parse()
            .map_err(|_| Error::Invalid(format!("{} names no clash", id.as_str())))?;
        let db = self.data()?;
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
        self.forget_reads();
        settled
    }

    fn counts(&self) -> Result<BTreeMap<atm_common::SprintId, KindCounts>> {
        let db = self.data()?;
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
}

fn last_synced(db: &impl Database) -> Option<i64> {
    db.status().ok()?.status.last_success
}

fn settle_keys(db: &impl Database) -> Result<()> {
    let _t = phase("sidedb sync: keys given alike renumbered");
    let mut snapshot = ItemSnapshot::default();
    snapshot.refresh(db)?;
    for collection in Collection::ALL {
        let before = snapshot.part(collection).record.clone();
        let Some((settled, _)) = renumber::renumbered(&before) else {
            continue;
        };
        let mut changes = crate::ChangeSet::default();
        for after in settled.tasks() {
            if let Some(held) = after.id().and_then(|id| before.task(id)) {
                changes.update(held.clone(), after.clone());
            }
        }
        changes.change_settings(
            before.with_tasks(Vec::new()),
            settled.with_tasks(Vec::new()),
        );
        in_one_batch(db, |db| updates::write(db, &changes))?;
    }
    Ok(())
}

impl<R: Repository<Database: Send + 'static>> Store for SidedbStore<R> {
    fn vocabulary(&self) -> Result<&Vocabulary> {
        if let Some(Ok(snapshot)) = self.loaded.get() {
            return Ok(&snapshot.tasks.vocabulary);
        }
        self.vocabulary
            .get_or_init(|| Vocabulary::of_record(&self.settings_record()?))
            .as_ref()
            .map_err(Clone::clone)
    }

    fn task_dao(&self) -> Result<impl crate::interface::Dao<Task, Id = atm_common::TaskId> + '_> {
        Ok(task_dao::SidedbTaskDao::new(self.data()?))
    }

    fn project_dao(
        &self,
    ) -> Result<impl crate::interface::Dao<atm_common::Project, Id = atm_common::ProjectUid> + '_>
    {
        Ok(project_dao::SidedbProjectDao::new(self.data()?))
    }

    fn sprint_dao(
        &self,
    ) -> Result<impl crate::interface::Dao<atm_common::Sprint, Id = atm_common::SprintId> + '_>
    {
        Ok(entry_dao::SidedbEntryDao::new(self.data()?))
    }

    fn release_dao(
        &self,
    ) -> Result<impl crate::interface::Dao<atm_common::Release, Id = atm_common::ReleaseId> + '_>
    {
        Ok(entry_dao::SidedbEntryDao::new(self.data()?))
    }

    fn get_task(&self, id: &atm_common::TaskId) -> Result<Option<Task>> {
        let query = Query::kind(schema::TASK).eq("id", id.as_str());
        let stored = lazy::stored_tasks(self.data()?, &query)?;
        Ok(stored.first().and_then(lazy::task_from_stored))
    }

    fn archive_support(&self) -> crate::ArchiveSupport {
        crate::ArchiveSupport::NotNeeded(NO_ARCHIVE)
    }

    fn status_ids(&self) -> crate::StatusIdSupport {
        crate::StatusIdSupport::Fixed(
            "on sidedb a status's ID is fixed once made: each task holds it (give every status its ID, and change its label to rename it)",
        )
    }

    fn config_problems(&self) -> Vec<String> {
        self.config_problems.clone()
    }

    fn sync(&self) -> Result<atm_common::sync_status::SyncOutcome> {
        let Some(db) = self.db() else {
            return Ok(atm_common::sync_status::SyncOutcome::NothingToSync(
                "the store holds no data yet",
            ));
        };
        db.sync_with(&sidedb::SyncOptions::new().now())
            .map_err(|e| failed(&e))?;
        settle_keys(db)?;
        Ok(atm_common::sync_status::SyncOutcome::Synced)
    }

    fn get_archived_task(&self, _id: &atm_common::TaskId) -> Result<Option<&Task>> {
        Ok(None)
    }

    fn list_archived(&self) -> Result<Vec<&Task>> {
        Ok(Vec::new())
    }

    fn working_copy(&self) -> Option<&std::path::Path> {
        self.root.as_deref()
    }

    fn project_record(&self) -> Result<ProjectRecord> {
        lazy::project_record(self.data()?)
    }

    fn stored_size(&self) -> StoredSize {
        StoredSize::default()
    }

    fn write_changes(
        &mut self,
        changes: &mut dyn FnMut() -> Result<crate::ChangeSet>,
    ) -> Result<()> {
        let dir = self.root.as_ref().map(|root| root.join(TASK_DIR));
        let _lock = match dir {
            Some(dir) if dir.is_dir() => Some(lock::lock(&dir, None)?),
            _ => None,
        };
        let written = {
            let db = self.data()?;
            let synced_before = last_synced(db);
            in_one_batch(db, |db| {
                let set = {
                    let _t = phase("sidedb changes: the rule's change set");
                    changes()?
                };
                if set.touches_archive() {
                    return Err(Error::failed(NO_ARCHIVE));
                }
                updates::write(db, &set)
            })
            .and_then(|()| {
                if last_synced(db) == synced_before {
                    return Ok(());
                }
                settle_keys(db)
            })
        };
        self.forget_reads();
        written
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
        let back_to = match self.db.take().flatten() {
            Some(lent) => lent.returned_to(),
            None => self.key(),
        };
        self.db = OnceCell::from(Some(LentDatabase::new(db, back_to)));
        self.forget_reads();
        Ok(())
    }

    fn branch(&self) -> Option<atm_common::BranchName> {
        self.root
            .as_deref()
            .and_then(crate::git::checked_out_branch)
    }

    fn task_branches(&self) -> crate::TaskBranchSupport {
        crate::TaskBranchSupport::Supported
    }

    fn ready_tasks(&self) -> Option<Result<Vec<atm_common::TaskId>>> {
        Some(self.ready_ids())
    }

    fn search(&self, text: &SearchText) -> Result<Vec<atm_common::TaskId>> {
        self.searched_ids(text)
    }

    fn task_page(
        &self,
        query: &crate::page_query::TaskPageQuery,
    ) -> Option<Result<crate::page_query::TaskIdPage>> {
        let db = self.db()?;
        let vocabulary = self.settings_record().and_then(|record| {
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

    fn settings_record(&self) -> Result<ProjectRecord> {
        let db = self.data()?;
        let cursor = db.cursor().ok();
        if let (Some(cursor), Some(kept)) = (cursor, &*self.settings.borrow())
            && kept.cursor == cursor
        {
            return Ok(kept.settings.clone());
        }
        let settings = lazy::settings_record(db)?;
        if let Some(cursor) = cursor {
            *self.settings.borrow_mut() = Some(SettingsAtCursor {
                cursor,
                settings: settings.clone(),
            });
        }
        Ok(settings)
    }

    fn read_tasks(&self, ids: &[atm_common::TaskId]) -> Result<Vec<Task>> {
        let Some(Ok(snapshot)) = self.loaded.get() else {
            return lazy::read_tasks(self.data()?, ids);
        };
        let ids: std::collections::HashSet<&atm_common::TaskId> = ids.iter().collect();
        Ok(snapshot
            .record
            .tasks()
            .iter()
            .filter(|t| t.id().is_some_and(|id| ids.contains(id)))
            .cloned()
            .collect())
    }

    fn tasks_naming(&self, ids: &[atm_common::TaskId]) -> Result<Vec<Task>> {
        lazy::tasks_naming(self.data()?, ids)
    }

    fn tasks_numbered(&self, number: u64) -> Result<Vec<Task>> {
        lazy::tasks_numbered(self.data()?, number)
    }

    fn highest_numbered(&self) -> Result<Vec<Task>> {
        lazy::highest_numbered(self.data()?)
    }

    fn tasks_holding(&self, value: &crate::HeldValue) -> Result<Vec<Task>> {
        lazy::tasks_holding(self.data()?, value)
    }

    fn write_as(&mut self, author: &atm_common::Actor) {
        let author = Author::new(author.to_string());
        self.author = Some(author.clone());
        if let Some(lent) = self.db.take().flatten() {
            self.db = OnceCell::from(Some(lent.writing_as(author)));
        }
    }

    fn sprint_counts(&self) -> Option<Result<BTreeMap<atm_common::SprintId, KindCounts>>> {
        Some(self.counts())
    }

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

    fn clashes(&self) -> Result<Vec<atm_common::clash::FieldClash>> {
        self.task_clashes()
    }

    fn doctor(&self) -> StorageReport {
        match self.data() {
            Ok(db) => doctor::report(db),
            Err(e) => StorageReport {
                errors: vec![e.to_string()],
                ..StorageReport::default()
            },
        }
    }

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

    fn stamp(&self) -> StoreStamp {
        StoreStamp {
            tasks: self
                .latest_cursor()
                .map(|c| Revision::of_text(&c.to_string())),
            ..StoreStamp::default()
        }
    }

    fn cursor(&self) -> Result<atm_common::ChangeCursor> {
        changes::cursor_of(self.data()?)
    }

    fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        let Some(db) = self.repo.database(self.database.as_str()).ok() else {
            return Err(self.no_data());
        };
        feed::subscribe(db, self.latest_cursor(), on_change, "atm-sidedb-feed")
    }

    fn copy_tasks(&self, _folder: &str) -> Vec<Task> {
        use crate::interface::Dao;
        let Ok(dao) = self.task_dao() else {
            return Vec::new();
        };
        let every = crate::record_query::Query::new();
        let mut tasks = Vec::new();
        let mut after = None;
        while let Ok(page) = dao.list(&every, after.as_ref()) {
            tasks.extend(page.entries);
            match page.next {
                Some(next) => after = Some(next),
                None => break,
            }
        }
        tasks
    }

    fn copy_store(&self, folder: &str) -> Result<crate::task_store::TaskStore> {
        Err(Error::failed(format!(
            "{folder}: a project whose tasks are in sidedb has one task list for every working copy"
        )))
    }
}

#[cfg(test)]
mod tests;
