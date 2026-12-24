//! A database's change feed, as a store on sidedb follows it: where it is now (the cursor after its latest change, a
//! store's revision), and a subscription told of each change after that, on a handle and a thread of its own, until it
//! is dropped.

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Duration;

use atm_common::subscription::{OnChange, Subscription};
use atm_common::{Error, Result};
use sidedb::{ChangesQuery, Cursor, Database, LoroSqliteDatabase, Update};

/// How long the feed waits for a change before it looks whether its subscription was dropped.
const FOLLOW_TIMEOUT: Duration = Duration::from_millis(250);

/// The changes after `since`, or every change with none.
fn after(since: Option<Cursor>) -> ChangesQuery {
    since.map_or_else(ChangesQuery::new, |c| ChangesQuery::new().since(c))
}

/// The cursor after the latest change `db` holds past `since`: `since` with none past it; none when the feed can't be
/// read.
#[must_use]
pub fn latest(db: &LoroSqliteDatabase, since: Option<Cursor>) -> Option<Cursor> {
    let mut latest = since;
    for update in db.changes(&after(since)).ok()? {
        latest = Some(update.ok()?.cursor());
    }
    latest
}

/// Be told of each change `db` records after `start`, on a thread named `name`, until the subscription is dropped.
///
/// # Errors
/// The thread can't be started.
pub fn subscribe(
    db: LoroSqliteDatabase,
    start: Option<Cursor>,
    on_change: OnChange,
    name: &str,
) -> Result<Subscription> {
    let (stop, stopped) = channel::<()>();
    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || follow(&db, start, &on_change, &stopped))
        .map_err(|e| Error::failed(format!("following the items' changes: {e}")))?;
    Ok(Subscription::new(stop))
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

/// Tell `on_change` of each change after `start`, and of the replica's syncing failing and working again, until the
/// subscription is dropped (`stopped` disconnects).
fn follow(
    db: &LoroSqliteDatabase,
    start: Option<Cursor>,
    on_change: &OnChange,
    stopped: &Receiver<()>,
) {
    let mut cursor = start;
    let mut alarm = SyncAlarm::default();
    while let Err(TryRecvError::Empty) = stopped.try_recv() {
        let query = after(cursor).follow().timeout(FOLLOW_TIMEOUT);
        // A feed that can't be read now is tried again after a while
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
