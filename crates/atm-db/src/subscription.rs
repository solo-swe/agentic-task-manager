use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

use atm_common::{Error, Result};

pub use atm_common::subscription::{OnChange, Subscription};
pub use atm_fs::watch::{PathFilter, SETTLE, watch, watch_tree_where};

/// Poll a store's stamp (`stamp`, what changes when the data does, as [`crate::Store::stamp`]) every `every`, calling
/// `on_change` when it differs from the one before, on the poller's own thread: for a store that can't push. The
/// interval is the store's choice (a remote one can poll more slowly). The stamp is read once now, as the first to
/// compare with.
///
/// # Errors
/// The poller's thread can't be started.
pub fn poll_stamp<T: PartialEq + Send + 'static>(
    mut stamp: impl FnMut() -> T + Send + 'static,
    every: Duration,
    on_change: OnChange,
) -> Result<Subscription> {
    let (stop, stopped) = channel::<()>();
    let mut last = stamp();
    std::thread::Builder::new()
        .name("atm-poll-stamp".into())
        .spawn(move || {
            while let Err(RecvTimeoutError::Timeout) = stopped.recv_timeout(every) {
                let now = stamp();
                if now != last {
                    last = now;
                    on_change();
                }
            }
        })
        .map_err(|e| Error::failed(format!("polling for changes: {e}")))?;
    Ok(Subscription::new(stop))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::told;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};

    #[test]
    fn polling_a_stamp_tells_when_it_changes_and_stops_when_dropped() {
        let version = Arc::new(AtomicU64::new(0));
        let read = Arc::clone(&version);
        let (on_change, received) = told();
        let subscription = poll_stamp(
            move || read.load(Ordering::SeqCst),
            Duration::from_millis(10),
            on_change,
        )
        .unwrap();
        assert!(received.recv_timeout(Duration::from_millis(100)).is_err());
        version.store(1, Ordering::SeqCst);
        received
            .recv_timeout(Duration::from_secs(10))
            .expect("told of the change");
        assert!(received.recv_timeout(Duration::from_millis(100)).is_err());
        drop(subscription);
        assert!(matches!(
            received.recv_timeout(Duration::from_secs(10)),
            Err(RecvTimeoutError::Disconnected)
        ));
    }

    #[test]
    fn merged_subscriptions_end_together() {
        let (on_change, received) = told();
        let parts = [Duration::from_millis(10), Duration::from_millis(20)]
            .map(|every| poll_stamp(|| (), every, Arc::clone(&on_change)).unwrap());
        drop(on_change);
        let merged = Subscription::merged(parts);
        assert!(format!("{merged:?}").contains("parts: 2"));
        drop(merged);
        assert!(matches!(
            received.recv_timeout(Duration::from_secs(10)),
            Err(RecvTimeoutError::Disconnected)
        ));
    }
}
