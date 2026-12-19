//! The folder store with git and the file system's watcher, for real: worktrees of one clone numbering reviews
//! together, listed together, a review merged from a worktree listed once, and a subscription told of a change.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use super::{FileStore, WorkingCopyFolder, list_everywhere};
use crate::model::{Actor, Patch, RoundKind, Status};
use crate::store::{NewReview, NewRound, ReviewFilter, ReviewStore};
use atm_common::test_dir::TestDir;

fn agent() -> Actor {
    Actor::from("claude:0f56a916")
}

/// The review folder store of the task folder `task_dir`, on the system's clock, asking the machine's git where the
/// clone counts
fn on_system_git(task_dir: &Path) -> FileStore {
    FileStore::open(task_dir)
        .unwrap()
        .with_clock(Arc::new(atm_common::SystemClock))
        .with_git(atm_fs::git::Git::system())
}

fn new_review(title: &str) -> NewReview {
    NewReview {
        title: title.into(),
        summary: "Why and what.".into(),
        tasks: vec![atm_common::TaskHandle::parse("ATM-482").unwrap()],
        author: Some(agent()),
        reviewers: vec![Actor::from("Hakan Serce")],
        baseline: None,
        status: Status::Waiting,
        first: NewRound {
            kind: RoundKind::Range {
                // Commits as atm records them, full IDs (ATM-659)
                base: "a1".repeat(20),
                head: "b2".repeat(20),
            },
            submodule: None,
            files: Vec::new(),
            patch: Patch("diff --git a/x b/x\n+one\n".into()),
            by: agent(),
            note: None,
        },
    }
}

/// The working copy at `folder`, on `branch` (as the task store lists git's worktrees)
fn copy(folder: &Path, branch: &str) -> WorkingCopyFolder {
    WorkingCopyFolder {
        folder: folder.to_path_buf(),
        branch: Some(atm_common::BranchName::parse(branch).unwrap()),
    }
}

fn git(args: &[&str], cwd: &Path) {
    let mut all = vec!["-c", "user.name=t", "-c", "user.email=t@example.com"];
    all.extend_from_slice(args);
    assert!(
        atm_fs::git::Git::system().ask(&all, cwd).is_some(),
        "git {args:?}"
    );
}

#[test]
fn worktrees_of_one_clone_never_take_the_same_number_and_are_listed_together() {
    let dir = TestDir::new();
    let main = dir.path().join("main");
    std::fs::create_dir(&main).unwrap();
    git(&["init", "-q", "-b", "main"], &main);
    git(&["commit", "-q", "--allow-empty", "-m", "start"], &main);
    let wt = dir.path().join("wt");
    // Relative to `main`: git takes no path in Windows' extended form (`\\?\C:\…`, the test folder's)
    git(&["worktree", "add", "-q", "-b", "agent-2", "../wt"], &main);

    let mut here = on_system_git(&main.join(".agentic-task-manager"));
    let mut there = on_system_git(&wt.join(".agentic-task-manager"));
    assert_eq!(here.create_review(new_review("one")).unwrap().number, 1);
    assert_eq!(there.create_review(new_review("two")).unwrap().number, 2);
    assert_eq!(here.create_review(new_review("three")).unwrap().number, 3);

    let copies = [copy(&main, "main"), copy(&wt, "agent-2")];
    let found = list_everywhere(&copies, &ReviewFilter::default()).unwrap();
    let listed: Vec<(u32, Option<&str>)> = found
        .iter()
        .map(|f| {
            (
                f.header.number,
                f.branch.as_ref().map(atm_common::BranchName::as_str),
            )
        })
        .collect();
    assert!(
        listed.contains(&(3, Some("main"))) && listed.contains(&(1, Some("main"))),
        "{listed:?}"
    );
    assert!(listed.contains(&(2, Some("agent-2"))), "{listed:?}");
}

#[test]
fn a_review_made_in_a_worktree_merged_into_main_is_listed_once_from_main() {
    let dir = TestDir::new();
    let main = dir.path().join("main");
    std::fs::create_dir(&main).unwrap();
    git(&["init", "-q", "-b", "main"], &main);
    git(&["commit", "-q", "--allow-empty", "-m", "start"], &main);
    let mut store = on_system_git(&main.join(".agentic-task-manager"));
    store.create_review(new_review("shared")).unwrap();
    git(&["add", "-A"], &main);
    git(&["commit", "-q", "-m", "review"], &main);
    git(&["worktree", "add", "-q", "-b", "agent-2", "../wt"], &main);
    // The worktree has the same review, committed
    let copies = [copy(&main, "main"), copy(&dir.path().join("wt"), "agent-2")];
    let found = list_everywhere(&copies, &ReviewFilter::default()).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        found[0].branch.as_ref().map(atm_common::BranchName::as_str),
        Some("main")
    );
    // A filter is the stores'
    let none = list_everywhere(
        &copies,
        &ReviewFilter {
            statuses: vec![Status::Closed],
            task: None,
        },
    )
    .unwrap();
    assert_eq!(none.len(), 0);
}

#[test]
fn a_subscription_is_told_when_a_review_changes() {
    let dir = TestDir::new();
    let task_dir = dir.path().join(".agentic-task-manager");
    let mut store = on_system_git(&task_dir);
    let (sent, received) = std::sync::mpsc::channel();
    let subscription = store
        .subscribe(Arc::new(move || {
            let _ = sent.send(());
        }))
        .unwrap();
    store.create_review(new_review("watched")).unwrap();
    received
        .recv_timeout(Duration::from_secs(10))
        .expect("told of the new review");
    drop(subscription);
}
