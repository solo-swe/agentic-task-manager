use std::path::Path;

use super::super::FileStore;
use super::folders::{keep, new_review};
use crate::model::ReviewRef;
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
    let shared = keep(&mut mine, &new_review("mine")).unwrap();
    let mut theirs = store_in(&other);
    let their_own = keep(&mut theirs, &new_review("theirs")).unwrap();
    keep(&mut theirs, &new_review("theirs too")).unwrap();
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
    let detached = Some("0123456".to_string());
    assert_eq!(
        listed_of(&mine),
        [
            ("mine".to_string(), own),
            ("theirs too".to_string(), detached.clone()),
            ("theirs".to_string(), detached)
        ]
    );
    assert_eq!(mine.list(&ReviewFilter::default()).unwrap().len(), 1);
    let branch_of = |id| mine.branch_of(id).unwrap().map(|b| b.as_str().to_string());
    assert_eq!(
        branch_of(&shared.id),
        Some("main".to_string()),
        "this one's own"
    );
    assert_eq!(branch_of(&their_own.id), Some("0123456".to_string()));
    assert_eq!(branch_of(&crate::model::ReviewId("none-such".into())), None);
}

#[test]
fn another_worktrees_review_is_read_from_there_but_this_ones_comes_first() {
    let (main, other) = (TestDir::new(), TestDir::new());
    let mut mine = store_in(&main);
    let here = keep(&mut mine, &new_review("here")).unwrap();
    let mut theirs = store_in(&other);
    let there = keep(&mut theirs, &new_review("there")).unwrap();
    assert!(mine.review(&ReviewRef(there.id.0.clone())).is_err());
    clone_with(&main, &[("w", other.path(), "ref: refs/heads/w\n")]);
    assert_eq!(
        served(&mine, &ReviewRef(there.id.0.clone()))
            .unwrap()
            .header
            .title,
        "there"
    );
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
    let header = keep(&mut store, &new_review("Linked")).unwrap();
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
    let blocked = TestDir::new();
    std::fs::write(blocked.path().join(".agentic-task-manager"), "a file").unwrap();
    assert!(
        store_in(&blocked)
            .subscribe(std::sync::Arc::new(|| {}))
            .is_err()
    );
}
