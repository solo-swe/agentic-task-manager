mod archive_dao;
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
pub mod stamp;
mod sync_failure;
mod task_dao;
mod updates;

use atm_fs::sidedb::lines::{ImportLine, ItemOp, LineTarget, import};
use atm_fs::sidedb::scalar::field_scalar;
use atm_fs::sidedb::{DatabaseName, SyncInterval, feed};

use std::cell::OnceCell;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

use atm_common::project_config::{STORE_DATABASE_KEY, STORE_SYNC_INTERVAL_KEY};
use atm_common::sync_status::{SyncOutcome, SyncStatus, SyncTime, SyncUrgency, WriteQueue};
use atm_common::{
    ClockedRecord, Collection, Error, ProjectConfig, ProjectRecord, Result, TASK_DIR, Task,
    Vocabulary,
};
use sidedb::{
    Author, ClashQuery, Cursor, Database, GitRepository, HistoryQuery, Repository,
    RepositoryOptions, Scalar,
};

use atm_common::timings::phase;

const LINES_PER_IMPORT: usize = 1_000;

fn write_lines(db: &Database, lines: &[ImportLine]) -> Result<Vec<sidedb::ItemId>> {
    let mut ids = Vec::with_capacity(lines.len());
    for batch in lines.chunks(LINES_PER_IMPORT) {
        ids.extend(import(db, batch).map_err(|e| failed(&e))?);
    }
    Ok(ids)
}

fn write_links<S: std::hash::BuildHasher>(
    db: &Database,
    later: &[(record::ItemName, &'static str, record::ItemName)],
    names: &std::collections::HashMap<record::ItemName, sidedb::ItemId, S>,
) -> Result<()> {
    if later.is_empty() {
        return Ok(());
    }
    let sources = record::link_sources(later, names);
    let versions = db
        .items()
        .show(&sources)
        .map_err(|e| failed(&e))?
        .map(|item| {
            let item = item.map_err(|e| failed(&e))?;
            Ok((item.id(), item.version().clone()))
        })
        .collect::<Result<std::collections::HashMap<_, _>>>()?;
    write_lines(db, &record::link_lines(later, names, &versions))?;
    Ok(())
}

use crate::collection_parts::{inbox_part, tasks_part};
use crate::folder::check_task_folder;
use crate::interface::{StorageReport, Store, StoredSize};
use crate::subscription::{OnChange, Subscription};
use record::{ProjectItems, RecordContext};

/// The database a project's items are kept in when its configuration names none (ADR-017 §2).
pub const DEFAULT_DATABASE: &str = "atm";

const FULL_SCAN_PAGE: u32 = 10_000;

const NO_ARCHIVE: &str = "a project whose tasks are on sidedb needs no archive: finished tasks stay where they are, \
    and its lists come from sidedb's index";

fn failed(e: &sidedb::Error) -> Error {
    match e {
        sidedb::Error::Conflict { clashes, .. } => {
            let fields: Vec<&str> = clashes.iter().map(|clash| clash.field.as_str()).collect();
            Error::Conflict(format!(
                "{} changed since it was read, to another value than this change gives it: read it again \
                 and redo the change",
                fields.join(", ")
            ))
        }
        sidedb::Error::UnknownVersion { .. } => Error::Conflict(
            "what this change read isn't a version the store gave: read it again and redo the change".into(),
        ),
        _ => Error::failed(format!("the sidedb store: {e}")),
    }
}

fn nothing_to_take_in(e: &sidedb::Error) -> bool {
    matches!(
        e,
        sidedb::Error::NoRemote { .. } | sidedb::Error::DatabaseNotShared(_)
    )
}

fn in_one_batch<T>(db: &Database, work: impl FnOnce(&Database) -> Result<T>) -> Result<T> {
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

/// The store's database as opening it found it: open; not there yet; not in the clone, with why it couldn't be taken
/// in from the remote; or there and not to be used, with why.
enum StoreDatabase {
    Open(Box<Database>),
    Absent,
    Unreached(String),
    Unusable(String),
}

/// A project's task data of one collection (ADR-019) as items of one database in a sidedb repository (a clone's, or one
/// in memory for tests): both collections in the one database, as links don't cross databases.
pub struct SidedbStore<R: Repository> {
    repo: R,
    database: DatabaseName,
    root: Option<PathBuf>,
    author: Option<Author>,
    interval: Option<SyncInterval>,
    config_problems: Vec<String>,
    db: OnceCell<StoreDatabase>,
}

impl<R: Repository> std::fmt::Debug for SidedbStore<R> {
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
        std::sync::Arc::new(
            |config: &ProjectConfig, author: Option<&atm_common::Actor>| {
                Ok(crate::task_store::TaskStore::Sidedb(Box::new(
                    SidedbStore::open(config)?.written_by(author),
                )))
            },
        ),
    );
}

impl<R: Repository> SidedbStore<R> {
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
        }
    }

    /// The same, recording `author` on each change it writes (none: no author).
    #[must_use]
    pub fn written_by(mut self, author: Option<&atm_common::Actor>) -> Self {
        self.author = author.map(|author| Author::new(author.to_string()));
        if let (Some(author), Some(StoreDatabase::Open(db))) = (&self.author, self.db.take()) {
            self.db = OnceCell::from(StoreDatabase::Open(Box::new(
                (*db).with_author(author.clone()),
            )));
        }
        self
    }

    /// The same, its replica syncing every `interval` (sidedb's own schedule with none).
    #[must_use]
    pub fn syncing_every(mut self, interval: Option<SyncInterval>) -> Self {
        self.interval = interval;
        self
    }

    fn open_database(&self) -> StoreDatabase {
        let name = self.database.as_str();
        let taken = if self.root.is_some() && !feed::keeps(&self.repo, name).unwrap_or(false) {
            feed::take_in(&self.repo, name).or_else(|e| {
                if nothing_to_take_in(&e) {
                    Ok(())
                } else {
                    Err(e)
                }
            })
        } else {
            Ok(())
        };
        let first_sync_failed = "isn't in this clone yet, and its first sync from the remote failed";
        let opened = {
            let _t = phase("sidedb open: the database");
            feed::manual(&self.repo, name)
        };
        let db = match opened {
            Ok(db) => db,
            Err(sidedb::Error::DatabaseNotFound(_)) => {
                return match taken {
                    Ok(()) => StoreDatabase::Absent,
                    Err(e) => StoreDatabase::Unreached(self.reason(first_sync_failed, &e)),
                };
            }
            Err(e @ sidedb::Error::Transport(_)) => {
                return StoreDatabase::Unreached(
                    self.reason("isn't in this clone, and its remote can't be reached", &e),
                );
            }
            Err(e) => return StoreDatabase::Unusable(self.reason("can't be opened", &e)),
        };
        if let Err(e) = taken {
            return StoreDatabase::Unreached(self.reason(first_sync_failed, &e));
        }
        {
            let _t = phase("sidedb open: the schema upgraded");
            if let Err(e) = schema::upgrade(&db) {
                return StoreDatabase::Unusable(
                    self.reason("can't take this atm's schema, so it isn't read", &e),
                );
            }
        }
        let _t = phase("sidedb open: the schedule attached");
        SyncInterval::schedule(self.interval, &db);
        StoreDatabase::Open(Box::new(match &self.author {
            Some(author) => db.with_author(author.clone()),
            None => db,
        }))
    }

    fn reason(&self, why: &str, e: &dyn std::fmt::Display) -> String {
        format!(
            "the task data (sidedb database {}) {why}: {e}",
            self.database.as_str()
        )
    }

    fn opened(&self) -> &StoreDatabase {
        self.db.get_or_init(|| self.open_database())
    }

    fn db(&self) -> Result<Option<&Database>> {
        match self.opened() {
            StoreDatabase::Open(db) => Ok(Some(&**db)),
            StoreDatabase::Absent => Ok(None),
            StoreDatabase::Unreached(why) | StoreDatabase::Unusable(why) => {
                Err(Error::failed(why.clone()))
            }
        }
    }

    fn data(&self) -> Result<&Database> {
        self.db()?.ok_or_else(|| self.no_data())
    }

    fn no_data(&self) -> Error {
        Error::failed(format!(
            "no task data: the sidedb store has no database {:?} yet (atm db init creates it)",
            self.database.as_str()
        ))
    }

    pub(crate) fn batch<T>(&self, work: impl FnOnce() -> Result<T>) -> Result<T> {
        in_one_batch(self.data()?, |_| work())
    }

    fn latest_cursor(&self) -> Result<Cursor> {
        self.data()?.cursor().map_err(|e| failed(&e))
    }

    fn write_first(db: &Database, record: &ProjectRecord) -> Result<()> {
        let nothing = CollectionItems::default();
        let tasks = tasks_part(record);
        if tasks != nothing.record {
            Self::write_part(db, &nothing, &tasks)?;
        }
        let inbox = inbox_part(record, &nothing.record);
        if inbox != nothing.record {
            Self::write_part(db, &nothing, &inbox)?;
        }
        Ok(())
    }

    fn write_part(db: &Database, nothing: &CollectionItems, record: &ProjectRecord) -> Result<()> {
        let vocabulary = Vocabulary::of_record(record)?;
        let after = RecordContext {
            record,
            vocabulary: &vocabulary,
        };
        let plan = {
            let _t = phase("sidedb write: planned");
            nothing
                .items
                .plan(nothing.context(), after, &nothing.items.names())?
        };
        let ids = {
            let _t = phase("sidedb write: imported");
            write_lines(db, &plan.lines)?
        };
        let mut names = nothing.items.names();
        for (line, name) in &plan.created {
            if let Some(id) = ids.get(*line) {
                names.insert(name.clone(), *id);
            }
        }
        let _t = phase("sidedb write: links imported");
        write_links(db, &plan.later_links, &names)
    }

    fn task_clashes(&self) -> Result<Vec<atm_common::clash::FieldClash>> {
        let db = self.data()?;
        let listed: Vec<sidedb::Clash> = every_task_clash(db)?
            .into_iter()
            .filter(|c| !stamp::is_bookkeeping(&c.field))
            .collect();
        let items: Vec<sidedb::ItemId> = listed.iter().map(|c| c.item).collect();
        let ids = lazy::task_ids_of(db, &items)?;
        Ok(listed
            .iter()
            .filter_map(|c| Some(clash::field_clash(c, ids.get(&c.item)?.clone())))
            .collect())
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
}

impl<R: Repository> crate::Replica for SidedbStore<R> {
    fn sync(&self, urgency: SyncUrgency) -> Result<SyncOutcome> {
        let db = match urgency {
            SyncUrgency::Now => self.db()?,
            SyncUrgency::WhenDue => match self.db.get() {
                Some(StoreDatabase::Open(db)) => Some(&**db),
                Some(StoreDatabase::Unreached(why) | StoreDatabase::Unusable(why)) => {
                    return Err(Error::failed(why.clone()));
                }
                Some(StoreDatabase::Absent) | None => None,
            },
        };
        let Some(db) = db else {
            return Ok(SyncOutcome::NothingToSync(match urgency {
                SyncUrgency::Now => "the store holds no data yet",
                SyncUrgency::WhenDue => "nothing was read or written",
            }));
        };
        let synced = match urgency {
            SyncUrgency::Now => db.sync_with(&sidedb::SyncOptions::new().now()),
            SyncUrgency::WhenDue => db.sync(),
        }
        .map_err(|e| {
            Error::failed(sync_failure::said(
                sync_failure::of_error(&e),
                format!("the sidedb store: {e}"),
            ))
        })?;
        if synced.is_none() && urgency == SyncUrgency::WhenDue {
            return Ok(SyncOutcome::NothingToSync("no sync is due"));
        }
        let pulled = synced.map(|report| report.pulled).unwrap_or_default();
        repair_from_stamps(db, &pulled)?;
        settle_keys(db)?;
        Ok(SyncOutcome::Synced)
    }

    fn sync_status(&self) -> Result<SyncStatus> {
        let Some(db) = self.db()? else {
            return Ok(SyncStatus::of(None, None, WriteQueue::Empty));
        };
        let shown = db.status().map_err(|e| failed(&e))?;
        let status = shown.status;
        Ok(SyncStatus::of(
            status.last_success.map(SyncTime::from_unix_millis),
            status.last_failure.map(|f| {
                (
                    SyncTime::from_unix_millis(f.time),
                    f.message,
                    sync_failure::kind_of(f.kind),
                )
            }),
            if status.pending_writes {
                WriteQueue::Waiting
            } else {
                WriteQueue::Empty
            },
        ))
    }

    fn clashes(&self) -> Result<Vec<atm_common::clash::FieldClash>> {
        self.task_clashes()
    }

    fn settle(
        &self,
        id: &atm_common::clash::ClashId,
        value: Option<&atm_common::clash::ClashValue>,
    ) -> Result<()> {
        let clash: sidedb::ClashId = id
            .as_str()
            .parse()
            .map_err(|_| Error::Invalid(format!("{} names no clash", id.as_str())))?;
        self.data()?
            .clashes()
            .settle(&clash, value.map(clash::scalar_of))
            .map_err(|e| match e {
                sidedb::Error::ClashChanged(_) => Error::Conflict(format!(
                    "the clash {} changed or was settled since: look at it again",
                    id.as_str()
                )),
                e => failed(&e),
            })
    }
}

fn numbers_shared(db: &Database, collection: Collection) -> Result<Vec<u64>> {
    let counted = db
        .items()
        .count_by(&sidedb::CountQuery::new(
            page::of_collection(collection),
            schema::NUMBER,
        ))
        .map_err(|e| failed(&e))?;
    Ok(counted
        .entries
        .iter()
        .filter(|c| c.count > 1)
        .filter_map(|c| match c.value {
            Some(Scalar::Int(n)) => u64::try_from(n).ok(),
            _ => None,
        })
        .collect())
}

fn sharing_numbers(db: &Database, collection: Collection, numbers: &[u64]) -> Result<Vec<Task>> {
    let mut sharing = Vec::new();
    for number in numbers {
        let mut holders: Vec<Task> = lazy::tasks_numbered(db, *number)?
            .into_iter()
            .filter(|t| t.collection() == collection)
            .collect();
        if holders.len() > 1 {
            holders.sort_by(|a, b| (a.created_at(), a.id()).cmp(&(b.created_at(), b.id())));
            sharing.extend(holders);
        }
    }
    Ok(sharing)
}

fn settled_after_changes(db: &Database, changed: &[sidedb::ItemId]) {
    if let Err(e) = repair_from_stamps(db, changed) {
        eprintln!("atm: the tasks synced couldn't be made to agree with their stamps: {e}");
    }
    if let Err(e) = settle_keys(db) {
        eprintln!("atm: the keys two clones gave alike couldn't be settled: {e}");
    }
}

fn every_task_clash(db: &Database) -> Result<Vec<sidedb::Clash>> {
    let tasks = || ClashQuery::new().kind(schema::TASK).limit(FULL_SCAN_PAGE);
    let mut query = tasks();
    let mut clashes = Vec::new();
    loop {
        let page = db.clashes().list(&query).map_err(|e| failed(&e))?;
        clashes.extend(page.entries);
        match page.next {
            Some(next) => query = tasks().after(next),
            None => return Ok(clashes),
        }
    }
}

fn repair_from_stamps(db: &Database, pulled: &[sidedb::ItemId]) -> Result<()> {
    let _t = phase("sidedb sync: fields repaired from their stamps");
    let clashes = every_task_clash(db)?;
    let mut clashing: HashMap<sidedb::ItemId, BTreeSet<String>> = HashMap::new();
    for clash in &clashes {
        let sides = clash.sides.iter().map(|side| side.value.as_ref());
        let settled = if stamp::is_bookkeeping(&clash.field) {
            stamp::latest_stamp(sides)
        } else if clash.field == schema::DELETED {
            stamp::latest_deletion(sides)
        } else {
            clashing
                .entry(clash.item)
                .or_default()
                .insert(clash.field.clone());
            continue;
        };
        if let Some(latest) = settled {
            match db.clashes().settle(&clash.id, Some(latest)) {
                Ok(()) | Err(sidedb::Error::ClashChanged(_)) => {}
                Err(e) => return Err(failed(&e)),
            }
        }
    }
    let mut items: Vec<sidedb::ItemId> = pulled
        .iter()
        .copied()
        .chain(clashes.iter().map(|clash| clash.item))
        .collect();
    items.sort_unstable();
    items.dedup();
    let none = BTreeSet::new();
    for batch in items.chunks(lazy::IDS_PER_QUERY) {
        let shown = db.items().show(batch).map_err(|e| failed(&e))?;
        for item in shown.filter_map(std::result::Result::ok) {
            if item.kind().as_str() != schema::TASK || item.is_deleted() {
                continue;
            }
            let fields = item
                .fields()
                .map(|(name, value)| (name.to_owned(), field_scalar(value)))
                .collect();
            let mut ops = stamp::repair_ops(&fields, clashing.get(&item.id()).unwrap_or(&none));
            if lazy::task_from_stored(&item)
                .is_some_and(|t| t.deleted().is_some() && !t.is_deleted())
            {
                ops.push(ItemOp::Unset {
                    field: schema::DELETED.into(),
                });
            }
            if ops.is_empty() {
                continue;
            }
            let line = ImportLine {
                target: LineTarget::Update(item.id(), item.version().clone()),
                ops,
            };
            match import(db, &[line]) {
                Ok(_)
                | Err(sidedb::Error::Conflict { .. } | sidedb::Error::UnknownVersion { .. }) => {}
                Err(e) => return Err(failed(&e)),
            }
        }
    }
    Ok(())
}

fn settle_keys(db: &Database) -> Result<()> {
    let _t = phase("sidedb sync: keys given alike renumbered");
    for collection in Collection::ALL {
        let numbers = numbers_shared(db, collection)?;
        let mut held = sharing_numbers(db, collection, &numbers)?;
        if held.is_empty() {
            continue;
        }
        for highest in lazy::highest_numbered(db)? {
            if highest.collection() == collection && !held.iter().any(|t| t.id() == highest.id()) {
                held.push(highest);
            }
        }
        let (items, tasks_settings) = lazy::settings_items(db, collection)?;
        let before =
            lazy::settings_of(&items, &tasks_settings, collection, items.record()).with_tasks(held);
        let Some((settled, _)) = renumber::renumbered(&before) else {
            continue;
        };
        let mut changes = crate::ChangeSet::default();
        for after in settled.tasks() {
            if let Some(held) = after.id().and_then(|id| before.task(id)) {
                changes.update(held.clone(), after.clone());
            }
        }
        changes.change_settings(&before, &settled);
        in_one_batch(db, |db| updates::write(db, &changes))?;
    }
    Ok(())
}

impl<R: Repository> Store for SidedbStore<R> {
    fn refresh(&mut self) -> Result<()> {
        match &self.root {
            Some(root) => check_task_folder(root, &root.join(TASK_DIR)),
            None => Ok(()),
        }
    }

    fn capabilities(&self) -> crate::StoreCapabilities {
        crate::StoreCapabilities {
            task_branches: crate::TaskBranchSupport::Supported,
            archive: crate::ArchiveSupport::NotNeeded(NO_ARCHIVE),
            status_ids: crate::StatusIdSupport::Fixed(
                "on sidedb a status's ID is fixed once made: each task holds it (give every status its ID, and change its label to rename it)",
            ),
        }
    }

    fn task_dao(&self) -> Result<impl crate::interface::Dao<Task, Id = atm_common::TaskId> + '_> {
        Ok(task_dao::SidedbTaskDao::new(self.data()?))
    }

    fn archive_dao(
        &self,
    ) -> Result<impl crate::interface::Dao<Task, Id = atm_common::TaskId> + '_> {
        Ok(archive_dao::SidedbArchiveDao::new(self.cursor()?))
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

    fn replica(&self) -> crate::ReplicaSupport<'_> {
        crate::ReplicaSupport::Kept(self)
    }

    fn stored_size(&self) -> StoredSize {
        StoredSize::default()
    }

    fn exists(&self) -> bool {
        matches!(
            self.opened(),
            StoreDatabase::Open(_) | StoreDatabase::Unusable(_)
        )
    }

    fn create(&mut self, record: &ProjectRecord) -> Result<()> {
        match self.opened() {
            StoreDatabase::Open(_) => {
                return Err(Error::failed(format!(
                    "the sidedb store has a database {:?} already",
                    self.database.as_str()
                )));
            }
            StoreDatabase::Unusable(why) => return Err(Error::failed(why.clone())),
            StoreDatabase::Absent | StoreDatabase::Unreached(_) => {}
        }
        drop(
            self.repo
                .create_with(self.database.as_str())
                .schema(&schema::schema())
                .build()
                .map_err(|e| failed(&e))?,
        );
        let db = feed::manual(&self.repo, self.database.as_str()).map_err(|e| failed(&e))?;
        schema::upgrade(&db)?;
        let db = match &self.author {
            Some(author) => db.with_author(author.clone()),
            None => db,
        };
        Self::write_first(&db, record)?;
        self.db = OnceCell::from(StoreDatabase::Open(Box::new(db)));
        Ok(())
    }

    fn doctor(&self) -> StorageReport {
        match self.data() {
            Ok(_) => StorageReport {
                config: self.config_problems.clone(),
                ..doctor::report(&self.repo, self.database.as_str())
            },
            Err(e) => StorageReport {
                errors: vec![e.to_string()],
                config: self.config_problems.clone(),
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

    fn problems(&self) -> Result<crate::interface::Problems> {
        use atm_common::PathText as _;
        let left = self
            .root
            .as_ref()
            .map(|root| root.join(TASK_DIR).join(atm_common::TASKS_FILE))
            .filter(|file| file.is_file());
        Ok(crate::interface::Problems {
            file: Vec::new(),
            left_over: left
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

    fn cursor(&self) -> Result<atm_common::ChangeCursor> {
        changes::cursor_of(self.data()?)
    }

    fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        let name = self.database.as_str();
        let start = Some(self.latest_cursor()?);
        let db = feed::manual(&self.repo, name).map_err(|e| failed(&e))?;
        let syncer = feed::syncer(
            &self.repo,
            self.root.as_deref(),
            name,
            start,
            "atm-sidedb-sync",
            settled_after_changes,
        )?;
        feed::subscribe(db, syncer, start, on_change, "atm-sidedb-feed")
    }
}

#[cfg(test)]
impl<R: Repository> crate::test_support::ChangeSetStore for SidedbStore<R> {
    fn write_changes(
        &mut self,
        changes: &mut dyn FnMut() -> Result<crate::ChangeSet>,
    ) -> Result<()> {
        in_one_batch(self.data()?, |db| {
            let set = changes()?;
            if set.touches_archive() {
                return Err(Error::failed(NO_ARCHIVE));
            }
            updates::write(db, &set)
        })
    }

    fn archive_record(&self) -> Result<ProjectRecord> {
        Ok(ProjectRecord::new())
    }
}

#[cfg(test)]
mod tests;

#[cfg(all(test, unix))]
mod integration_tests;
