use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use sidedb::{FieldType, InMemoryRepository, KindSchema, Repository, SchemaChange};

use super::*;
use crate::sidedb::lines::{ImportLine, ItemOp, LineTarget, import};

fn notes(repo: &InMemoryRepository) -> Database {
    let schema =
        SchemaChange::first().kind("note", KindSchema::new().field("n", FieldType::Scalar));
    repo.create_with("notes").schema(&schema).build().unwrap()
}

fn note_line() -> ImportLine {
    ImportLine {
        target: LineTarget::Create("note"),
        ops: vec![ItemOp::Set {
            field: "n".into(),
            value: sidedb::Scalar::Int(1),
        }],
    }
}

fn add_note(db: &Database) {
    import(db, &[note_line()]).unwrap();
}

fn add_note_while_polled(db: &Database) {
    let mut tries = 0;
    while let Err(refusal) = import(db, &[note_line()]) {
        tries += 1;
        assert!(tries < 100, "{refusal:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn told() -> (OnChange, Receiver<()>) {
    let (tell, received) = channel();
    let on_change: OnChange = Arc::new(move || {
        let _ = tell.send(());
    });
    (on_change, received)
}

#[test]
fn a_failure_is_told_once_and_its_recovery_after_it() {
    use FeedEvent::{Change, SyncFailed, SyncRecovered};
    let mut alarm = SyncAlarm::default();
    let told: Vec<bool> = [
        Change,
        Change,
        SyncFailed,
        SyncFailed,
        Change,
        SyncFailed,
        SyncRecovered,
        SyncFailed,
    ]
    .into_iter()
    .map(|event| alarm.tells(event))
    .collect();
    assert_eq!(told, [true, true, true, false, true, false, true, true]);
    let mut started_late = SyncAlarm::default();
    assert!(started_late.tells(SyncRecovered));
}

#[test]
fn where_the_feed_is_moves_with_each_change() {
    let repo = InMemoryRepository::new();
    let db = notes(&repo);
    let start = latest(&db, None);
    add_note(&db);
    let after_one = latest(&db, None);
    assert!(after_one.is_some());
    assert_ne!(after_one, start);
    assert_eq!(latest(&db, after_one), after_one, "nothing past it");
    add_note(&db);
    let after_two = latest(&db, after_one);
    assert_ne!(after_two, after_one);
    assert_eq!(latest(&db, None), after_two, "the same from the start");
}

#[test]
fn a_subscription_is_told_of_each_change_after_its_start_until_it_is_dropped() {
    let repo = InMemoryRepository::new();
    let db = notes(&repo);
    add_note(&db);
    let (on_change, received) = told();
    let handle = manual(&repo, "notes").unwrap();
    let start = latest(&db, None);
    let syncing = syncer(&repo, None, "notes", start, "test-sync", |_, _| {}).unwrap();
    assert!(syncing.is_none(), "in memory: nothing to sync with");
    let subscription = subscribe(handle, syncing, start, on_change, "test-feed").unwrap();
    assert!(
        received.recv_timeout(Duration::from_millis(300)).is_err(),
        "not of the change before its start"
    );
    add_note_while_polled(&db);
    received
        .recv_timeout(Duration::from_secs(10))
        .expect("told of the change");
    drop(subscription);
    add_note_while_polled(&db);
    let stopped = loop {
        match received.recv_timeout(Duration::from_secs(10)) {
            Ok(()) => {}
            Err(end) => break end,
        }
    };
    assert_eq!(stopped, std::sync::mpsc::RecvTimeoutError::Disconnected);
}

#[test]
fn a_database_of_a_working_copy_has_one_syncer_while_it_is_held() {
    let repo = InMemoryRepository::new();
    let db = notes(&repo);
    let start = latest(&db, None);
    let root = std::path::Path::new("/a/working/copy");
    let first = syncer(&repo, Some(root), "notes", start, "test-sync", |_, _| {})
        .unwrap()
        .unwrap();
    let second = syncer(&repo, Some(root), "notes", start, "test-sync", |_, _| {})
        .unwrap()
        .unwrap();
    assert!(Arc::ptr_eq(&first, &second), "one per database");
    assert_eq!(Arc::strong_count(&first), 2, "held by both");
    let held = Arc::downgrade(&first);
    drop(first);
    assert!(held.upgrade().is_some(), "still held by the other");
    drop(second);
    assert!(held.upgrade().is_none(), "gone with its last holder");
}

static FOLLOWED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn count_followed(_: &Database, items: &[ItemId]) {
    FOLLOWED.fetch_add(items.len(), std::sync::atomic::Ordering::SeqCst);
}

#[test]
fn a_syncer_runs_its_work_after_a_run_of_changes_past_its_start_with_the_items_changed() {
    let repo = InMemoryRepository::new();
    let db = notes(&repo);
    add_note(&db);
    let start = latest(&db, None);
    let root = std::path::Path::new("/a/working/copy/followed");
    let syncing = syncer(
        &repo,
        Some(root),
        "notes",
        start,
        "test-sync",
        count_followed,
    )
    .unwrap()
    .unwrap();
    let followed = || FOLLOWED.load(std::sync::atomic::Ordering::SeqCst);
    std::thread::sleep(FOLLOW_TIMEOUT * 2);
    assert_eq!(followed(), 0, "nothing past its start");
    add_note_while_polled(&db);
    let end = std::time::Instant::now() + Duration::from_secs(10);
    while followed() == 0 && std::time::Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(
        followed(),
        1,
        "run after the change, with the note it added"
    );
    drop(syncing);
}

#[test]
fn a_manual_handle_reads_what_another_handle_wrote() {
    let repo = InMemoryRepository::new();
    let db = notes(&repo);
    let reader = manual(&repo, "notes").unwrap();
    let before = latest(&reader, None);
    add_note(&db);
    assert_ne!(latest(&reader, None), before);
}
