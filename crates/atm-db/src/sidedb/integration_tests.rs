use std::path::Path;

use atm_common::sync_status::SyncState;
use serde_json::json;
use sidedb::{GitRepository, RepositoryOptions};

use super::*;

fn git(dir: &Path, args: &[&str]) {
    assert!(
        atm_fs::git::Git::system().ask(args, dir).is_some(),
        "git {args:?} failed"
    );
}

#[cfg(unix)]
fn refusing_all_but_branches_and_tags(remote: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let hook = remote.join("hooks").join("pre-receive");
    std::fs::write(
        &hook,
        "#!/bin/sh\nwhile read old new ref; do case \"$ref\" in refs/heads/*|refs/tags/*) ;; \
         *) echo \"only branches and tags\" >&2; exit 1;; esac; done\n",
    )
    .unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
#[test]
fn a_remote_that_refuses_the_data_is_the_status_refused_and_the_sync_says_what_to_do() {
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
    refusing_all_but_branches_and_tags(&remote);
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

    let refused = store.sync().unwrap_err().to_string();
    assert!(refused.contains(refusal::ADVICE), "{refused}");
    assert!(refused.contains("[remote rejected]"), "{refused}");
    let status = store.sync_status().unwrap().unwrap();
    assert_eq!(status.state, SyncState::Refused, "{status:?}");
}
