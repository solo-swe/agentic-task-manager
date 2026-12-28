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
mod sync_failure;
mod task_dao;
mod updates;

use atm_fs::sidedb::lines::{ImportLine, import};
use atm_fs::sidedb::{DatabaseName, SyncInterval, feed, scalar};

use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::path::PathBuf;

use atm_common::project_config::{STORE_DATABASE_KEY, STORE_SYNC_INTERVAL_KEY};
use atm_common::search::SearchText;
use atm_common::sync_status::{SyncOutcome, SyncStatus, SyncTime, SyncUrgency, WriteQueue};
use atm_common::{
    Collection, Error, Kind, KindCounts, ProjectConfig, ProjectRecord, Result, Revision, TASK_DIR,
    Task, Vocabulary,
};
use sidedb::{
    Author, ClashQuery, Cursor, Database, GitRepository, HistoryQuery, Query, Repository,
    RepositoryOptions, Scalar, SearchQuery,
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
use crate::jsongit::lock;
use crate::stamp::StoreStamp;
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

/// A project's task data of one collection (ADR-019) as items of one database in a sidedb repository (a clone's, or one
/// in memory for tests): both collections in the one database, as links don't cross databases.
pub struct SidedbStore<R: Repository> {
    repo: R,
    database: DatabaseName,
    root: Option<PathBuf>,
    author: Option<Author>,
    interval: Option<SyncInterval>,
    config_problems: Vec<String>,
    db: OnceCell<Option<Database>>,
    settings: std::cell::RefCell<Option<SettingsAtCursor>>,
    vocabulary: OnceCell<Result<Vocabulary>>,
}

struct SettingsAtCursor {
    cursor: Cursor,
    settings: ProjectRecord,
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
        std::sync::Arc::new(|config: &ProjectConfig| {
            Ok(crate::task_store::TaskStore::Sidedb(Box::new(
                SidedbStore::open(config)?,
            )))
        }),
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

    fn open_database(&self) -> Option<Database> {
        if let Some(root) = &self.root {
            feed::take_in(&self.repo, root, self.database.as_str());
        }
        let db = {
            let _t = phase("sidedb open: the database");
            feed::manual(&self.repo, self.database.as_str()).ok()?
        };
        {
            let _t = phase("sidedb open: the schema upgraded");
            let _ = schema::upgrade(&db);
        }
        let _t = phase("sidedb open: the schedule attached");
        SyncInterval::schedule(self.interval, &db);
        Some(db)
    }

    fn db(&self) -> Option<&Database> {
        self.db
            .get_or_init(|| {
                let db = self.open_database()?;
                Some(match &self.author {
                    Some(author) => db.with_author(author.clone()),
                    None => db,
                })
            })
            .as_ref()
    }

    fn data(&self) -> Result<&Database> {
        self.db().ok_or_else(|| self.no_data())
    }

    fn no_data(&self) -> Error {
        Error::failed(format!(
            "no task data: the sidedb store has no database {:?} yet (atm db init creates it)",
            self.database.as_str()
        ))
    }

    fn settings(&self) -> Result<ProjectRecord> {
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

    fn latest_cursor(&self) -> Option<Cursor> {
        self.db()?.cursor().ok()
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

fn settle_keys_followed(db: &Database) {
    let _ = settle_keys(db);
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
    fn check_folder(&self) -> Result<()> {
        match &self.root {
            Some(root) => check_task_folder(root, &root.join(TASK_DIR)),
            None => Ok(()),
        }
    }

    fn forget_reads(&mut self) {
        self.vocabulary = OnceCell::new();
    }

    fn vocabulary(&self) -> Result<&Vocabulary> {
        self.vocabulary
            .get_or_init(|| Vocabulary::of_record(&self.settings()?))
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

    fn sync(&self, urgency: SyncUrgency) -> Result<SyncOutcome> {
        let db = match urgency {
            SyncUrgency::Now => self.db(),
            SyncUrgency::WhenDue => self.db.get().and_then(Option::as_ref),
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
        settle_keys(db)?;
        Ok(SyncOutcome::Synced)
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
        let written = in_one_batch(self.data()?, |db| {
            let set = {
                let _t = phase("sidedb changes: the rule's change set");
                changes()?
            };
            if set.touches_archive() {
                return Err(Error::failed(NO_ARCHIVE));
            }
            updates::write(db, &set)
        });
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
        drop(
            self.repo
                .create_with(self.database.as_str())
                .schema(&schema::schema())
                .build()
                .map_err(|e| failed(&e))?,
        );
        let db = feed::manual(&self.repo, self.database.as_str()).map_err(|e| failed(&e))?;
        schema::upgrade(&db).map_err(|e| failed(&e))?;
        let db = match &self.author {
            Some(author) => db.with_author(author.clone()),
            None => db,
        };
        Self::write_first(&db, record)?;
        self.db = OnceCell::from(Some(db));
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
        let vocabulary = self.settings().and_then(|record| {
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

    fn read_tasks(&self, ids: &[atm_common::TaskId]) -> Result<Vec<Task>> {
        lazy::read_tasks(self.data()?, ids)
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
        if let Some(db) = self.db.take().flatten() {
            self.db = OnceCell::from(Some(db.with_author(author)));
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
            )
        }))
    }

    fn clashes(&self) -> Result<Vec<atm_common::clash::FieldClash>> {
        self.task_clashes()
    }

    fn doctor(&self) -> StorageReport {
        match self.data() {
            Ok(_) => doctor::report(&self.repo, self.database.as_str()),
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
        let name = self.database.as_str();
        let Ok(db) = feed::manual(&self.repo, name) else {
            return Err(self.no_data());
        };
        let start = self.latest_cursor();
        let syncer = feed::syncer(
            &self.repo,
            self.root.as_deref(),
            name,
            start,
            "atm-sidedb-sync",
            settle_keys_followed,
        )?;
        feed::subscribe(db, syncer, start, on_change, "atm-sidedb-feed")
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

#[cfg(all(test, unix))]
mod integration_tests;
