//! The review store on sidedb (ATM-1084): a project's reviews as items of a database of their own (`atm-reviews`,
//! [`super::schema`]), in the clone's sidedb repository, synced on sidedb's own schedule. Every review is in one place,
//! the same in every working copy and branch: no folder, no archive, nothing an older atm wrote.
//!
//! The items are read once from the change feed, and again only from where it was left (its cursor), which is also the
//! store's revision and what its subscription follows (atm-fs's [`feed`]). A write reads the review's items again,
//! changes the review as the memory store does ([`ReviewRecord`]), and writes the items that changed in one import, by
//! atm's actor ([`SidedbReviewStore::write_as`]), under the store's lock: one writer at a time on this machine; replicas
//! apart are settled as the items are read ([`super::items`]).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, Once, OnceLock};

use atm_common::project_config::{REVIEWS_DATABASE_KEY, REVIEWS_SYNC_INTERVAL_KEY};
use atm_common::review::ChainId;
use atm_common::subscription::{OnChange, Subscription};
use atm_common::{Actor, Clock, Error, ProjectConfig, Result, Revision, TASK_DIR, TaskHandle};
use atm_fs::sidedb::lines::{ImportLine, LineTarget, field_ops, import};
use atm_fs::sidedb::scalar::field_scalar;
use atm_fs::sidedb::{DatabaseName, SyncInterval, feed};
use sidedb::{
    Author, ChangesQuery, Cursor, Database, GitRepository, ItemId, LoroSqliteDatabase, Repository,
    RepositoryOptions, Scalar, SyncOptions, Update,
};

use super::items::{HeldReview, ReviewItem, RewriteFields, SettledReview, new_review_lines};
use super::schema::{DEFAULT_DATABASE, REWRITE, is_text, schema};
use crate::code_review::{
    Anchor, ChainPlace, CodeReview, CommentContent, CommitId, LiveReview, ReviewData, ReviewModel,
    Rewrite, RoundContent,
};
use crate::folder::format::ReviewRecord;
use crate::folder::reviews_folder;
use crate::model::{CommentId, ReviewId, ReviewRef};
use crate::store::{
    ChainRevision, ReviewConversion, ReviewFilter, ReviewReach, ReviewRevision, ReviewStore,
    RewriteRecording, RoundRevision, UnreadableReview, find_review, newest_first,
    number_references,
};

/// sidedb's error as atm's.
fn failed(e: &sidedb::Error) -> Error {
    Error::failed(format!("the reviews on sidedb: {e}"))
}

/// Every item as the store last read them from the change feed: those atm reads, by kind, those it can't, and where
/// the feed was left.
#[derive(Debug, Default)]
struct ItemSnapshot {
    items: BTreeMap<ItemId, ReviewItem>,
    /// The items atm can't read, with their kind
    unreadable: BTreeMap<ItemId, String>,
    cursor: Option<Cursor>,
}

impl ItemSnapshot {
    /// Read what the feed has after the cursor into the items.
    fn refresh(&mut self, db: &LoroSqliteDatabase) -> Result<()> {
        let query = match self.cursor {
            Some(cursor) => ChangesQuery::new().since(cursor),
            None => ChangesQuery::new(),
        };
        for update in db.changes(&query).map_err(|e| failed(&e))? {
            let update = update.map_err(|e| failed(&e))?;
            self.cursor = Some(update.cursor());
            match update {
                Update::Item { item, .. } => {
                    let id = item.id();
                    self.items.remove(&id);
                    self.unreadable.remove(&id);
                    if item.is_deleted() {
                        continue;
                    }
                    let kind = item.kind().as_str().to_owned();
                    let fields: BTreeMap<String, Scalar> = item
                        .fields()
                        .map(|(name, value)| (name.to_owned(), field_scalar(value)))
                        .collect();
                    match ReviewItem::decode(&kind, &fields) {
                        Some(decoded) => {
                            self.items.insert(id, decoded);
                        }
                        None => {
                            self.unreadable.insert(id, kind);
                        }
                    }
                }
                Update::Removed { id, .. } => {
                    self.items.remove(&id);
                    self.unreadable.remove(&id);
                }
                Update::Reset { .. } => {
                    self.items.clear();
                    self.unreadable.clear();
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Each review with its parts' items, as held.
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
                ReviewItem::Review(review) => Some(HeldReview {
                    item: *id,
                    review: review.clone(),
                    parts: parts.get(&review.id).cloned().unwrap_or_default(),
                }),
                _ => None,
            })
            .collect()
    }

    /// The highest number a review has.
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

    /// Every review read, under its reference, each with which item holds its parts, and those that can't be read.
    fn reviews(&self) -> (Vec<(HeldReview, SettledReview)>, Vec<UnreadableReview>) {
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

/// A project's reviews as items of one database in a sidedb repository (a clone's, or one in memory for tests).
pub struct SidedbReviewStore<R: Repository<Database = LoroSqliteDatabase>> {
    repo: R,
    database: DatabaseName,
    /// The folder whose lock its writers take, one at a time on this machine: none for a store in memory
    lock_dir: Option<PathBuf>,
    clock: Arc<dyn Clock>,
    /// Who its writes are by, once atm's actor is known: the repository's own author until then
    author: Option<Author>,
    /// The replica's schedule the project's configuration sets: sidedb's own when none
    interval: Option<SyncInterval>,
    /// The database's handle once it exists, writing as `author`
    db: OnceLock<LoroSqliteDatabase>,
    /// The repository synced once, before the database is first opened: a clone's first look takes in what the others
    /// wrote since, a database another clone made too
    first_sync: Once,
    snapshot: Mutex<ItemSnapshot>,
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
        let repo = GitRepository::open(&RepositoryOptions::new(&root)).map_err(|e| failed(&e))?;
        let database = DatabaseName::or(config.get(REVIEWS_DATABASE_KEY), DEFAULT_DATABASE);
        Ok(Self::of(repo, database, Some(lock_dir), clock)
            .syncing_every(SyncInterval::of(config, REVIEWS_SYNC_INTERVAL_KEY)))
    }
}

impl<R: Repository<Database = LoroSqliteDatabase>> std::fmt::Debug for SidedbReviewStore<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SidedbReviewStore")
            .field("database", &self.database)
            .finish_non_exhaustive()
    }
}

impl<R: Repository<Database = LoroSqliteDatabase>> SidedbReviewStore<R> {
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
            database,
            lock_dir,
            clock,
            author: None,
            interval: None,
            db: OnceLock::new(),
            first_sync: Once::new(),
            snapshot: Mutex::new(ItemSnapshot::default()),
        }
    }

    /// The same, its replica syncing every `interval` (sidedb's own schedule with none).
    #[must_use]
    pub fn syncing_every(mut self, interval: Option<SyncInterval>) -> Self {
        self.interval = interval;
        self
    }

    /// Each change sidedb records is by `author`, by name: the handle is opened again as that author.
    pub fn write_as(&mut self, author: &Actor) {
        self.author = Some(Author::new(author.to_string()));
        self.db = OnceLock::new();
    }

    /// `db` held as the store's handle, writing as its author, its replica on the configured schedule.
    fn hold(&self, db: LoroSqliteDatabase) -> &LoroSqliteDatabase {
        SyncInterval::schedule(self.interval, &db);
        self.db.get_or_init(|| match &self.author {
            Some(author) => db.with_author(author.clone()),
            None => db,
        })
    }

    /// The database, once it exists, the repository synced first: a database its remote shares that this clone doesn't
    /// keep yet is taken in only by the repository's sync (its own handle's pulls nothing), and read before that it
    /// would be empty, with no schema to write by.
    fn db(&self) -> Option<&LoroSqliteDatabase> {
        if let Some(db) = self.db.get() {
            return Some(db);
        }
        self.first_sync.call_once(|| {
            // Each database is synced as its report is read. One that fails (offline, no remote) is read as this
            // clone keeps it
            if let Ok(reports) = self.repo.sync_with(&SyncOptions::new().now()) {
                reports.for_each(drop);
            }
        });
        let db = self.repo.database(self.database.as_str()).ok()?;
        Some(self.hold(db))
    }

    /// The database, created with the reviews' schema when it doesn't exist yet: a project's reviews have none
    /// until they are first written or followed. A new one is synced at once: sidedb shares its name with the remote
    /// as it creates it, and a clone that took it in before its schema could write nothing to it.
    fn database(&self) -> Result<&LoroSqliteDatabase> {
        if let Some(db) = self.db() {
            return Ok(db);
        }
        let created = self
            .repo
            .create_with(self.database.as_str())
            .schema(&schema())
            .build()
            .map_err(|e| failed(&e))?;
        let db = self.hold(created);
        // Offline, or no remote: its next sync shares the schema
        let _ = db.sync_with(&SyncOptions::new().now());
        Ok(db)
    }

    /// The items, read up to the feed's latest change, given to `read`: none without a database.
    fn read<T>(&self, read: impl FnOnce(&ItemSnapshot) -> T) -> Result<T> {
        let mut snapshot = self
            .snapshot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(db) = self.db() {
            snapshot.refresh(db)?;
        }
        Ok(read(&snapshot))
    }

    /// Write `lines` as one import, under the store's lock taken by the caller.
    fn write(&self, lines: &[ImportLine]) -> Result<Vec<ItemId>> {
        import(self.database()?, lines).map_err(|e| failed(&e))
    }

    /// The store's lock, while it writes: none for a store with no folder to lock.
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

    /// The review of ID `id`, as read now.
    fn by_id(&self, id: &ReviewId) -> Result<ReviewModel> {
        self.review(&ReviewRef(id.0.clone()))
    }

    /// Keep a new review, as `record` holds it; the review as kept.
    fn keep(&mut self, record: &ReviewRecord) -> Result<ReviewModel> {
        let _lock = self.lock()?;
        self.write(&new_review_lines(&record.review)?)?;
        self.by_id(&record.review.identity().id)
    }

    /// The number a new review gets: one past the highest.
    fn next_number(&self) -> Result<u32> {
        self.read(|snapshot| snapshot.highest_number() + 1)
    }

    /// Apply `edit` to review `id` (given the time it is stamped with), mark it updated, and write what changed; a
    /// refused edit writes nothing. What `edit` gave, and the review as kept.
    fn edit<T>(
        &mut self,
        id: &ReviewId,
        edit: impl FnOnce(&mut ReviewRecord, atm_common::Instant) -> Result<T>,
    ) -> Result<(T, ReviewModel)> {
        let _lock = self.lock()?;
        let stamp = self.clock.now();
        let (held, settled) = self
            .read(|snapshot| {
                snapshot
                    .reviews()
                    .0
                    .into_iter()
                    .find(|(held, _)| &held.review.id == id)
            })?
            .ok_or_else(|| Error::NotFound(format!("no review {}", id.0)))?;
        let mut record = ReviewRecord {
            review: settled.review.clone(),
            unread: Vec::new(),
        };
        let out = edit(&mut record, stamp)?;
        record.data_mut().updated = stamp;
        self.write(&held.plan(&settled, &record.review)?)?;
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

impl<R: Repository<Database = LoroSqliteDatabase>> ReviewStore for SidedbReviewStore<R> {
    fn list(&self, filter: &ReviewFilter) -> Result<Vec<ReviewModel>> {
        let (read, _) = self.read(ItemSnapshot::reviews)?;
        Ok(newest_first(
            filter,
            read.into_iter().map(|(_, s)| s.review),
        ))
    }

    fn review(&self, reference: &ReviewRef) -> Result<ReviewModel> {
        let (read, unreadable) = self.read(ItemSnapshot::reviews)?;
        find_review(reference, read.iter().map(|(_, s)| &s.review), &unreadable).cloned()
    }

    fn create_code(&mut self, review: CodeReview, first: RoundContent) -> Result<ReviewModel> {
        let record = ReviewRecord::opened(review, first, self.next_number()?, self.clock.now())?;
        self.keep(&record)
    }

    fn create_live(&mut self, review: LiveReview) -> Result<ReviewModel> {
        let record = ReviewRecord::opened_live(review, self.next_number()?, self.clock.now())?;
        self.keep(&record)
    }

    /// As given: a new review's items, or, for one held by its ID, the writes that make its items say `review`. A new
    /// one with replies is kept without them first: a reply names its chain's item, which keeping it makes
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

    /// A sync now of the reviews' database, when there is one
    fn sync(&self) -> Result<()> {
        let Some(db) = self.db() else {
            return Ok(());
        };
        db.sync_with(&SyncOptions::new().now())
            .map(|_| ())
            .map_err(|e| failed(&e))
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

    /// The change feed followed on a handle of its own, on a thread of its own, from its latest change on: of the
    /// database, created to be followed when it doesn't exist yet.
    fn subscribe(&self, on_change: OnChange) -> Result<Subscription> {
        self.database()?;
        let db = self
            .repo
            .database(self.database.as_str())
            .map_err(|e| failed(&e))?;
        let start = self.read(|snapshot| snapshot.cursor)?;
        feed::subscribe(db, start, on_change, "atm-reviews-feed")
    }

    /// A line for each item it can't read, and each review whose items don't make one.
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

    /// The change feed's cursor after its latest change; none without a database.
    fn revision(&self) -> Revision {
        let latest = self
            .db()
            .and_then(|db| feed::latest(db, self.read(|snapshot| snapshot.cursor).ok()?));
        latest.map_or_else(
            || Revision::counted(0),
            |c| Revision::of_text(&c.to_string()),
        )
    }

    /// Nothing an older atm wrote is in a database of reviews.
    fn convert_older(&mut self, _: &atm_vcs::Vcs) -> Result<Vec<ReviewConversion>> {
        Ok(Vec::new())
    }

    /// The same in every copy, once synced.
    fn reach(&self) -> ReviewReach {
        ReviewReach::EveryCopy
    }
}

#[cfg(test)]
mod integration_tests;
#[cfg(test)]
mod tests;
