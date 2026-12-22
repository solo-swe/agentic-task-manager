//! The sidedb store (ADR-017, ATM-1081): a project's tasks as sidedb items, in a database of the clone
//! (`store = sidedb`, `store.database`), synced through a ref of its own (`refs/sidedb/db/<name>`), never in the working
//! tree. One status per task, the same in every working copy and branch.
//!
//! The rules read the record they always have: the store assembles it from the items ([`record::assemble`]) and writes
//! a changed one back as the item writes it needs ([`record::plan`]), in one import. The items are read once from the
//! change feed, and again only from where it was left (its cursor), which is also the store's revision and what its
//! subscription follows. Its schema is built from atm's JSON Schemas ([`schema`]).
//!
//! Until each has its task: no archive (ATM-1083), the inbox kept in its files beside (ATM-1164), the merge's resolve
//! rules (ATM-1082), writes made as the clone's git user, not atm's actor (A7).

pub mod convert;
pub mod record;
pub mod schema;

use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::sync::mpsc::{TryRecvError, channel};
use std::time::Duration;

use atm_common::inbox::Inbox;
use atm_common::{Error, Kind, KindCounts, ProjectRecord, Result, Revision, Task, Vocabulary};
use serde_json::{Value, json};
use sidedb::{
    ChangesQuery, Cursor, Database, GitRepository, Items, LoroSqliteDatabase, Query, Repository,
    RepositoryOptions, Scalar, Update,
};

use crate::interface::{Store, StoredSize};
use crate::jsongit::paths::Paths;
use crate::jsongit::{files, lock};
use crate::stamp::StoreStamp;
use crate::subscription::{OnChange, Subscription};
use crate::working::{ChangeData, WorkLocation};
use record::{StoredItem, StoredLink};

/// The database a project's items are kept in when its configuration names none (ADR-017 §2).
pub const DEFAULT_DATABASE: &str = "atm";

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

/// sidedb's error as atm's.
fn failed(e: &sidedb::Error) -> Error {
    Error::failed(format!("the sidedb store: {e}"))
}

/// The items as the store last read them from the change feed, the record they make, and where the feed was left.
#[derive(Debug)]
struct ItemSnapshot {
    items: BTreeMap<sidedb::ItemId, StoredItem>,
    cursor: Option<Cursor>,
    record: ProjectRecord,
    vocabulary: Vocabulary,
}

impl ItemSnapshot {
    fn empty() -> Self {
        Self {
            items: BTreeMap::new(),
            cursor: None,
            record: ProjectRecord::new(),
            vocabulary: Vocabulary::default(),
        }
    }

    /// Read what the feed has after the cursor into the items, and the record again if any changed.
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
                    if item.is_deleted() {
                        self.items.remove(&item.id());
                    } else {
                        self.items.insert(item.id(), stored(&item));
                    }
                }
                Update::Removed { id, .. } => {
                    changed = true;
                    self.items.remove(&id);
                }
                Update::Reset { .. } => {
                    changed = true;
                    self.items.clear();
                }
                _ => {}
            }
        }
        if changed {
            self.record = record::assemble(self.items.values())?;
            self.vocabulary = Vocabulary::of_record(&self.record)?;
        }
        Ok(())
    }
}

/// An item as the store keeps it read.
fn stored(item: &sidedb::Item) -> StoredItem {
    StoredItem {
        id: item.id(),
        kind: item.kind().as_str().to_string(),
        fields: item
            .fields()
            .map(|(name, value)| (name.to_string(), convert::field_json(value)))
            .collect(),
        links: item
            .links()
            .map(|(id, link)| StoredLink {
                id,
                rel: link.rel.clone(),
                target: link.target,
            })
            .collect(),
    }
}

/// The lines of one import.
fn import(db: &LoroSqliteDatabase, lines: &[Value]) -> Result<Vec<sidedb::ItemId>> {
    if lines.is_empty() {
        return Ok(Vec::new());
    }
    let text: String = lines.iter().map(|l| l.to_string() + "\n").collect();
    db.items()
        .import(&mut text.as_bytes())
        .map_err(|e| failed(&e))
}

/// A project's task data as items of one database in a sidedb repository (a clone's, or one in memory for tests).
pub struct SidedbStore<R: Repository<Database = LoroSqliteDatabase>> {
    repo: R,
    database: DatabaseName,
    /// The project's files (its root, its task folder): none for a store in memory
    paths: Option<Paths>,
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
    /// The sidedb store of the project at `paths`, in its clone's database `database`. Nothing is read until something
    /// is asked for.
    ///
    /// # Errors
    /// The clone's sidedb repository can't be opened.
    pub fn open(paths: Paths, database: DatabaseName) -> Result<Self> {
        let repo =
            GitRepository::open(&RepositoryOptions::new(&paths.root)).map_err(|e| failed(&e))?;
        Ok(Self::of(repo, database, Some(paths)))
    }
}

impl<R: Repository<Database = LoroSqliteDatabase>> SidedbStore<R> {
    /// The store of `database` in `repo`, for the project at `paths` (none: in no working copy).
    #[must_use]
    pub fn of(repo: R, database: DatabaseName, paths: Option<Paths>) -> Self {
        Self {
            repo,
            database,
            paths,
            db: OnceCell::new(),
            loaded: OnceCell::new(),
        }
    }

    /// The database, when it exists.
    fn db(&self) -> Option<&LoroSqliteDatabase> {
        self.db
            .get_or_init(|| self.repo.database(Some(self.database.as_str())).ok())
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
                let db = self.db().ok_or_else(|| self.no_data())?;
                let mut snapshot = ItemSnapshot::empty();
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

    /// Make the items hold `record`: one import of the writes it needs, then the links to the items it created.
    fn write(
        db: &LoroSqliteDatabase,
        snapshot: &ItemSnapshot,
        record: &ProjectRecord,
    ) -> Result<()> {
        let vocabulary = Vocabulary::of_record(record)?;
        let shapes = record::shapes(record, &vocabulary)?;
        let stored: Vec<&StoredItem> = snapshot.items.values().collect();
        let plan = record::plan(&stored, &shapes);
        if plan.is_empty() {
            return Ok(());
        }
        let ids = import(db, &plan.lines)?;
        let mut names = record::names(stored);
        for (line, name) in &plan.created {
            if let Some(id) = ids.get(*line) {
                names.insert(name.clone(), *id);
            }
        }
        import(db, &record::link_lines(&plan.later_links, &names))?;
        Ok(())
    }

    /// The tasks sidedb derives ready, by the IDs atm knows them by.
    fn ready_ids(&self) -> Result<Vec<atm_common::TaskId>> {
        let snapshot = self.read()?;
        let db = self.db().ok_or_else(|| self.no_data())?;
        let ids = db
            .items()
            .ids(&Query::kind(schema::TASK).eq("ready", true))
            .map_err(|e| failed(&e))?;
        Ok(ids
            .iter()
            .filter_map(|id| snapshot.items.get(id)?.fields.get("id")?.as_str())
            .filter_map(|id| atm_common::TaskId::parse(id).ok())
            .collect())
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
            let item = item.map_err(|e| failed(&e))?;
            let Some(id) = item
                .field("id")
                .and_then(|v| convert::field_json(v).as_str().map(String::from))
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
        let root = self.paths.as_ref().map(|p| p.root.clone());
        WorkLocation {
            worktree: root
                .as_ref()
                .and_then(|r| atm_common::WorktreePath::of(r).ok()),
            branch: root.as_deref().and_then(crate::git::checked_out_branch),
        }
    }

    fn apply(&mut self, change: &mut dyn FnMut(&mut ChangeData) -> Result<()>) -> Result<()> {
        // atm's read, change and write of the record, one at a time across processes, as the JSON store's
        let _lock = match &self.paths {
            Some(paths) if paths.dir.is_dir() => Some(lock::lock(&paths.dir, None)?),
            _ => None,
        };
        let mut snapshot = match self.loaded.take() {
            Some(Ok(snapshot)) => snapshot,
            _ => ItemSnapshot::empty(),
        };
        let db = self.db().ok_or_else(|| self.no_data())?;
        snapshot.refresh(db)?;
        let paths = self.paths.clone();
        let inbox_paths = paths.clone();
        let mut work = ChangeData::new(
            snapshot.record.clone(),
            self.here(),
            atm_common::ByteCount::default(),
            Box::new(|| Ok(json!({"meta": {}, "tasks": []}))),
        )
        .with_inbox(
            Box::new(move || {
                paths
                    .as_ref()
                    .map_or_else(|| Ok(Inbox::empty()), |p| files::stored_inbox(&p.inbox()))
            }),
            Box::new(move || {
                inbox_paths.as_ref().map_or_else(
                    || Ok(Inbox::empty()),
                    |p| files::stored_inbox(&p.inbox_archive()),
                )
            }),
        );
        change(&mut work)?;
        if work.changed_archive().is_some() {
            return Err(Error::failed(
                "a project whose tasks are in sidedb keeps no archive: its lists come from the items",
            ));
        }
        if work.record != snapshot.record {
            Self::write(db, &snapshot, &work.record)?;
        }
        if let Some(paths) = &self.paths {
            crate::jsongit::write_inbox(paths, &work)?;
        }
        snapshot.refresh(db)?;
        let _ = self.loaded.set(Ok(snapshot));
        work.take_deferred().map_or(Ok(()), Err)
    }
}

impl<R: Repository<Database = LoroSqliteDatabase>> Store for SidedbStore<R> {
    fn vocabulary(&self) -> Result<&Vocabulary> {
        Ok(&self.read()?.vocabulary)
    }

    fn list_tasks(&self) -> Result<Vec<&Task>> {
        Ok(self.read()?.record.tasks().iter().collect())
    }

    fn get_task(&self, id: &atm_common::TaskId) -> Result<Option<&Task>> {
        Ok(self.read()?.record.task(id))
    }

    /// None: a project on sidedb keeps no archive (ADR-017 §2).
    fn get_archived_task(&self, _id: &atm_common::TaskId) -> Result<Option<&Task>> {
        Ok(None)
    }

    fn list_archived(&self) -> Result<Vec<&Task>> {
        Ok(Vec::new())
    }

    fn working_copy(&self) -> Option<&std::path::Path> {
        self.paths.as_ref().map(|p| p.root.as_path())
    }

    fn record(&self) -> Result<&ProjectRecord> {
        Ok(&self.read()?.record)
    }

    /// Nothing measured: the database's size is sidedb's, and no archive hint applies.
    fn stored_size(&self) -> StoredSize {
        StoredSize::default()
    }

    fn inbox(&self, archived: bool) -> Result<Inbox> {
        match &self.paths {
            Some(paths) => files::stored_inbox(&if archived {
                paths.inbox_archive()
            } else {
                paths.inbox()
            }),
            None => Ok(Inbox::empty()),
        }
    }

    fn change(&mut self, change: &mut dyn FnMut(&mut ChangeData) -> Result<()>) -> Result<()> {
        self.apply(change)
    }

    fn exists(&self) -> bool {
        self.db().is_some()
    }

    fn create(&mut self, document: &Value) -> Result<()> {
        if self.exists() {
            return Err(Error::failed(format!(
                "the sidedb store has a database {:?} already",
                self.database.as_str()
            )));
        }
        let record: ProjectRecord = serde_json::from_value(document.clone())
            .map_err(|_| Error::failed("not task data (an object with a 'tasks' list)"))?;
        let db = self
            .repo
            .create(self.database.as_str(), Some(&schema::schema()))
            .map_err(|e| failed(&e))?;
        Self::write(&db, &ItemSnapshot::empty(), &record)?;
        self.db = OnceCell::from(Some(db));
        self.loaded = OnceCell::new();
        Ok(())
    }

    fn branch(&self) -> Option<atm_common::BranchName> {
        self.paths
            .as_ref()
            .and_then(|p| crate::git::checked_out_branch(&p.root))
    }

    /// Supported: a task's status is the same on every branch (ADR-017 §2).
    fn task_branches(&self) -> crate::TaskBranchSupport {
        crate::TaskBranchSupport::Supported
    }

    /// sidedb's query of its derived `ready`: no task loaded to answer it.
    fn ready_tasks(&self) -> Option<Result<Vec<atm_common::TaskId>>> {
        Some(self.ready_ids())
    }

    /// Each sprint item's aggregates, one by status kind, kept by sidedb as its tasks change.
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
