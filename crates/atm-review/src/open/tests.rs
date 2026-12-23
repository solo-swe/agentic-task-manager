//! The review store a configuration names (ATM-929), in a test's own folder: the folder store by default, on the clock
//! given; a kind atm doesn't know, one nowhere, and a symlinked reviews folder refused.

use std::path::Path;
use std::sync::Arc;

use atm_common::test_dir::TestDir;
use atm_common::{ConfigValues, FixedClock, Instant, ProjectConfig};

use super::*;
use crate::folder::REVIEWS_DIR;
use crate::model::{Actor, Status};
use crate::test_support::{commit_round, opened, outside_git};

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
    assert_eq!(
        ReviewStoreKind::ALL.map(ReviewStoreKind::name),
        ["folder", "sidedb"]
    );
    assert_eq!(
        ReviewStoreKind::of(&named("sidedb", dir.path())).unwrap(),
        ReviewStoreKind::Sidedb
    );
    let clock = Arc::new(FixedClock::at_iso("2026-05-01T08:00:00Z"));
    for config in [
        ProjectConfig::default().at(dir.path()),
        named("folder", dir.path()),
    ] {
        let store = open(&config, clock.clone(), outside_git()).unwrap();
        let ann = Actor::from("Ann");
        let review = opened(
            "A",
            Status::Waiting,
            &[],
            Some(&ann),
            Some(&"a1".repeat(20)),
        );
        let first = commit_round(&"b2".repeat(20), &ann);
        let header =
            crate::records::keep_opened(&mut *store.lock().unwrap(), review, &first).unwrap();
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
            "the review store \"cloud\" isn't one atm knows (folder, sidedb)".into()
        ))
    );
    assert_eq!(
        open(&ProjectConfig::default(), clock(), outside_git()).err(),
        Some(Error::Invalid(
            "a review folder's configuration says no root".into()
        ))
    );
    let sidedb = ProjectConfig::of(ConfigValues::of(&[(REVIEWS_KEY, "sidedb")]).unwrap());
    assert_eq!(
        open(&sidedb, clock(), outside_git()).err(),
        Some(Error::Invalid(
            "the configuration of a review store `sidedb` says no root".into()
        ))
    );
    // A folder with no clone has no sidedb repository (opened in one: the CLI suite's reviews on sidedb)
    let outside = open(&named("sidedb", dir.path()), clock(), outside_git())
        .err()
        .unwrap()
        .to_string();
    assert!(outside.starts_with("the reviews on sidedb: "), "{outside}");
}

/// The stores' own rule (I6): they keep reviews, or their lock, only in a real folder, so they refuse to be built on
/// a symlink
#[cfg(unix)]
#[test]
fn a_review_store_refuses_a_symlinked_reviews_folder() {
    let dir = TestDir::new();
    let elsewhere = TestDir::new();
    std::fs::create_dir_all(dir.path().join(TASK_DIR)).unwrap();
    std::os::unix::fs::symlink(
        elsewhere.path(),
        dir.path().join(TASK_DIR).join(REVIEWS_DIR),
    )
    .unwrap();
    for kind in ["folder", "sidedb"] {
        let refused = open(
            &named(kind, dir.path()),
            Arc::new(FixedClock::at(Instant::EPOCH)),
            outside_git(),
        )
        .err()
        .unwrap();
        assert!(matches!(refused, Error::Refused(_)), "{kind}: {refused}");
    }
}
