//! The change feed of a clone's database on real git (ATM-1228, sidedb 0.5's SDB-IN-12): a subscription on a handle of
//! its own is told when a sync fails and when the next one works, with no change of items between, so the page reads
//! the sync line again; a sync that works after one that did is told of no more.

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use sidedb::{
    FieldType, GitRepository, KindSchema, Repository, RepositoryOptions, SchemaChange, SyncOptions,
};

use super::*;
use crate::sidedb::lines::{ImportLine, ItemOp, LineTarget, import};

/// git run in `dir` through atm's one git runner (I24), which must answer
fn git(dir: &Path, args: &[&str]) {
    assert!(
        crate::git::Git::system().ask(args, dir).is_some(),
        "git {args:?} failed"
    );
}

/// What a subscription is told, and its callback
fn told() -> (OnChange, Receiver<()>) {
    let (tell, received) = channel();
    let on_change: OnChange = Arc::new(move || {
        let _ = tell.send(());
    });
    (on_change, received)
}

/// How many times it is told within `within`
fn tells(received: &Receiver<()>, within: Duration) -> usize {
    let end = std::time::Instant::now() + within;
    let mut count = 0;
    while let Some(left) = end.checked_duration_since(std::time::Instant::now()) {
        if received.recv_timeout(left).is_ok() {
            count += 1;
        }
    }
    count
}

#[test]
fn a_subscription_is_told_when_a_sync_fails_and_when_the_next_works() {
    let dir = atm_common::test_dir::TestDir::new();
    let work = dir.path();
    let remote = work.join("remote.git");
    git(
        work,
        &[
            "init",
            "-q",
            "--bare",
            "-b",
            "main",
            remote.to_str().unwrap(),
        ],
    );
    git(work, &["clone", "-q", remote.to_str().unwrap(), "clone"]);
    let clone = work.join("clone");
    git(&clone, &["config", "user.name", "Ada"]);
    git(&clone, &["config", "user.email", "ada@example.invalid"]);
    std::fs::write(clone.join("README.md"), "a clone\n").unwrap();
    git(&clone, &["add", "README.md"]);
    git(&clone, &["commit", "-q", "-m", "start"]);
    git(&clone, &["push", "-q", "origin", "main"]);

    let repo = GitRepository::open(&RepositoryOptions::new(&clone)).unwrap();
    let schema =
        SchemaChange::first().kind("note", KindSchema::new().field("n", FieldType::Scalar));
    let db = repo.create_with("notes").schema(&schema).build().unwrap();
    import(
        &db,
        &[ImportLine {
            target: LineTarget::Create("note"),
            ops: vec![ItemOp::Set {
                field: "n".into(),
                value: sidedb::Scalar::Int(1),
            }],
        }],
    )
    .unwrap();
    let sync = || db.sync_with(&SyncOptions::new().now().message("test: sync"));
    sync().expect("the first sync works");

    let (on_change, received) = told();
    let handle = repo.database("notes").unwrap();
    let _subscription = subscribe(handle, latest(&db, None), on_change, "test-feed").unwrap();
    // Long enough for several of the subscription's rounds, each opening the feed again
    let quiet = Duration::from_secs(2);
    assert_eq!(tells(&received, quiet), 0, "nothing past its start");

    git(
        &clone,
        &["remote", "set-url", "origin", "/nonexistent/remote.git"],
    );
    assert!(sync().is_err(), "the remote is gone");
    assert_eq!(tells(&received, quiet), 1, "the failure, once");
    assert!(sync().is_err(), "still gone");
    assert_eq!(tells(&received, quiet), 0, "a failure told already");

    git(
        &clone,
        &["remote", "set-url", "origin", remote.to_str().unwrap()],
    );
    sync().expect("the remote is back");
    assert_eq!(tells(&received, quiet), 1, "the sync that works again");

    sync().expect("it still works");
    assert_eq!(tells(&received, quiet), 0, "a recovery is told once");
}
