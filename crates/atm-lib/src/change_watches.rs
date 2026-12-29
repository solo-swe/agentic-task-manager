use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use atm_common::subscription::{OnChange, Subscription};
use atm_common::{Clock, Instant, Result, WorkspaceId};

const LINGER: Duration = Duration::from_secs(60);

/// What a watch is of: a workspace with its list of projects as it is, or one project.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WatchedData(String);

impl WatchedData {
    /// A workspace's projects and its list, the list as `listed` names them.
    #[must_use]
    pub fn workspace(id: &WorkspaceId, listed: &[String]) -> Self {
        Self(format!("workspace {id} {listed:?}"))
    }

    /// The project at `path`.
    #[must_use]
    pub fn project(path: &str) -> Self {
        Self(format!("project {path}"))
    }

    /// The reviews of the project at `path`.
    #[must_use]
    pub fn reviews(path: &str) -> Self {
        Self(format!("reviews {path}"))
    }
}

#[derive(Default)]
struct Listeners {
    next: AtomicU64,
    told: Mutex<HashMap<u64, OnChange>>,
}

impl Listeners {
    fn tell(&self) {
        let told: Vec<OnChange> = self
            .told
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .cloned()
            .collect();
        for on_change in told {
            on_change();
        }
    }
}

#[derive(Default)]
struct ChangeWatch {
    listeners: Arc<Listeners>,
    stores: Mutex<Option<Subscription>>,
    unwatched_since: Mutex<Option<Instant>>,
}

impl ChangeWatch {
    fn unwatched_past_linger(&self, now: Instant) -> bool {
        let since = *self
            .unwatched_since
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        since.is_some_and(|since| now.duration_since(since).is_some_and(|idle| idle >= LINGER))
    }
}

struct Listener {
    watch: Arc<ChangeWatch>,
    id: u64,
    clock: Arc<dyn Clock>,
}

impl Drop for Listener {
    fn drop(&mut self) {
        let mut told = self
            .watch
            .listeners
            .told
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        told.remove(&self.id);
        if told.is_empty() {
            *self
                .watch
                .unwatched_since
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(self.clock.now());
        }
    }
}

/// The watches of the stores' changes a running atm keeps, one per [`WatchedData`], made when the first listener comes
/// and shared by every listener after: a watch starts threads and walks folders, so each wait for a change can't make
/// its own. One nobody has listened to for a minute is dropped when the next listener of any comes.
#[derive(Default)]
pub struct ChangeWatches {
    kept: Mutex<HashMap<WatchedData, Arc<ChangeWatch>>>,
}

impl ChangeWatches {
    /// `on_change` told of each change `watched` has, until the subscription is dropped: through its kept watch, or one
    /// `start` makes, given what to tell, when there is none.
    ///
    /// # Errors
    /// As `start`.
    pub fn subscribe(
        &self,
        watched: &WatchedData,
        clock: &Arc<dyn Clock>,
        start: impl FnOnce(OnChange) -> Result<Subscription>,
        on_change: OnChange,
    ) -> Result<Subscription> {
        let watch = self.watch_of(watched, clock.now());
        {
            let mut stores = watch.stores.lock().unwrap_or_else(PoisonError::into_inner);
            if stores.is_none() {
                let listeners = Arc::clone(&watch.listeners);
                match start(Arc::new(move || listeners.tell())) {
                    Ok(started) => *stores = Some(started),
                    Err(e) => {
                        drop(stores);
                        self.kept
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .remove(watched);
                        return Err(e);
                    }
                }
            }
        }
        let id = watch.listeners.next.fetch_add(1, Ordering::Relaxed);
        watch
            .listeners
            .told
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(id, on_change);
        Ok(Subscription::new(Listener {
            watch,
            id,
            clock: Arc::clone(clock),
        }))
    }

    fn watch_of(&self, watched: &WatchedData, now: Instant) -> Arc<ChangeWatch> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let dropped: Vec<Arc<ChangeWatch>> = kept
            .extract_if(|_, watch| watch.unwatched_past_linger(now))
            .map(|(_, watch)| watch)
            .collect();
        let watch = Arc::clone(kept.entry(watched.clone()).or_default());
        *watch
            .unwatched_since
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
        drop(kept);
        drop(dropped);
        watch
    }

    #[cfg(test)]
    fn kept(&self) -> usize {
        self.kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }
}

#[cfg(test)]
mod tests;
