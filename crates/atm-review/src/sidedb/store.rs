use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use atm_common::project_config::{REVIEWS_DATABASE_KEY, REVIEWS_SYNC_INTERVAL_KEY};
use atm_common::review::ChainId;
use atm_common::subscription::{OnChange, Subscription};
use atm_common::sync_status::{SyncOutcome, SyncUrgency};
use atm_common::timings::phase;
use atm_common::{Actor, Clock, Error, ProjectConfig, Result, Revision, TASK_DIR, TaskHandle};
use atm_fs::sidedb::lines::{ImportLine, LineTarget, field_ops, import};
use atm_fs::sidedb::scalar::field_scalar;
use atm_fs::sidedb::{DatabaseName, SyncInterval, feed};
use sidedb::{
    Author, ChangesQuery, Cursor, Database, GitRepository, ItemId, ItemVersion, Query, Repository,
    RepositoryOptions, Scalar, SyncOptions, Update,
};

use super::items::{
    HeldReview, ReviewFields, ReviewItem, RewriteFields, SettledReview, new_review_lines,
};
use super::schema::{
    CHAIN, COMMENT, DEFAULT_DATABASE, OF_REVIEW, REVIEW, REWRITE, ROUND, is_text, schema,
};
use crate::code_review::{
    Anchor, ChainPlace, CodeReview, CommentContent, CommitId, LiveReview, ReviewData, ReviewModel,
    Rewrite, RoundContent, RoundNumber,
};
use crate::folder::format::ReviewRecord;
use crate::folder::reviews_folder;
use crate::model::{CommentId, ReviewId, ReviewRef};
use crate::store::{
    ChainRevision, ReviewConversion, ReviewFilter, ReviewOutline, ReviewReach, ReviewRevision,
    ReviewStatusReport, ReviewStore, RewriteRecording, RoundRevision, UnreadableReview,
    find_review, name_by_number, newest_first, number_references,
};

fn failed(e: &sidedb::Error) -> Error {
    Error::failed(format!("the reviews on sidedb: {e}"))
}

fn asked_for(filter: &ReviewFilter) -> Query {
    let mut asked = Query::kind(REVIEW);
    if !filter.statuses.is_empty() {
        let statuses = filter
            .statuses
            .iter()
            .map(|status| Scalar::from(status.name()));
        asked = asked.is_in("status", statuses);
    }
    if let Some(since) = filter.changed_since {
        asked = asked.last_updated_between(since.unix_millis(), i64::MAX);
    }
    asked
}

fn decoded(item: &sidedb::Item) -> Option<ReviewItem> {
    let fields: BTreeMap<String, Scalar> = item
        .fields()
        .map(|(name, value)| (name.to_owned(), field_scalar(value)))
        .collect();
    ReviewItem::decode(item.kind().as_str(), &fields)
}

fn items_where(db: &Database, query: &Query) -> Result<Vec<sidedb::Item>> {
    Ok(db.items().list(query).map_err(|e| failed(&e))?.entries)
}

fn field_of(items: &[sidedb::Item], field: &str) -> Vec<Scalar> {
    items
        .iter()
        .filter_map(|item| item.field(field))
        .map(field_scalar)
        .collect()
}

fn sharing_numbers(db: &Database, asked: &Query) -> Result<Option<Vec<sidedb::Item>>> {
    let numbers = field_of(&items_where(db, asked)?, "number");
    if numbers.is_empty() {
        return Ok(None);
    }
    items_where(db, &Query::kind(REVIEW).is_in("number", numbers)).map(Some)
}

fn number_in(reference: &ReviewRef) -> Option<u32> {
    let rest = reference.0.strip_prefix("CR-")?;
    rest.split('.').next()?.parse().ok()
}

#[derive(Debug, Default)]
struct ItemSnapshot {
    items: BTreeMap<ItemId, ReviewItem>,
    unreadable: BTreeMap<ItemId, String>,
    versions: BTreeMap<ItemId, ItemVersion>,
    cursor: Option<Cursor>,
}

impl ItemSnapshot {
    fn refresh(&mut self, db: &Database) -> Result<()> {
        let query = match self.cursor {
            Some(cursor) => ChangesQuery::new().since(cursor),
            None => ChangesQuery::new(),
        };
        for update in db.changes(&query).map_err(|e| failed(&e))? {
            let update = update.map_err(|e| failed(&e))?;
            self.cursor = Some(update.cursor());
            match update {
                Update::Item { item, .. } => self.put(&item),
                Update::Removed { id, .. } => {
                    self.items.remove(&id);
                    self.unreadable.remove(&id);
                    self.versions.remove(&id);
                }
                Update::Reset { .. } => {
                    self.items.clear();
                    self.unreadable.clear();
                    self.versions.clear();
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn put(&mut self, item: &sidedb::Item) {
        let id = item.id();
        self.items.remove(&id);
        self.unreadable.remove(&id);
        self.versions.remove(&id);
        if item.is_deleted() {
            return;
        }
        self.versions.insert(id, item.version().clone());
        match decoded(item) {
            Some(decoded) => {
                self.items.insert(id, decoded);
            }
            None => {
                self.unreadable.insert(id, item.kind().as_str().to_owned());
            }
        }
    }

    fn held(&self) -> Vec<HeldReview> {
        let mut parts: BTreeMap<&ReviewId, Vec<(ItemId, ReviewItem)>> = BTreeMap::new();
        for (id, item) in &self.items {
            if let (Some(review), false) = (item.review(), matches!(item, ReviewItem::Review(_))) {
                parts.entry(review).or_default().push((*id, item.clone()));
            }
        }
        self.items
            .iter()
            .filter_map(|(id, item)| match item {
                ReviewItem::Review(review) => {
                    let parts = parts.get(&review.id).cloned().unwrap_or_default();
                    let versions = std::iter::once(*id)
                        .chain(parts.iter().map(|(part, _)| *part))
                        .filter_map(|item| Some((item, self.versions.get(&item)?.clone())))
                        .collect();
                    Some(HeldReview {
                        item: *id,
                        review: review.clone(),
                        parts,
                        versions,
                    })
                }
                _ => None,
            })
            .collect()
    }

    fn outlines(&self, filter: &ReviewFilter) -> Vec<ReviewOutline> {
        let _outlining = phase("sidedb reviews: the outlines asked for");
        let mut rounds: BTreeMap<&ReviewId, BTreeMap<RoundNumber, atm_common::Instant>> =
            BTreeMap::new();
        let mut named: Vec<(&ReviewFields, ReviewRef)> = Vec::new();
        for item in self.items.values() {
            match item {
                ReviewItem::Review(review) => {
                    named.push((review, ReviewRef::numbered(review.number)));
                }
                ReviewItem::Round(round) => {
                    rounds
                        .entry(&round.review)
                        .or_default()
                        .insert(round.number, round.at);
                }
                _ => {}
            }
        }
        name_by_number(
            &mut named,
            |(review, _)| (review.number, review.created, review.id.clone()),
            |(_, reference), name| *reference = name,
        );
        named.retain(|(review, _)| {
            (filter.statuses.is_empty() || filter.statuses.contains(&review.status))
                && filter
                    .changed_since
                    .is_none_or(|since| review.updated >= since)
        });
        named.sort_by(|(a, _), (b, _)| (&b.created, &b.id).cmp(&(&a.created, &a.id)));
        named
            .into_iter()
            .map(|(review, reference)| ReviewOutline {
                rounds: rounds
                    .remove(&review.id)
                    .map(|at| at.into_values().collect())
                    .unwrap_or_default(),
                reference,
                title: review.title.clone(),
                status: review.status,
                created: review.created,
                updated: review.updated,
            })
            .collect()
    }

    fn highest_number(&self) -> u32 {
        self.items
            .values()
            .filter_map(|item| match item {
                ReviewItem::Review(review) => Some(review.number),
                _ => None,
            })
            .max()
            .unwrap_or(0)
    }

    fn reviews(&self) -> (Vec<(HeldReview, SettledReview)>, Vec<UnreadableReview>) {
        let _settling = phase("sidedb reviews: every review settled");
        let mut read = Vec::new();
        let mut unreadable = Vec::new();
        for held in self.held() {
            match held.settled() {
                Ok(settled) => read.push((held, settled)),
                Err(e) => unreadable.push(UnreadableReview {
                    name: held.item.to_string(),
                    reference: ReviewRef::numbered(held.review.number).0,
                    problem: e.to_string(),
                }),
            }
        }
        let mut models: Vec<&mut ReviewModel> =
            read.iter_mut().map(|(_, s)| &mut s.review).collect();
        number_references(&mut models);
        (read, unreadable)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct KeptDatabase {
    root: PathBuf,
    database: String,
}

static KNOWN_KEPT: std::sync::LazyLock<Mutex<std::collections::HashSet<KeptDatabase>>> =
    std::sync::LazyLock::new(Mutex::default);

static SNAPSHOTS: std::sync::LazyLock<Mutex<BTreeMap<KeptDatabase, Arc<Mutex<ItemSnapshot>>>>> =
    std::sync::LazyLock::new(Mutex::default);

impl KeptDatabase {
    fn snapshot(self) -> Arc<Mutex<ItemSnapshot>> {
        let mut kept = SNAPSHOTS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Arc::clone(kept.entry(self).or_default())
    }

    fn known(&self) -> bool {
        KNOWN_KEPT.lock().is_ok_and(|known| known.contains(self))
    }

    fn remember(self) {
        if let Ok(mut known) = KNOWN_KEPT.lock() {
            known.insert(self);
        }
    }
}

/// The reviews' database as opening it found it: open; not there yet; not in the clone, with why it couldn't be taken
/// in from the remote; or there and not to be used, with why.
enum ReviewDatabase<'a> {
    Open(&'a Database),
    Absent,
    Unreached(String),
    Unusable(String),
}

/// What the first sync of a clone lacking the reviews' database came to: taken in (or nothing to take), failed with
/// why, or the clone's databases not to be listed, with why.
enum FirstSync {
    Taken,
    Failed(String),
    Unusable(String),
}

/// A first sync the store tried: taken in, kept for good; or failed at a time, tried again once
/// [`FIRST_SYNC_RETRY`] has passed, as a remote out of reach may come back while a service runs.
enum FirstSyncTry {
    Taken,
    Failed { at: atm_common::Instant, why: String },
}

const FIRST_SYNC_RETRY: std::time::Duration = std::time::Duration::from_secs(30);

/// A project's reviews as items of one database in a sidedb repository (a clone's, or one in memory for tests).
pub struct SidedbReviewStore<R: Repository> {
    repo: R,
    root: Option<PathBuf>,
    database: DatabaseName,
    lock_dir: Option<PathBuf>,
    clock: Arc<dyn Clock>,
    author: Option<Author>,
    interval: Option<SyncInterval>,
    config_problems: Vec<String>,
    db: OnceLock<Database>,
    first_sync: Mutex<Option<FirstSyncTry>>,
    snapshot: Arc<Mutex<ItemSnapshot>>,
}

impl SidedbReviewStore<GitRepository> {
    /// The review store `config` names by this key (`reviews`).
    pub const KEY: &'static str = "sidedb";

    /// The reviews of the project `config` says, in its clone's database (`reviews.database`), its replica syncing on
    /// the interval it sets (`reviews.sync_interval`), stamped by `clock`, its writers locking the task folder's
    /// `reviews/`. Nothing is read until something is asked for.
    ///
    /// # Errors
    /// A configuration that says no root; a symlinked task folder or `reviews/` (I6); the clone's sidedb repository
    /// can't be opened.
    pub fn open(config: &ProjectConfig, clock: Arc<dyn Clock>) -> Result<Self> {
        let root = config.root().ok_or_else(|| {
            Error::Invalid("the configuration of a review store `sidedb` says no root".into())
        })?;
        let lock_dir = reviews_folder(&root.join(TASK_DIR))?;
        let opening = phase("sidedb reviews open: the repository");
        let repo = GitRepository::open(&RepositoryOptions::new(&root)).map_err(|e| failed(&e))?;
        drop(opening);
        let database = DatabaseName::or(config.get(REVIEWS_DATABASE_KEY), DEFAULT_DATABASE);
        let mut store = Self::of(repo, database, Some(lock_dir), clock)
            .syncing_every(SyncInterval::of(config, REVIEWS_SYNC_INTERVAL_KEY));
        store.config_problems = SyncInterval::problem(config, REVIEWS_SYNC_INTERVAL_KEY)
            .into_iter()
            .collect();
        store.snapshot = KeptDatabase {
            root: root.clone(),
            database: store.database.as_str().to_owned(),
        }
        .snapshot();
        store.root = Some(root);
        Ok(store)
    }
}

impl<R: Repository> std::fmt::Debug for SidedbReviewStore<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SidedbReviewStore")
            .field("database", &self.database)
            .finish_non_exhaustive()
    }
}

impl<R: Repository> SidedbReviewStore<R> {
    /// The reviews in `database` of `repo`, stamped by `clock`, its writers locking `lock_dir` (none: no lock). Nothing
    /// is read until something is asked for.
    #[must_use]
    pub fn of(
        repo: R,
        database: DatabaseName,
        lock_dir: Option<PathBuf>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            repo,
            root: None,
            database,
            lock_dir,
            clock,
            author: None,
            interval: None,
            config_problems: Vec::new(),
            db: OnceLock::new(),
            first_sync: Mutex::new(None),
            snapshot: Arc::default(),
        }
    }

    /// The same, its replica syncing every `interval` (sidedb's own schedule with none).
    #[must_use]
    pub fn syncing_every(mut self, interval: Option<SyncInterval>) -> Self {
        self.interval = interval;
        self
    }

    fn hold(&self, db: Database) -> &Database {
        let _scheduling = phase("sidedb reviews open: the schedule attached");
        SyncInterval::schedule(self.interval, &db);
        self.db.get_or_init(|| match &self.author {
            Some(author) => db.with_author(author.clone()),
            None => db,
        })
    }

    fn opened(&self) -> ReviewDatabase<'_> {
        if let Some(db) = self.db.get() {
            return ReviewDatabase::Open(db);
        }
        match self.first_sync() {
            FirstSync::Taken => {}
            FirstSync::Failed(why) => return ReviewDatabase::Unreached(why),
            FirstSync::Unusable(why) => return ReviewDatabase::Unusable(why),
        }
        let opening = phase("sidedb reviews open: the database");
        let opened = feed::manual(&self.repo, self.database.as_str());
        drop(opening);
        match opened {
            Ok(db) => ReviewDatabase::Open(self.hold(db)),
            Err(sidedb::Error::DatabaseNotFound(_)) => ReviewDatabase::Absent,
            Err(e @ sidedb::Error::Transport(_)) => {
                ReviewDatabase::Unreached(self.unknown("its remote can't be reached", &e))
            }
            Err(e) => ReviewDatabase::Unusable(self.reason("can't be opened", &e)),
        }
    }

    fn first_sync(&self) -> FirstSync {
        let Some(_) = self.root else {
            return FirstSync::Taken;
        };
        let mut tried = self
            .first_sync
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let now = self.clock.now();
        match &*tried {
            Some(FirstSyncTry::Taken) => return FirstSync::Taken,
            Some(FirstSyncTry::Failed { at, why })
                if now.duration_since(*at).is_none_or(|since| since < FIRST_SYNC_RETRY) =>
            {
                return FirstSync::Failed(why.clone());
            }
            _ => {}
        }
        match self.clone_keeps_this_database() {
            Err(e) => {
                FirstSync::Unusable(self.reason("can't be found among this clone's databases", &e))
            }
            Ok(true) => {
                *tried = Some(FirstSyncTry::Taken);
                FirstSync::Taken
            }
            Ok(false) => match feed::take_in(&self.repo, self.database.as_str()) {
                Ok(()) => {
                    *tried = Some(FirstSyncTry::Taken);
                    FirstSync::Taken
                }
                Err(e) => {
                    let why = self.unknown("their first sync from the remote failed", &e);
                    *tried = Some(FirstSyncTry::Failed { at: now, why: why.clone() });
                    FirstSync::Failed(why)
                }
            },
        }
    }

    fn reason(&self, why: &str, e: &sidedb::Error) -> String {
        format!(
            "the reviews (sidedb database {}) {why}: {e}",
            self.database.as_str()
        )
    }

    fn unknown(&self, cause: &str, e: &sidedb::Error) -> String {
        format!(
            "can't tell whether this project has reviews: they aren't in this clone (sidedb database {}), and {cause}: {e}",
            self.database.as_str()
        )
    }

    fn db(&self) -> Result<Option<&Database>> {
        match self.opened() {
            ReviewDatabase::Open(db) => Ok(Some(db)),
            ReviewDatabase::Absent | ReviewDatabase::Unreached(_) => Ok(None),
            ReviewDatabase::Unusable(why) => Err(Error::failed(why)),
        }
    }

    fn clone_keeps_this_database(&self) -> sidedb::Result<bool> {
        let known = self.root.as_ref().map(|root| KeptDatabase {
            root: root.clone(),
            database: self.database.as_str().to_owned(),
        });
        if known.as_ref().is_some_and(KeptDatabase::known) {
            return Ok(true);
        }
        let kept = feed::keeps(&self.repo, self.database.as_str())?;
        if kept && let Some(known) = known {
            known.remember();
        }
        Ok(kept)
    }

    fn database(&self) -> Result<&Database> {
        match self.opened() {
            ReviewDatabase::Open(db) => return Ok(db),
            ReviewDatabase::Unusable(why) => return Err(Error::failed(why)),
            ReviewDatabase::Absent | ReviewDatabase::Unreached(_) => {}
        }
        let created = self
            .repo
            .create_with(self.database.as_str())
            .schema(&schema())
            .build()
            .map_err(|e| failed(&e))?;
        let _ = created.sync_with(&SyncOptions::new().now());
        drop(created);
        let db = feed::manual(&self.repo, self.database.as_str()).map_err(|e| failed(&e))?;
        Ok(self.hold(db))
    }

    fn read<T>(&self, read: impl FnOnce(&ItemSnapshot) -> T) -> Result<T> {
        let mut snapshot = self
            .snapshot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(db) = self.db()? {
            let _reading = phase("sidedb reviews read: the feed's changes");
            snapshot.refresh(db)?;
        }
        Ok(read(&snapshot))
    }

    fn write(&self, lines: &[ImportLine]) -> Result<Vec<ItemId>> {
        import(self.database()?, lines).map_err(|e| failed(&e))
    }

    fn lock(&self) -> Result<Option<atm_fs::lock::Lock>> {
        self.lock_dir
            .as_deref()
            .map(|dir| {
                std::fs::create_dir_all(dir)
                    .map_err(|e| Error::failed(format!("{}: {e}", dir.display())))?;
                atm_fs::lock::lock(dir, None)
            })
            .transpose()
    }

    fn by_id(&self, id: &ReviewId) -> Result<ReviewModel> {
        self.review(&ReviewRef(id.0.clone()))
    }

    fn keep(&mut self, record: &ReviewRecord) -> Result<ReviewModel> {
        let _lock = self.lock()?;
        self.write(&new_review_lines(&record.review)?)?;
        self.by_id(&record.review.identity().id)
    }

    fn reviews_where(&self, asked: &Query) -> Result<ItemSnapshot> {
        let mut found = ItemSnapshot::default();
        let Some(db) = self.db()? else {
            return Ok(found);
        };
        let _reading = phase("sidedb reviews read: the reviews asked for");
        let Some(sharing_numbers) = sharing_numbers(db, asked)? else {
            return Ok(found);
        };
        let ids = field_of(&sharing_numbers, "id");
        for item in &sharing_numbers {
            found.put(item);
        }
        for kind in [ROUND, CHAIN, COMMENT] {
            for item in items_where(db, &Query::kind(kind).is_in(OF_REVIEW, ids.iter().cloned()))? {
                found.put(&item);
            }
        }
        Ok(found)
    }

    fn held_by_id(&self) -> Result<BTreeMap<ReviewId, (HeldReview, SettledReview)>> {
        self.read(|snapshot| {
            snapshot
                .reviews()
                .0
                .into_iter()
                .map(|(held, settled)| (held.review.id.clone(), (held, settled)))
                .collect()
        })
    }

    fn next_number(&self) -> Result<u32> {
        self.read(|snapshot| snapshot.highest_number() + 1)
    }

    fn edit<T>(
        &mut self,
        id: &ReviewId,
        edit: impl FnOnce(&mut ReviewRecord, atm_common::Instant) -> Result<T>,
    ) -> Result<(T, ReviewModel)> {
        let locking = phase("sidedb reviews write: the lock");
        let _lock = self.lock()?;
        drop(locking);
        let stamp = self.clock.now();
        let reading = phase("sidedb reviews write: the review read");
        let (held, settled) = self
            .read(|snapshot| {
                snapshot
                    .reviews()
                    .0
                    .into_iter()
                    .find(|(held, _)| &held.review.id == id)
            })?
            .ok_or_else(|| Error::NotFound(format!("no review {}", id.0)))?;
        drop(reading);
        let mut record = ReviewRecord {
            review: settled.review.clone(),
            unread: Vec::new(),
        };
        let out = edit(&mut record, stamp)?;
        record.data_mut().updated = stamp;
        let writing = phase("sidedb reviews write: written");
        self.write(&held.plan(&settled, &record.review)?)?;
        drop(writing);
        let _reading = phase("sidedb reviews write: read back");
        Ok((out, self.by_id(id)?))
    }

    fn edit_header(
        &mut self,
        id: &ReviewId,
        edit: impl FnOnce(&mut ReviewRecord) -> Result<()>,
    ) -> Result<ReviewRevision> {
        let ((), review) = self.edit(id, |record, _| edit(record))?;
        Ok(ReviewRevision::of(&review))
    }

    fn edit_chain(
        &mut self,
        id: &ReviewId,
        edit: impl FnOnce(&mut ReviewRecord, atm_common::Instant) -> Result<CommentId>,
    ) -> Result<ChainRevision> {
        let (comment, review) = self.edit(id, edit)?;
        ChainRevision::of(&review, comment)
    }
}

impl<R: Repository> ReviewStore for SidedbReviewStore<R> {
    fn write_as(&mut self, author: &Actor) {
        self.author = Some(Author::new(author.to_string()));
        self.db = OnceLock::new();
    }

    fn list(&self, filter: &ReviewFilter) -> Result<Vec<ReviewModel>> {
        let (read, _) = if filter.statuses.is_empty() && filter.changed_since.is_none() {
            self.read(ItemSnapshot::reviews)?
        } else {
            self.reviews_where(&asked_for(filter))?.reviews()
        };
        Ok(newest_first(
            filter,
            read.into_iter().map(|(_, s)| s.review),
        ))
    }

    fn outlines(&self, filter: &ReviewFilter) -> Result<Vec<ReviewOutline>> {
        if filter.task.is_some() {
            return Ok(self.list(filter)?.iter().map(ReviewOutline::of).collect());
        }
        self.read(|snapshot| snapshot.outlines(filter))
    }

    fn review(&self, reference: &ReviewRef) -> Result<ReviewModel> {
        let asked = match number_in(reference) {
            Some(number) => Query::kind(REVIEW).eq("number", i64::from(number)),
            None => Query::kind(REVIEW).eq("id", reference.0.as_str()),
        };
        let (read, unreadable) = self.reviews_where(&asked)?.reviews();
        find_review(reference, read.iter().map(|(_, s)| &s.review), &unreadable).cloned()
    }

    fn statuses(&self, ids: &[ReviewId]) -> Result<ReviewStatusReport> {
        if ids.is_empty() {
            return Ok(ReviewStatusReport::default());
        }
        let asked =
            Query::kind(REVIEW).is_in("id", ids.iter().map(|id| Scalar::from(id.0.as_str())));
        let (read, unreadable) = self.reviews_where(&asked)?.reviews();
        Ok(ReviewStatusReport {
            statuses: read
                .into_iter()
                .map(|(_, settled)| {
                    let review = settled.review;
                    (review.identity().id.clone(), review.data().status)
                })
                .collect(),
            unreadable: unreadable.into_iter().map(|u| u.reference).collect(),
        })
    }

    fn waiting_on(&self, me: &Actor) -> Result<Vec<crate::waiting::WaitingReview>> {
        use crate::model::Status;
        let in_play = [
            Status::Draft,
            Status::Waiting,
            Status::Live,
            Status::ChangesRequested,
            Status::Approved,
            Status::Closed,
        ]
        .into_iter()
        .filter(|status| status.in_play())
        .filter_map(|status| {
            serde_json::to_value(status)
                .ok()?
                .as_str()
                .map(Scalar::from)
        });
        let (read, _) = self
            .reviews_where(&Query::kind(REVIEW).is_in("status", in_play))?
            .reviews();
        Ok(crate::waiting::waiting_on(
            read.into_iter()
                .map(|(_, settled)| settled.review)
                .collect(),
            me,
        ))
    }

    fn create_code(&mut self, review: CodeReview, first: RoundContent) -> Result<ReviewModel> {
        let record = ReviewRecord::opened(review, first, self.next_number()?, self.clock.now())?;
        self.keep(&record)
    }

    fn create_live(&mut self, review: LiveReview) -> Result<ReviewModel> {
        let record = ReviewRecord::opened_live(review, self.next_number()?, self.clock.now())?;
        self.keep(&record)
    }

    fn import(&mut self, review: ReviewModel) -> Result<ReviewModel> {
        let id = review.identity().id.clone();
        let held = self.read(|snapshot| {
            snapshot
                .reviews()
                .0
                .into_iter()
                .find(|(held, _)| held.review.id == id)
        });
        if let Ok(Some((held, settled))) = held {
            let _lock = self.lock()?;
            self.write(&held.plan(&settled, &review)?)?;
            return self.by_id(&id);
        }
        let record = ReviewRecord {
            review,
            unread: Vec::new(),
        };
        let bare = ReviewRecord {
            review: record.without_replies(),
            unread: Vec::new(),
        };
        let kept = self.keep(&bare)?;
        if bare.review == record.review {
            return Ok(kept);
        }
        self.import(record.review)
    }

    fn import_all(&mut self, reviews: Vec<ReviewModel>) -> Result<usize> {
        let count = reviews.len();
        let _lock = self.lock()?;
        let held = self.held_by_id()?;
        let mut lines = Vec::new();
        let mut with_replies = Vec::new();
        for review in reviews {
            if let Some((held, settled)) = held.get(&review.identity().id) {
                lines.extend(held.plan(settled, &review)?);
                continue;
            }
            let record = ReviewRecord {
                review,
                unread: Vec::new(),
            };
            let bare = record.without_replies();
            lines.extend(new_review_lines(&bare)?);
            if bare != record.review {
                with_replies.push(record.review);
            }
        }
        let db = self.database()?;
        atm_fs::sidedb::lines::in_one_batch(db, failed, |db| {
            import(db, &lines).map_err(|e| failed(&e))?;
            if with_replies.is_empty() {
                return Ok(());
            }
            let held = self.held_by_id()?;
            let mut replies = Vec::new();
            for review in &with_replies {
                if let Some((held, settled)) = held.get(&review.identity().id) {
                    replies.extend(held.plan(settled, review)?);
                }
            }
            import(db, &replies).map_err(|e| failed(&e))?;
            Ok(())
        })?;
        Ok(count)
    }

    fn config_problems(&self) -> Vec<String> {
        self.config_problems.clone()
    }

    fn unreached(&self) -> Option<String> {
        match self.opened() {
            ReviewDatabase::Unreached(why) => Some(why),
            _ => None,
        }
    }

    fn health(&self) -> atm_common::StoreFindings {
        match self.opened() {
            ReviewDatabase::Open(_) => {}
            ReviewDatabase::Absent => return atm_common::StoreFindings::default(),
            ReviewDatabase::Unreached(why) => {
                return atm_common::StoreFindings {
                    warnings: vec![why],
                    ..atm_common::StoreFindings::default()
                };
            }
            ReviewDatabase::Unusable(why) => {
                return atm_common::StoreFindings {
                    errors: vec![why],
                    ..atm_common::StoreFindings::default()
                };
            }
        }
        atm_fs::sidedb::health::findings(
            &self.repo,
            &atm_fs::sidedb::health::CheckedDatabase {
                what: "the reviews",
                name: self.database.as_str(),
            },
        )
    }

    fn sync(&self, urgency: SyncUrgency) -> Result<SyncOutcome> {
        let db = match urgency {
            SyncUrgency::Now => self.db()?,
            SyncUrgency::WhenDue => self.db.get(),
        };
        let Some(db) = db else {
            return Ok(SyncOutcome::NothingToSync(match urgency {
                SyncUrgency::Now => "the review store holds no reviews yet",
                SyncUrgency::WhenDue => "nothing was read or written",
            }));
        };
        let synced = match urgency {
            SyncUrgency::Now => db.sync_with(&SyncOptions::new().now()),
            SyncUrgency::WhenDue => db.sync(),
        }
        .map_err(|e| failed(&e))?;
        Ok(match (synced, urgency) {
            (None, SyncUrgency::WhenDue) => SyncOutcome::NothingToSync("no sync is due"),
            _ => SyncOutcome::Synced,
        })
    }

    fn keep_synced(&self) -> Result<Option<Subscription>> {
        if self.db()?.is_none() {
            return Ok(None);
        }
        let start = self.read(|snapshot| snapshot.cursor)?;
        let syncer = feed::syncer(
            &self.repo,
            self.root.as_deref(),
            self.database.as_str(),
            start,
            "atm-reviews-sync",
            |_, _| {},
        )?;
        Ok(syncer.map(Subscription::new))
    }

    fn set_data(&mut self, id: &ReviewId, data: ReviewData) -> Result<ReviewRevision> {
        self.edit_header(id, |record| {
            record.set_data(data);
            Ok(())
        })
    }

    fn set_covers(&mut self, id: &ReviewId, covers: Vec<TaskHandle>) -> Result<ReviewRevision> {
        self.edit_header(id, |record| record.set_covers(covers))
    }

    fn set_baseline(&mut self, id: &ReviewId, baseline: CommitId) -> Result<ReviewRevision> {
        self.edit_header(id, |record| record.set_baseline(baseline))
    }

    fn add_round(&mut self, id: &ReviewId, round: RoundContent) -> Result<RoundRevision> {
        let (number, review) = self.edit(id, |record, at| record.add_round(round, at))?;
        let round = review
            .rounds()
            .iter()
            .find(|r| r.content.number == number)
            .cloned()
            .ok_or_else(|| Error::failed("the round wasn't kept"))?;
        Ok(RoundRevision {
            round,
            version: review.version(),
        })
    }

    fn add_chain(
        &mut self,
        id: &ReviewId,
        chain: ChainId,
        place: ChainPlace,
        first: CommentContent,
    ) -> Result<ChainRevision> {
        self.edit_chain(id, |record, at| record.add_chain(chain, place, first, at))
    }

    fn reply(
        &mut self,
        id: &ReviewId,
        chain: &ChainId,
        reply: CommentContent,
    ) -> Result<ChainRevision> {
        self.edit_chain(id, |record, at| record.reply(chain, reply, at))
    }

    fn edit_comment(&mut self, id: &ReviewId, content: CommentContent) -> Result<ChainRevision> {
        self.edit_chain(id, |record, _| record.edit(content))
    }

    fn remove_comment(&mut self, id: &ReviewId, comment: &CommentId) -> Result<ReviewRevision> {
        self.edit_header(id, |record| record.remove(comment))
    }

    fn resolve(
        &mut self,
        id: &ReviewId,
        chain: &ChainId,
        by: Option<Actor>,
    ) -> Result<ChainRevision> {
        self.edit_chain(id, |record, at| record.resolve(chain, by, at))
    }

    fn set_anchor(
        &mut self,
        id: &ReviewId,
        chain: &ChainId,
        anchor: Anchor,
    ) -> Result<ChainRevision> {
        self.edit_chain(id, |record, _| record.set_anchor(chain, anchor))
    }

    fn record_rewrite(&mut self, rewrite: &Rewrite) -> Result<RewriteRecording> {
        let _lock = self.lock()?;
        let id = rewrite.id();
        let recorded = self.read(|snapshot| {
            snapshot
                .items
                .values()
                .any(|item| matches!(item, ReviewItem::Rewrite(r) if r.id == id))
        })?;
        if recorded {
            return Ok(RewriteRecording::AlreadyRecorded);
        }
        let fields = ReviewItem::Rewrite(RewriteFields::of(rewrite)).fields()?;
        self.write(&[ImportLine {
            target: LineTarget::Create(REWRITE),
            ops: field_ops(&BTreeMap::new(), &fields, |field| is_text(REWRITE, field)),
        }])?;
        Ok(RewriteRecording::Recorded)
    }

    fn rewrites(&self) -> Result<Vec<Rewrite>> {
        let mut rewrites: Vec<Rewrite> = self.read(|snapshot| {
            snapshot
                .items
                .values()
                .filter_map(|item| match item {
                    ReviewItem::Rewrite(r) => Some(r.rewrite.clone()),
                    _ => None,
                })
                .collect()
        })?;
        rewrites.sort_by_key(Rewrite::id);
        Ok(rewrites)
    }

    fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        self.database()?;
        let name = self.database.as_str();
        let db = feed::manual(&self.repo, name).map_err(|e| failed(&e))?;
        let start = self.read(|snapshot| snapshot.cursor)?;
        let syncer = feed::syncer(
            &self.repo,
            self.root.as_deref(),
            name,
            start,
            "atm-reviews-sync",
            |_, _| {},
        )?;
        feed::subscribe(db, syncer, start, on_change, "atm-reviews-feed")
    }

    fn problems(&self) -> Result<Vec<String>> {
        let (unreadable_items, unreadable_reviews) =
            self.read(|snapshot| (snapshot.unreadable.clone(), snapshot.reviews().1))?;
        Ok(unreadable_items
            .iter()
            .map(|(id, kind)| format!("item {id} ({kind}): atm can't read it"))
            .chain(
                unreadable_reviews
                    .iter()
                    .map(|u| format!("{} (item {}): {}", u.reference, u.name, u.problem)),
            )
            .collect())
    }

    fn unreadable(&self) -> Result<Vec<UnreadableReview>> {
        Ok(self.read(ItemSnapshot::reviews)?.1)
    }

    fn revision(&self) -> Revision {
        self.db().ok().flatten().and_then(|db| db.cursor().ok()).map_or_else(
            || Revision::counted(0),
            |c| Revision::of_text(&c.to_string()),
        )
    }

    fn convert_older(&mut self, _: &atm_vcs::Vcs) -> Result<Vec<ReviewConversion>> {
        Ok(Vec::new())
    }

    fn reach(&self) -> ReviewReach {
        ReviewReach::EveryCopy
    }
}

#[cfg(test)]
mod integration_tests;
#[cfg(test)]
mod tests;
