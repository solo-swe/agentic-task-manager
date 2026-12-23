//! A database's change feed, as a store on sidedb follows it: where it is now (the cursor after its latest change, a
//! store's revision), and a subscription told of each change after that, on a handle and a thread of its own, until it
//! is dropped.

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Duration;

use atm_common::subscription::{OnChange, Subscription};
use atm_common::{Error, Result};
use sidedb::{ChangesQuery, Cursor, Database, LoroSqliteDatabase};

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

/// Tell `on_change` of each change after `start` until the subscription is dropped (`stopped` disconnects).
fn follow(
    db: &LoroSqliteDatabase,
    start: Option<Cursor>,
    on_change: &OnChange,
    stopped: &Receiver<()>,
) {
    let mut cursor = start;
    while let Err(TryRecvError::Empty) = stopped.try_recv() {
        let query = after(cursor).follow().timeout(FOLLOW_TIMEOUT);
        // A feed that can't be read now is tried again after a while
        let updates = db
            .changes(&query)
            .map_err(|_| std::thread::sleep(FOLLOW_TIMEOUT));
        for update in updates.into_iter().flatten() {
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
