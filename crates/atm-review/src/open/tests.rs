//! The review store a configuration names (ATM-929), in a test's own folder: the folder store by default, on the clock
//! given; a kind atm doesn't know, one nowhere, and a symlinked reviews folder refused.

use std::path::Path;
use std::sync::Arc;

use atm_common::test_dir::TestDir;
use atm_common::{ConfigValues, FixedClock, Instant, ProjectConfig};

use super::*;
use crate::folder::REVIEWS_DIR;
use crate::model::{Actor, Patch, RoundKind, Status};
use crate::store::{NewReview, NewRound};
use crate::test_support::outside_git;

fn new_review() -> NewReview {
    NewReview {
        title: "A".into(),
        summary: String::new(),
        tasks: Vec::new(),
        author: Some(Actor::from("Ann")),
        reviewers: Vec::new(),
        baseline: None,
        status: Status::Waiting,
        first: NewRound {
            kind: RoundKind::Range {
                base: "a1".repeat(20),
                head: "b2".repeat(20),
            },
            submodule: None,
            files: Vec::new(),
            patch: Patch(String::new()),
            by: Actor::from("Ann"),
            note: None,
        },
    }
}

fn named(kind: &str, root: &Path) -> ProjectConfig {
    ProjectConfig::of(ConfigValues::of(&[(REVIEWS_KEY, kind)]).unwrap()).at(root)
}

#[test]
fn a_project_keeps_its_reviews_in_its_task_folder_by_default_on_the_clock_given() {
    let dir = TestDir::new();
    assert_eq!(
        ReviewStoreKind::of(&ProjectConfig::default()).unwrap(),
        ReviewStoreKind::Folder
    );
    assert_eq!(ReviewStoreKind::ALL.map(ReviewStoreKind::name), ["folder"]);
    let clock = Arc::new(FixedClock::at_iso("2026-05-01T08:00:00Z"));
    for config in [
        ProjectConfig::default().at(dir.path()),
        named("folder", dir.path()),
    ] {
        let store = open(&config, clock.clone(), outside_git()).unwrap();
        let header = store.lock().unwrap().create_review(new_review()).unwrap();
        assert_eq!(header.created.to_string(), "2026-05-01T08:00:00Z");
        assert!(dir.path().join(TASK_DIR).join(REVIEWS_DIR).is_dir());
    }
}

#[test]
fn a_review_store_atm_doesnt_know_or_one_nowhere_is_refused() {
    let dir = TestDir::new();
    let clock = || -> Arc<dyn Clock> { Arc::new(FixedClock::at(Instant::EPOCH)) };
    assert_eq!(
        open(&named("cloud", dir.path()), clock(), outside_git()).err(),
        Some(Error::Invalid(
            "the review store \"cloud\" isn't one atm knows (folder)".into()
        ))
    );
    assert_eq!(
        open(&ProjectConfig::default(), clock(), outside_git()).err(),
        Some(Error::Invalid(
            "a review folder's configuration says no root".into()
        ))
    );
}

/// Another working copy's reviews are read as that copy has them; one with none has none
#[test]
fn another_working_copys_reviews_are_read_where_it_keeps_them() {
    let copy = TestDir::new();
    let clock = Arc::new(FixedClock::at_iso("2026-05-01T08:00:00Z"));
    let written = open(&named("folder", copy.path()), clock, outside_git()).unwrap();
    let header = written.lock().unwrap().create_review(new_review()).unwrap();
    let read = in_working_copy(copy.path()).unwrap();
    assert_eq!(read.get_review(&header.reference).unwrap().header, header);
    let empty = TestDir::new();
    assert_eq!(
        in_working_copy(empty.path()).unwrap().reviews().unwrap(),
        []
    );
}

/// The folder store's own rule (I6): it keeps reviews only in a real folder, so it refuses to be built on a symlink
#[cfg(unix)]
#[test]
fn the_folder_store_refuses_a_symlinked_reviews_folder() {
    let dir = TestDir::new();
    let elsewhere = TestDir::new();
    std::fs::create_dir_all(dir.path().join(TASK_DIR)).unwrap();
    std::os::unix::fs::symlink(
        elsewhere.path(),
        dir.path().join(TASK_DIR).join(REVIEWS_DIR),
    )
    .unwrap();
    let refused = open(
        &named("folder", dir.path()),
        Arc::new(FixedClock::at(Instant::EPOCH)),
        outside_git(),
    )
    .err()
    .unwrap();
    assert!(matches!(refused, Error::Refused(_)), "{refused}");
}
