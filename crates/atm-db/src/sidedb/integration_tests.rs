use std::path::Path;

use atm_common::sync_status::SyncState;
use serde_json::json;
use sidedb::{GitRepository, RepositoryOptions};

use super::*;
use crate::Replica as _;

mod stamps;

fn git(dir: &Path, args: &[&str]) {
    assert!(
        atm_fs::git::Git::system().ask(args, dir).is_some(),
        "git {args:?} failed"
    );
}

fn refusing_all_but(remote: &Path, allowed: &str) {
    use std::os::unix::fs::PermissionsExt;
    let hook = remote.join("hooks").join("pre-receive");
    std::fs::write(
        &hook,
        format!(
            "#!/bin/sh\nwhile read old new ref; do case \"$ref\" in {allowed}) ;; \
             *) echo \"only {allowed}\" >&2; exit 1;; esac; done\n"
        ),
    )
    .unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn store_behind(work: &Path, allowed: &str) -> SidedbStore<GitRepository> {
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
    refusing_all_but(&remote, allowed);
    git(work, &["clone", "-q", remote.to_str().unwrap(), "clone"]);
    let clone = work.join("clone");
    git(&clone, &["config", "user.name", "Ada"]);
    git(&clone, &["config", "user.email", "ada@example.invalid"]);
    std::fs::write(clone.join("README.md"), "a clone\n").unwrap();
    git(&clone, &["add", "README.md"]);
    git(&clone, &["commit", "-q", "-m", "start"]);
    git(&clone, &["push", "-q", "origin", "main"]);
    let repo = GitRepository::open(&RepositoryOptions::new(&clone)).unwrap();
    let mut store = SidedbStore::of(repo, DatabaseName::or(None, DEFAULT_DATABASE), None);
    let record: ProjectRecord =
        serde_json::from_value(json!({"meta": {"id": "p1", "key": "REF"}, "tasks": []})).unwrap();
    store.create(&record).unwrap();
    store
}

#[test]
fn a_working_copy_should_hold_no_tasks_of_its_own_as_every_copy_shares_one_list() {
    let dir = atm_common::test_dir::TestDir::new();
    let store = crate::task_store::TaskStore::Sidedb(Box::new(store_behind(dir.path(), "refs/*")));
    let folder = dir.path().join("clone");
    assert_eq!(
        store.working_copy_tasks(folder.to_str().expect("a folder")),
        None
    );
}

#[test]
fn a_remote_that_refuses_only_refs_holds_the_data_on_a_branch() {
    let dir = atm_common::test_dir::TestDir::new();
    let store = store_behind(dir.path(), "refs/heads/*|refs/tags/*");
    store.sync(SyncUrgency::Now).unwrap();
    let status = store.sync_status().unwrap();
    assert_eq!(status.state, SyncState::Synced, "{status:?}");
}

#[test]
fn a_sync_when_due_syncs_only_a_store_that_was_used_and_is_due() {
    let dir = atm_common::test_dir::TestDir::new();
    let store = store_behind(dir.path(), "refs/*");
    store.sync(SyncUrgency::Now).unwrap();
    assert_eq!(
        store.sync(SyncUrgency::WhenDue).unwrap(),
        SyncOutcome::NothingToSync("no sync is due"),
        "just synced"
    );
    let unused = SidedbStore::of(
        GitRepository::open(&RepositoryOptions::new(dir.path().join("clone"))).unwrap(),
        DatabaseName::or(None, DEFAULT_DATABASE),
        None,
    );
    assert_eq!(
        unused.sync(SyncUrgency::WhenDue).unwrap(),
        SyncOutcome::NothingToSync("nothing was read or written")
    );
}

#[test]
fn a_remote_that_refuses_the_data_is_the_status_refused_and_the_sync_says_what_to_do() {
    let dir = atm_common::test_dir::TestDir::new();
    let store = store_behind(dir.path(), "refs/heads/main|refs/tags/*");
    let refused = store.sync(SyncUrgency::Now).unwrap_err().to_string();
    assert!(refused.contains(sync_failure::ADVICE), "{refused}");
    assert!(refused.contains("[remote rejected]"), "{refused}");
    let status = store.sync_status().unwrap();
    assert_eq!(status.state, SyncState::Refused, "{status:?}");
}

#[test]
fn a_remote_that_cannot_be_reached_is_the_status_offline_and_the_sync_says_so() {
    let dir = atm_common::test_dir::TestDir::new();
    let store = store_behind(dir.path(), "refs/*");
    std::fs::remove_dir_all(dir.path().join("remote.git")).unwrap();
    let unreachable = store.sync(SyncUrgency::Now).unwrap_err().to_string();
    assert!(
        unreachable.contains(sync_failure::UNREACHABLE),
        "{unreachable}"
    );
    let status = store.sync_status().unwrap();
    assert_eq!(status.state, SyncState::Offline, "{status:?}");
}
