//! Where the folder store keeps and finds things: the counter in git's common folder of the clone, the working copies
//! `git worktree list` names, the reviews listed over them, its folder, a review it can't read named by why, and its
//! watch. git's answers are given; asking git is atm-fs's (its integration tests).

use std::path::{Path, PathBuf};

use super::super::{FileStore, list_in, working_copies};
use super::folders::new_review;
use crate::model::ReviewRef;
use crate::store::{ReviewFilter, ReviewStore};
use atm_common::test_dir::TestDir;

fn store_in(dir: &TestDir) -> FileStore {
    FileStore::open(&dir.path().join(".agentic-task-manager")).unwrap()
}

#[test]
fn in_git_the_counter_is_in_the_clones_common_folder_and_outside_it_in_the_reviews_folder() {
    let dir = TestDir::new();
    let store = store_in(&dir);
    assert_eq!(
        store.counter_dir_in(Some(".git")),
        dir.path().join(".git").join("atm").join("reviews")
    );
    // A linked worktree's common folder is the main checkout's, named from here
    assert_eq!(
        store.counter_dir_in(Some("/work/main/.git")),
        PathBuf::from("/work/main/.git/atm/reviews")
    );
    assert_eq!(store.counter_dir_in(None), store.folder());
    assert_eq!(
        store.folder(),
        dir.path().join(".agentic-task-manager").join("reviews")
    );
}

#[test]
fn the_working_copies_are_the_project_then_each_other_worktree_once() {
    let root = Path::new("/work/main");
    let list = "worktree /work/main\nHEAD c1\nbranch refs/heads/main\n\nworktree /work/wt\nHEAD c2\ndetached\n\nworktree /work/wt\n";
    assert_eq!(
        working_copies(root, Some(list)),
        [PathBuf::from("/work/main"), PathBuf::from("/work/wt")]
    );
    assert_eq!(working_copies(root, None), [PathBuf::from("/work/main")]);
}

#[test]
fn another_working_copys_reviews_are_listed_and_one_that_cant_be_read_passed_over() {
    let (main, other) = (TestDir::new(), TestDir::new());
    let mut mine = store_in(&main);
    mine.create_review(new_review("mine")).unwrap();
    let mut theirs = store_in(&other);
    theirs.create_review(new_review("theirs")).unwrap();
    theirs.create_review(new_review("theirs too")).unwrap();
    let unreadable = TestDir::new();
    std::fs::write(unreadable.path().join(".agentic-task-manager"), "a file").unwrap();
    // The main copy's reviews again (as a branch merged into another has them): listed once, from the first
    let copies = [
        main.path().to_path_buf(),
        other.path().to_path_buf(),
        unreadable.path().to_path_buf(),
        main.path().to_path_buf(),
    ];
    let found = list_in(&copies, &ReviewFilter::default()).unwrap();
    let listed: Vec<(&str, &Path)> = found
        .iter()
        .map(|f| (f.header.title.as_str(), f.working_copy.as_path()))
        .collect();
    assert_eq!(
        listed,
        [
            ("mine", main.path()),
            // Each copy's newest first
            ("theirs too", other.path()),
            ("theirs", other.path())
        ]
    );
    assert!(found.iter().all(|f| f.branch.is_none()), "outside git");
}

#[test]
fn the_projects_own_reviews_that_cant_be_read_are_an_error() {
    let dir = TestDir::new();
    std::fs::create_dir_all(dir.path().join(".agentic-task-manager")).unwrap();
    std::fs::write(dir.path().join(".agentic-task-manager/reviews"), "a file").unwrap();
    assert!(list_in(&[dir.path().to_path_buf()], &ReviewFilter::default()).is_err());
    let store = store_in(&dir);
    assert!(store.list_reviews(&ReviewFilter::default()).is_err());
}

#[test]
fn a_review_atm_cant_read_is_asked_for_by_its_reference_and_says_why() {
    let dir = TestDir::new();
    let reviews = dir.path().join(".agentic-task-manager/reviews");
    std::fs::create_dir_all(reviews.join("CR-4-abcd")).unwrap();
    std::fs::write(reviews.join("CR-4-abcd/review.md"), "not a header").unwrap();
    let store = store_in(&dir);
    let refused = store.get_review(&ReviewRef::numbered(4)).unwrap_err();
    assert!(
        refused.to_string().starts_with("CR-4 can't be read: "),
        "{refused}"
    );
    assert_eq!(
        store
            .get_review(&ReviewRef::numbered(5))
            .unwrap_err()
            .to_string(),
        "no review CR-5"
    );
}

#[cfg(unix)]
#[test]
fn a_first_round_in_a_symlinked_rounds_folder_is_none() {
    let dir = TestDir::new();
    let mut store = store_in(&dir);
    let header = store.create_review(new_review("Linked")).unwrap();
    let rounds = store.folder_of(&header).join("rounds");
    let elsewhere = dir.path().join("elsewhere");
    std::fs::rename(&rounds, &elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &rounds).unwrap();
    assert_eq!(store.first_round(&header), None);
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
