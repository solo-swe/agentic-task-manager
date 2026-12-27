use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use sidedb::{FieldType, InMemoryRepository, KindSchema, Repository, SchemaChange};

use super::*;
use crate::sidedb::lines::{ImportLine, ItemOp, LineTarget, import};

fn notes(repo: &InMemoryRepository) -> <InMemoryRepository as Repository>::Database {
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

fn add_note(db: &impl Database) {
    import(db, &[note_line()]).unwrap();
}

fn add_note_while_polled(db: &impl Database) {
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
    let handle = repo.database("notes").unwrap();
    let subscription = subscribe(handle, latest(&db, None), on_change, "test-feed").unwrap();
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
