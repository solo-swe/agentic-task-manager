use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use atm_common::clock::FixedClock;
use atm_common::subscription::{OnChange, Subscription};
use atm_common::{Clock, Error, WorkspaceId};

use super::{ChangeWatches, LINGER, WatchedData};

struct Stores {
    started: AtomicUsize,
    dropped: Arc<AtomicUsize>,
    told: std::sync::Mutex<Option<OnChange>>,
}

struct StoreWatch(Arc<AtomicUsize>);

impl Drop for StoreWatch {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

impl Stores {
    fn new() -> Self {
        Self {
            started: AtomicUsize::new(0),
            dropped: Arc::new(AtomicUsize::new(0)),
            told: std::sync::Mutex::new(None),
        }
    }

    fn start(&self, told: OnChange) -> Subscription {
        self.started.fetch_add(1, Ordering::Relaxed);
        *self.told.lock().unwrap() = Some(told);
        Subscription::new(StoreWatch(Arc::clone(&self.dropped)))
    }

    fn change(&self) {
        let told = self.told.lock().unwrap().clone();
        told.expect("a watch started")();
    }

    fn started(&self) -> usize {
        self.started.load(Ordering::Relaxed)
    }

    fn dropped(&self) -> usize {
        self.dropped.load(Ordering::Relaxed)
    }
}

fn counter() -> (Arc<AtomicUsize>, OnChange) {
    let count = Arc::new(AtomicUsize::new(0));
    let told = Arc::clone(&count);
    (
        count,
        Arc::new(move || {
            told.fetch_add(1, Ordering::Relaxed);
        }),
    )
}

fn clock() -> (Arc<FixedClock>, Arc<dyn Clock>) {
    let fixed = Arc::new(FixedClock::at_iso("2026-12-26T09:00:00Z"));
    let clock: Arc<dyn Clock> = fixed.clone();
    (fixed, clock)
}

fn project() -> WatchedData {
    WatchedData::project("/p")
}

#[test]
fn listeners_of_one_thing_share_one_watch_and_each_is_told_until_it_leaves() {
    let (watches, stores, (_, clock)) = (ChangeWatches::default(), Stores::new(), clock());
    let (first, tell_first) = counter();
    let (second, tell_second) = counter();
    let one = watches
        .subscribe(&project(), &clock, |t| Ok(stores.start(t)), tell_first)
        .unwrap();
    let two = watches
        .subscribe(&project(), &clock, |t| Ok(stores.start(t)), tell_second)
        .unwrap();
    assert_eq!(stores.started(), 1);
    stores.change();
    assert_eq!(
        (
            first.load(Ordering::Relaxed),
            second.load(Ordering::Relaxed)
        ),
        (1, 1)
    );
    drop(one);
    stores.change();
    assert_eq!(
        (
            first.load(Ordering::Relaxed),
            second.load(Ordering::Relaxed)
        ),
        (1, 2)
    );
    drop(two);
    stores.change();
    assert_eq!(
        second.load(Ordering::Relaxed),
        2,
        "nobody is told once all left"
    );
    assert_eq!(stores.dropped(), 0, "the watch lingers");
}

#[test]
fn a_watch_nobody_listens_to_is_dropped_past_its_linger_and_kept_before() {
    let (watches, stores, (fixed, clock)) = (ChangeWatches::default(), Stores::new(), clock());
    let other = Stores::new();
    drop(
        watches
            .subscribe(&project(), &clock, |t| Ok(stores.start(t)), counter().1)
            .unwrap(),
    );
    fixed.advance(LINGER.saturating_sub(Duration::from_secs(1)));
    let again = watches
        .subscribe(&project(), &clock, |t| Ok(stores.start(t)), counter().1)
        .unwrap();
    assert_eq!(
        stores.started(),
        1,
        "taken up again before its linger ran out"
    );
    drop(again);
    fixed.advance(LINGER);
    let _elsewhere = watches
        .subscribe(
            &WatchedData::project("/q"),
            &clock,
            |t| Ok(other.start(t)),
            counter().1,
        )
        .unwrap();
    assert_eq!(
        stores.dropped(),
        1,
        "dropped when the next listener of any came"
    );
    assert_eq!(watches.kept(), 1);
}

#[test]
fn another_list_of_projects_is_another_watch() {
    let (watches, stores, (_, clock)) = (ChangeWatches::default(), Stores::new(), clock());
    let id = WorkspaceId::parse("default").unwrap();
    let _before = watches
        .subscribe(
            &WatchedData::workspace(&id, &["/p".into()]),
            &clock,
            |t| Ok(stores.start(t)),
            counter().1,
        )
        .unwrap();
    let _after = watches
        .subscribe(
            &WatchedData::workspace(&id, &["/p".into(), "/q".into()]),
            &clock,
            |t| Ok(stores.start(t)),
            counter().1,
        )
        .unwrap();
    assert_eq!(stores.started(), 2);
}

#[test]
fn a_watch_that_cant_start_is_an_error_and_the_next_listener_starts_it_again() {
    let (watches, stores, (_, clock)) = (ChangeWatches::default(), Stores::new(), clock());
    let refused = watches.subscribe(
        &project(),
        &clock,
        |_| Err(Error::failed("no watching")),
        counter().1,
    );
    assert_eq!(refused.unwrap_err(), Error::failed("no watching"));
    assert_eq!(watches.kept(), 0);
    let _started = watches
        .subscribe(&project(), &clock, |t| Ok(stores.start(t)), counter().1)
        .unwrap();
    assert_eq!(stores.started(), 1);
}
