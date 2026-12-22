//! Where the folder store keeps and finds things: the counter in git's common folder of the clone, the reviews listed
//! and read over the clone's worktrees (read from a git folder planted here), its folder, a review it can't read named
//! by why, and its watch. git's answers are given; asking git is atm-fs's (its integration tests).

use std::path::Path;

use super::super::FileStore;
use super::folders::new_review;
use crate::model::ReviewRef;
use crate::records::keep_opened;
use crate::store::{ReviewFilter, ReviewStore};
use crate::test_support::{file_store, identity_of, served};
use atm_common::test_dir::TestDir;

fn store_in(dir: &TestDir) -> FileStore {
    file_store(&dir.path().join(".agentic-task-manager"))
}

#[test]
fn in_git_the_counter_is_in_the_clones_common_folder_and_outside_it_in_the_reviews_folder() {
    let dir = TestDir::new();
    let store = store_in(&dir);
    assert_eq!(
        store.counter_dir_in(Some(".git")),
        dir.path().join(".git").join("atm").join("reviews")
    );
    // A linked worktree's common folder is the main checkout's, as git names it: absolute on every platform (ATM-994)
    let common = atm_common::test_path::absolute_text("work/main/.git");
    assert_eq!(
        store.counter_dir_in(Some(&common)),
        atm_common::test_path::absolute("work/main/.git")
            .join("atm")
            .join("reviews")
    );
    assert_eq!(store.counter_dir_in(None), store.folder());
    assert_eq!(
        store.folder(),
        dir.path().join(".agentic-task-manager").join("reviews")
    );
}

/// A clone whose main worktree is `main`, on `main`'s branch, with each of `linked` a linked worktree (its name, its
/// folder, its `HEAD`), as git keeps them in its folder.
fn clone_with(main: &TestDir, linked: &[(&str, &Path, &str)]) {
    let git = main.path().join(".git");
    std::fs::create_dir_all(&git).unwrap();
    std::fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    for (name, folder, head) in linked {
        let admin = git.join("worktrees").join(name);
        std::fs::create_dir_all(&admin).unwrap();
        let dot_git = folder.join(".git");
        std::fs::write(admin.join("gitdir"), format!("{}\n", dot_git.display())).unwrap();
        std::fs::write(admin.join("HEAD"), head).unwrap();
    }
}

/// The titles and branches of what the store lists, in order
fn listed_of(store: &FileStore) -> Vec<(String, Option<String>)> {
    store
        .listed(&ReviewFilter::default())
        .unwrap()
        .into_iter()
        .map(|f| {
            (
                f.review.data().title.as_str().to_owned(),
                f.branch.map(|b| b.as_str().to_string()),
            )
        })
        .collect()
}

#[test]
fn another_worktrees_reviews_are_listed_with_its_branch_and_one_that_cant_be_read_passed_over() {
    let (main, other, broken) = (TestDir::new(), TestDir::new(), TestDir::new());
    let mut mine = store_in(&main);
    let shared = keep_opened(&mut mine, &new_review("mine")).unwrap();
    let mut theirs = store_in(&other);
    keep_opened(&mut theirs, &new_review("theirs")).unwrap();
    keep_opened(&mut theirs, &new_review("theirs too")).unwrap();
    // Their branch has merged mine: listed once, from this worktree
    let folder = super::super::folder_name(shared.number, &shared.id);
    let copied = other
        .path()
        .join(".agentic-task-manager/reviews")
        .join(&folder);
    std::fs::create_dir_all(&copied).unwrap();
    for file in ["review.md", "comments.md"] {
        let from = mine.folder_of(&identity_of(&shared)).join(file);
        if from.exists() {
            std::fs::copy(from, copied.join(file)).unwrap();
        }
    }
    std::fs::write(broken.path().join(".agentic-task-manager"), "a file").unwrap();
    clone_with(
        &main,
        &[
            ("a", broken.path(), "ref: refs/heads/broken\n"),
            (
                "b",
                other.path(),
                "0123456789abcdef0123456789abcdef01234567\n",
            ),
        ],
    );
    let own = Some("main".to_string());
    // A detached HEAD's worktree is on its short SHA
    let detached = Some("0123456".to_string());
    assert_eq!(
        listed_of(&mine),
        [
            ("mine".to_string(), own),
            ("theirs too".to_string(), detached.clone()),
            ("theirs".to_string(), detached)
        ]
    );
    // Its own reviews alone are what it lists as its own
    assert_eq!(mine.list(&ReviewFilter::default()).unwrap().len(), 1);
}

#[test]
fn another_worktrees_review_is_read_from_there_but_this_ones_comes_first() {
    let (main, other) = (TestDir::new(), TestDir::new());
    let mut mine = store_in(&main);
    let here = keep_opened(&mut mine, &new_review("here")).unwrap();
    let mut theirs = store_in(&other);
    let there = keep_opened(&mut theirs, &new_review("there")).unwrap();
    // Before git knows of the other worktree, its review isn't found
    assert!(mine.review(&ReviewRef(there.id.0.clone())).is_err());
    clone_with(&main, &[("w", other.path(), "ref: refs/heads/w\n")]);
    assert_eq!(
        served(&mine, &ReviewRef(there.id.0.clone()))
            .unwrap()
            .header
            .title,
        "there"
    );
    // Both are CR-1: this worktree's is the one its reference names
    assert_eq!(
        served(&mine, &ReviewRef::numbered(1)).unwrap().header.id,
        here.id
    );
    assert!(
        served(&mine, &ReviewRef::numbered(9))
            .unwrap_err()
            .to_string()
            .contains("no review CR-9")
    );
}

#[test]
fn the_projects_own_reviews_that_cant_be_read_are_an_error() {
    let dir = TestDir::new();
    std::fs::create_dir_all(dir.path().join(".agentic-task-manager")).unwrap();
    std::fs::write(dir.path().join(".agentic-task-manager/reviews"), "a file").unwrap();
    let store = store_in(&dir);
    assert!(store.list(&ReviewFilter::default()).is_err());
    assert!(store.listed(&ReviewFilter::default()).is_err());
}

#[test]
fn a_review_atm_cant_read_is_asked_for_by_its_reference_and_says_why() {
    let dir = TestDir::new();
    let reviews = dir.path().join(".agentic-task-manager/reviews");
    std::fs::create_dir_all(reviews.join("CR-4-abcd")).unwrap();
    std::fs::write(reviews.join("CR-4-abcd/review.md"), "not a header").unwrap();
    let store = store_in(&dir);
    let refused = served(&store, &ReviewRef::numbered(4)).unwrap_err();
    assert!(
        refused.to_string().starts_with("CR-4 can't be read: "),
        "{refused}"
    );
    assert_eq!(
        served(&store, &ReviewRef::numbered(5))
            .unwrap_err()
            .to_string(),
        "no review CR-5"
    );
}

#[cfg(unix)]
#[test]
fn a_review_whose_rounds_folder_is_a_symlink_cant_be_read() {
    let dir = TestDir::new();
    let mut store = store_in(&dir);
    let header = keep_opened(&mut store, &new_review("Linked")).unwrap();
    let rounds = store.folder_of(&identity_of(&header)).join("rounds");
    let elsewhere = dir.path().join("elsewhere");
    std::fs::rename(&rounds, &elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &rounds).unwrap();
    let refused = served(&store, &header.reference).unwrap_err().to_string();
    assert!(refused.ends_with("rounds is a symlink"), "{refused}");
}

#[test]
fn watching_the_reviews_makes_their_folder() {
    let dir = TestDir::new();
    let store = store_in(&dir);
    assert!(!store.folder().exists());
    let watch = store.subscribe(std::sync::Arc::new(|| {})).unwrap();
    assert!(store.folder().is_dir());
    drop(watch);
    // A folder that can't be made: refused
    let blocked = TestDir::new();
    std::fs::write(blocked.path().join(".agentic-task-manager"), "a file").unwrap();
    assert!(
        store_in(&blocked)
            .subscribe(std::sync::Arc::new(|| {}))
            .is_err()
    );
}
