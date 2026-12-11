//! What every watch backend promises: cursors by key and reader, leases that hold until they run out (then dropped),
//! a reminder and a project's commits kept. Run on each backend; the file one's own cases are `files::tests`.

use std::collections::HashMap;
use std::path::PathBuf;

use atm_common::review::{ReviewRef, Status};
use atm_common::review_watch::{WatchCursor, WatchReader, WatchReminder};
use atm_common::test_dir::TestDir;
use atm_common::{Actor, Instant};

use super::{FileWatchStore, MemoryWatchStore, WatchKey, WatchStore, holds};

fn key(project: Option<&str>, agent: &str) -> WatchKey {
    WatchKey {
        project: project.map(PathBuf::from),
        agent: Actor::from(agent),
    }
}

fn at(seconds: i64) -> Instant {
    Instant::from_unix_seconds(1_777_622_400 + seconds)
}

fn cursor(seen: &[&str]) -> WatchCursor {
    WatchCursor {
        seen: seen.iter().map(ToString::to_string).collect(),
        statuses: HashMap::from([("r1".to_string(), Status::Waiting)]),
        written: Some(at(0)),
    }
}

fn each_backend(check: impl Fn(&dyn WatchStore)) {
    check(&MemoryWatchStore::default());
    let dir = TestDir::new();
    check(&FileWatchStore::at(dir.path()));
}

#[test]
fn a_cursor_is_kept_by_project_agent_and_reader_its_change_given_the_one_kept() {
    each_backend(|store| {
        let mine = key(Some("/a"), "claude:A");
        assert_eq!(store.cursor(&mine, WatchReader::Watch), None);
        store.keep_cursor(&mine, WatchReader::Watch, &mut |kept| {
            assert_eq!(kept, None);
            cursor(&["c1"])
        });
        store.keep_cursor(&mine, WatchReader::Watch, &mut |kept| {
            let mut kept = kept.unwrap();
            kept.seen.push("c2".into());
            kept
        });
        assert_eq!(
            store.cursor(&mine, WatchReader::Watch),
            Some(cursor(&["c1", "c2"]))
        );
        for (other, reader) in [
            (mine.clone(), WatchReader::Inbox),
            (key(Some("/a"), "claude:B"), WatchReader::Watch),
            (key(Some("/b"), "claude:A"), WatchReader::Watch),
            (key(None, "claude:A"), WatchReader::Watch),
        ] {
            assert_eq!(store.cursor(&other, reader), None, "{other:?} {reader:?}");
        }
    });
}

#[test]
fn a_lease_holds_until_it_runs_out_or_is_released_each_watchs_its_own() {
    each_backend(|store| {
        let mine = key(Some("/a"), "claude:A");
        assert!(!store.any_lease_holds(&mine, at(0)));
        store.renew_lease(&mine, 1, at(60));
        store.renew_lease(&mine, 2, at(120));
        assert!(store.any_lease_holds(&mine, at(0)));
        assert!(!store.any_lease_holds(&key(Some("/a"), "claude:B"), at(0)));
        // The first ran out: the second still holds
        assert!(store.any_lease_holds(&mine, at(90)));
        store.release_lease(&mine, 2);
        assert!(!store.any_lease_holds(&mine, at(90)));
        // One that ran out is dropped on the way, and holds no more even at an earlier time
        assert!(!store.any_lease_holds(&mine, at(0)));
        store.renew_lease(&mine, 3, at(60));
        assert!(store.any_lease_holds(&mine, at(0)));
    });
}

#[test]
fn a_reminder_and_a_projects_commits_are_kept() {
    each_backend(|store| {
        let mine = key(Some("/a"), "claude:A");
        assert_eq!(store.reminder(&mine), None);
        let reminder = WatchReminder::new(at(0), vec![ReviewRef("CR-1".into())]);
        store.keep_reminder(&mine, &reminder);
        assert_eq!(store.reminder(&mine), Some(reminder));
        assert_eq!(store.reminder(&key(Some("/a"), "claude:B")), None);

        assert!(store.commit_files(Some(&PathBuf::from("/a"))).is_empty());
        let files = HashMap::from([("a".repeat(40), vec!["src/a.rs".to_string()])]);
        store.keep_commit_files(Some(&PathBuf::from("/a")), &files);
        assert_eq!(store.commit_files(Some(&PathBuf::from("/a"))), files);
        assert!(store.commit_files(None).is_empty());
    });
}

#[test]
fn a_lease_holds_while_its_end_is_to_come() {
    for (text, holding) in [
        (Some("1777622460"), true),
        (Some(" 1777622460\n"), true),
        (Some("1777622400"), false),
        (Some("soon"), false),
        (None, false),
    ] {
        assert_eq!(holds(text, at(0)), holding, "{text:?}");
    }
}
