use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, LazyLock, Mutex, PoisonError, Weak};
use std::time::Duration;

use atm_common::subscription::{OnChange, Subscription};
use atm_common::timings::phase;
use atm_common::{Error, Result};
use sidedb::{
    ChangesQuery, Cursor, Database, ItemId, Repository, SyncControl, SyncOptions, Update,
};

const FOLLOW_TIMEOUT: Duration = Duration::from_millis(250);

/// Database `name` of `repo` on a handle that never syncs on its own: what atm reads and writes with, so no call waits
/// for the remote. Its database is synced by its [`Syncer`] while something follows it, and when asked.
///
/// # Errors
/// The database can't be opened.
pub fn manual<R: Repository>(repo: &R, name: &str) -> sidedb::Result<Database> {
    repo.database_with(name).sync(SyncControl::Manual).build()
}

/// Whether the clone of `repo` keeps database `name`: one it has synced, or holds writes of its own waiting to be
/// sent. A database its remote shares opens all the same before its first sync, and a copy left by such an opening,
/// never synced and never written, is empty: it isn't kept, and its first sync takes it in.
///
/// # Errors
/// The clone's databases can't be listed.
pub fn keeps<R: Repository>(repo: &R, name: &str) -> sidedb::Result<bool> {
    let _listing = phase("sidedb open: the kept databases listed");
    for status in repo.status()? {
        let status = status?;
        if status.name == name {
            return Ok(status.status.last_success.is_some() || status.status.pending_writes);
        }
    }
    Ok(false)
}

/// The first sync of database `name`, which the clone of `repo` doesn't keep yet: that database alone taken in from the
/// remote on a handle of its own, before anything reads it, as no read syncs; a handle opened after it reads what came.
/// Nothing the clone holds of its other databases is sent. One the remote doesn't share, or a clone with no remote,
/// has nothing to take in: it is left to be made.
///
/// # Errors
/// The database can't be opened, or its sync failed.
pub fn take_in<R: Repository>(repo: &R, name: &str) -> sidedb::Result<()> {
    let _syncing = phase("sidedb open: the first sync");
    let taken = match manual(repo, name) {
        Ok(db) => db.sync_with(&SyncOptions::new().now()).map(drop),
        Err(e) => Err(e),
    };
    match taken {
        Err(
            sidedb::Error::DatabaseNotFound(_)
            | sidedb::Error::NoRemote { .. }
            | sidedb::Error::DatabaseNotShared(_),
        ) => Ok(()),
        other => other,
    }
}

/// The one handle of a database in this process that syncs on the database's schedule, on a thread of its own, while
/// a subscription holds it: the thread ends when the last one is dropped.
#[derive(Debug)]
pub struct Syncer {
    _stop: Sender<()>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct SyncedDatabase {
    root: PathBuf,
    name: String,
}

static SYNCERS: LazyLock<Mutex<HashMap<SyncedDatabase, Weak<Syncer>>>> =
    LazyLock::new(Mutex::default);

/// The syncer of database `name` of `repo`, the repository of the working copy at `root`: the one this process runs
/// already, else one started on a thread named `thread`, which runs `after_changes` on its handle after each run of
/// changes it followed, with the items those changes wrote or found clashing. None for a repository with no working
/// copy (in memory), which has no remote to sync with.
///
/// # Errors
/// The database can't be opened, or the thread started.
pub fn syncer<R: Repository>(
    repo: &R,
    root: Option<&Path>,
    name: &str,
    start: Option<Cursor>,
    thread: &str,
    after_changes: fn(&Database, &[ItemId]),
) -> Result<Option<Arc<Syncer>>> {
    let Some(root) = root else {
        return Ok(None);
    };
    let key = SyncedDatabase {
        root: root.to_owned(),
        name: name.to_owned(),
    };
    let mut syncers = SYNCERS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(running) = syncers.get(&key).and_then(Weak::upgrade) {
        return Ok(Some(running));
    }
    let started = start_syncer(repo, name, start, thread, after_changes)?;
    syncers.retain(|_, held| held.strong_count() > 0);
    syncers.insert(key, Arc::downgrade(&started));
    Ok(Some(started))
}

fn start_syncer<R: Repository>(
    repo: &R,
    name: &str,
    start: Option<Cursor>,
    thread: &str,
    after_changes: fn(&Database, &[ItemId]),
) -> Result<Arc<Syncer>> {
    let db = repo
        .database(name)
        .map_err(|e| Error::failed(format!("opening the database to sync: {e}")))?;
    let (stop, stopped) = channel::<()>();
    std::thread::Builder::new()
        .name(thread.to_owned())
        .spawn(move || keep_synced(&db, start, &stopped, after_changes))
        .map_err(|e| Error::failed(format!("syncing the database: {e}")))?;
    Ok(Arc::new(Syncer { _stop: stop }))
}

fn keep_synced(
    db: &Database,
    start: Option<Cursor>,
    stopped: &Receiver<()>,
    after_changes: fn(&Database, &[ItemId]),
) {
    let mut cursor = start;
    while let Err(TryRecvError::Empty) = stopped.try_recv() {
        let query = after(cursor).follow().timeout(FOLLOW_TIMEOUT);
        let Ok(updates) = db.changes(&query) else {
            std::thread::sleep(FOLLOW_TIMEOUT);
            continue;
        };
        let before = cursor;
        let mut changed = Vec::new();
        for update in updates {
            let Ok(update) = update else { break };
            cursor = Some(update.cursor());
            match &update {
                Update::Item { item, .. } => changed.push(item.id()),
                Update::Clashes { item, .. } => changed.push(*item),
                _ => {}
            }
            if matches!(stopped.try_recv(), Err(TryRecvError::Disconnected)) {
                return;
            }
        }
        if cursor != before {
            changed.sort_unstable();
            changed.dedup();
            after_changes(db, &changed);
        }
    }
}

fn after(since: Option<Cursor>) -> ChangesQuery {
    since.map_or_else(ChangesQuery::new, |c| ChangesQuery::new().since(c))
}

/// The cursor after the latest change `db` holds past `since`: `since` with none past it; none when the feed can't be
/// read.
#[must_use]
pub fn latest(db: &Database, since: Option<Cursor>) -> Option<Cursor> {
    let mut latest = since;
    for update in db.changes(&after(since)).ok()? {
        latest = Some(update.ok()?.cursor());
    }
    latest
}

/// Be told of each change `db` (a [`manual`] handle) records after `start`, on a thread named `name`, until the
/// subscription is dropped; `syncer` keeps the database synced meanwhile.
///
/// # Errors
/// The thread can't be started.
pub fn subscribe(
    db: Database,
    syncer: Option<Arc<Syncer>>,
    start: Option<Cursor>,
    on_change: OnChange,
    name: &str,
) -> Result<Subscription> {
    let (stop, stopped) = channel::<()>();
    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || follow(&db, start, &on_change, &stopped))
        .map_err(|e| Error::failed(format!("following the items' changes: {e}")))?;
    Ok(Subscription::new((stop, syncer)))
}

/// What an update of the feed is to a subscription: a change of the data, or news of the replica's syncing (ATM-1228).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedEvent {
    Change,
    SyncFailed,
    SyncRecovered,
}

impl FeedEvent {
    fn of(update: &Update) -> Self {
        match update {
            Update::SyncFailed { .. } => Self::SyncFailed,
            Update::SyncRecovered { .. } => Self::SyncRecovered,
            _ => Self::Change,
        }
    }
}

/// Whether the replica's syncing is failing, as a subscription was last told: sidedb reports a failure again to each
/// feed opened while it lasts (the subscription opens one every [`FOLLOW_TIMEOUT`]), so it is told once, and once more
/// when a sync works again.
#[derive(Debug, Default)]
pub struct SyncAlarm {
    raised: bool,
}

impl SyncAlarm {
    /// Whether `event` is news to tell: every change; a failure while none was told; a recovery always (a
    /// subscription started during a failure is told when it ends).
    pub fn tells(&mut self, event: FeedEvent) -> bool {
        match event {
            FeedEvent::Change => true,
            FeedEvent::SyncFailed => !std::mem::replace(&mut self.raised, true),
            FeedEvent::SyncRecovered => {
                self.raised = false;
                true
            }
        }
    }
}

fn follow(db: &Database, start: Option<Cursor>, on_change: &OnChange, stopped: &Receiver<()>) {
    let mut cursor = start;
    let mut alarm = SyncAlarm::default();
    while let Err(TryRecvError::Empty) = stopped.try_recv() {
        let query = after(cursor).follow().timeout(FOLLOW_TIMEOUT);
        let updates = db
            .changes(&query)
            .map_err(|_| std::thread::sleep(FOLLOW_TIMEOUT));
        for update in updates.into_iter().flatten() {
            let Ok(update) = update else { break };
            cursor = Some(update.cursor());
            if alarm.tells(FeedEvent::of(&update)) {
                on_change();
            }
            if matches!(stopped.try_recv(), Err(TryRecvError::Disconnected)) {
                return;
            }
        }
    }
}

#[cfg(test)]
mod integration_tests;
#[cfg(test)]
mod tests;
